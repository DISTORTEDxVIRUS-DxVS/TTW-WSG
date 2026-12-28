//! Offline builder. Never include user saves, credentials or MO2 session files.
use anyhow::{ensure, Context, Result};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{Read, Write},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};
#[allow(dead_code)]
#[path = "../src/catalog.rs"]
mod catalog;
fn tree(root: &Path, p: &Path, out: &mut BTreeMap<String, PathBuf>) -> Result<()> {
    ensure!(
        fs::symlink_metadata(p)?.file_attributes() & 1024 == 0,
        "Linked source {}",
        p.display()
    );
    if p.is_dir() {
        for e in fs::read_dir(p)? {
            tree(root, &e?.path(), out)?
        }
    } else {
        let key = p.strip_prefix(root)?.to_str().context("Non-unicode path")?;
        ensure!(!key.to_lowercase().ends_with(".fos") && !key.to_lowercase().ends_with(".nvse"));
        out.insert(key.into(), p.into());
    }
    Ok(())
}
#[path = "../src/update_paths.rs"]
mod update_paths;
fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let root = PathBuf::from(args.next().context("Expected MO2 root")?);
    let dest = PathBuf::from(args.next().context("Expected empty output folder")?);
    ensure!(dest.read_dir()?.next().is_none());
    for (name, profile, prefix, expected) in [
        ("WSG280", "WSG Extras", "WSG Extras", 353),
        ("SALVO280", "WSG Extras (Salvo 2)", "Salvo Extras", 184),
    ] {
        let mut files = BTreeMap::new();
        for suffix in ["Profile Load Order", "Runtime Repairs"] {
            tree(
                &root,
                &root.join("mods").join(format!("{prefix} - {suffix}")),
                &mut files,
            )?;
        }
        if name == "WSG280" {
            for path in update_paths::REPLACED {
                files.insert(path.into(), root.join(path));
            }
        }
        for f in [
            "archives.txt",
            "fallout.ini",
            "falloutcustom.ini",
            "falloutprefs.ini",
            "GECKCustom.ini",
            "GECKPrefs.ini",
            "initweaks.ini",
            "loadorder.txt",
            "lockedorder.txt",
            "modlist.txt",
            "plugins.txt",
            "savepath.ini",
            "settings.ini",
        ] {
            let path = format!(r"profiles\{profile}\{f}");
            files.insert(path.clone(), root.join(path));
        }
        ensure!(
            files.len() == expected,
            "Review changed inputs before packaging"
        );
        for path in files.values() {
            let mut p = path.as_path();
            while p != root {
                ensure!(
                    fs::symlink_metadata(p)?.file_attributes() & 1024 == 0,
                    "Linked input"
                );
                p = p.parent().context("Outside MO2")?;
            }
        }
        pack(name, &files, &dest)?;
    }
    Ok(())
}
fn pack(name: &str, files: &BTreeMap<String, PathBuf>, dest: &Path) -> Result<()> {
    use catalog::{Frame, Group, Index};
    use rayon::prelude::*;
    let mut idx = Index::default();
    let mut unique: BTreeMap<(u64, String), usize> = BTreeMap::new();
    let mut total = 0u64;
    let mut raw = 0u64;
    let mut offset = 0u64;
    let mut archive = Sha256::new();
    let mut buf = vec![0; 4 << 20];
    let tmp = dest.join(format!("{name}.partial"));
    let out = dest.join(format!("{name}.wsg"));
    ensure!(!out.try_exists()? && !dest.join(format!("{name}.idx")).try_exists()?);
    let mut writer = File::create_new(&tmp)?;
    let mut blocks: Vec<Vec<u8>> = vec![];
    let mut flush = |blocks: &mut Vec<Vec<u8>>, frames: &mut Vec<Frame>| -> Result<()> {
        let enc = blocks
            .par_iter()
            .map(|b| zstd::bulk::compress(b, 9))
            .collect::<std::io::Result<Vec<_>>>()?;
        for (v, b) in blocks.drain(..).zip(enc) {
            let frame = Frame {
                offset,
                size: b.len(),
                start: raw,
                raw: v.len(),
                sha: catalog::hash(&b),
                kind: 0,
            };
            ensure!(catalog::decode(&frame, &b, &[])? == v);
            raw += v.len() as u64;
            offset += b.len() as u64;
            writer.write_all(&b)?;
            archive.update(&b);
            frames.push(frame);
        }
        Ok(())
    };
    let mut block = Vec::with_capacity(8 << 20);
    for (key, path) in files {
        let mut f = File::open(path)?;
        let len = f.metadata()?.len();
        let stamp = if key.contains(" - Profile Load Order\\") {
            Some(
                f.metadata()?
                    .modified()?
                    .duration_since(std::time::UNIX_EPOCH)?
                    .as_secs(),
            )
        } else {
            None
        };
        let mut h = Sha256::new();
        loop {
            let n = f.read(&mut buf)?;
            if n == 0 {
                break;
            }
            h.update(&buf[..n]);
        }
        let sha = format!("{:X}", h.finalize());
        if let Some(i) = unique.get(&(len, sha.clone())) {
            idx.groups[*i].4.push((key.clone(), stamp));
            continue;
        }
        unique.insert((len, sha.clone()), idx.groups.len());
        idx.groups.push(Group(
            total,
            len,
            sha.clone(),
            false,
            vec![(key.clone(), stamp)],
        ));
        let mut h = Sha256::new();
        let mut left = len;
        let mut f = File::open(path)?;
        while left > 0 {
            let n = left
                .min(buf.len() as u64)
                .min((8 << 20) - block.len() as u64) as usize;
            f.read_exact(&mut buf[..n])?;
            h.update(&buf[..n]);
            block.extend_from_slice(&buf[..n]);
            left -= n as u64;
            if block.len() == 8 << 20 {
                blocks.push(std::mem::take(&mut block));
            }
            if blocks.len() >= 8 {
                flush(&mut blocks, &mut idx.frames)?;
            }
        }
        ensure!(
            format!("{:X}", h.finalize()) == sha,
            "Source changed: {key}"
        );
        total += len;
        if len > 512 << 20 {
            println!("{} MiB • {key}", total >> 20);
        }
    }
    if !block.is_empty() {
        blocks.push(block)
    }
    flush(&mut blocks, &mut idx.frames)?;
    drop(flush);
    writer.sync_all()?;
    drop(writer);
    ensure!(raw == total);
    let data = zstd::bulk::compress(&serde_json::to_vec(&idx)?, 15)?;
    let sha = format!("{:X}", archive.finalize());
    let line = format!(
        "{name}.wsg {offset} {sha} {name}.idx {} {sha}",
        catalog::hash(&data)
    );
    File::create_new(dest.join(format!("{name}.idx")))?.write_all(&data)?;
    File::create_new(dest.join(format!("{name}.txt")))?.write_all(line.as_bytes())?;
    fs::rename(tmp, out)?;
    println!(
        "{} files, {} groups, {total} unique bytes, {offset} packed",
        files.len(),
        idx.groups.len()
    );
    Ok(())
}
