use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{fs, io::Read, path::Path};
#[path = "src/frames.rt"]
mod frames;
mod plan;
mod restore;

#[derive(Deserialize)]
struct Index {
    frames: Vec<Frame>,
    groups: Vec<(u64, u64, String, bool, Vec<(String, Option<u64>)>)>,
    dict: Vec<u8>,
}
#[derive(Deserialize)]
struct Frame {
    offset: u64,
    size: usize,
    start: u64,
    raw: usize,
    kind: u8,
    sha: String,
}
fn hash(data: &[u8]) -> String {
    format!("{:X}", Sha256::digest(data))
}

fn probe(
    root: &Path,
    file: &Path,
    maps: &str,
    full: bool,
    plans: bool,
    dest: Option<&Path>,
) -> Result<(usize, u64, usize)> {
    let mut input = fs::File::open(file)?;
    let len = input.metadata()?.len();
    let name = file.file_name().unwrap().to_str().unwrap();
    let parts = maps
        .lines()
        .find(|line| line.starts_with(&format!("{name} {len} ")))
        .context("unknown archive size")?
        .split_whitespace()
        .collect::<Vec<_>>();
    ensure!(parts.len() == 6 && !parts[3].contains(['/', '\\', ':']) && parts[3].ends_with(".idx"));
    let packed = fs::read(root.join("Index").join(parts[3]))?;
    ensure!(hash(&packed) == parts[4], "index digest mismatch");
    let idx: Index = serde_json::from_slice(&zstd::bulk::decompress(&packed, 128 << 20)?)?;
    let (mut cursor, mut decoded) = (0, 0);
    let mut kinds = [0usize; 3];
    for f in &idx.frames {
        ensure!(
            frames::frame_ok(
                cursor,
                f.offset,
                f.size as u64,
                len,
                decoded,
                f.start,
                f.raw as u64,
                f.kind
            ),
            "invalid frame at {cursor}"
        );
        cursor += f.size as u64;
        decoded += f.raw as u64;
        kinds[f.kind as usize] += 1;
    }
    ensure!(cursor == len && len > 0, "incomplete coverage");
    for (start, n, _, dir, _) in &idx.groups {
        ensure!(
            *dir || frames::fits(*start, *n, decoded),
            "group beyond stream"
        );
    }
    if plans {
        plan::save(dest.unwrap(), name, len, parts[5], &idx)?;
        return Ok((idx.frames.len(), len, 0));
    }
    let mut restore = restore::Restore::default();
    let mut archive = Sha256::new();
    let mut dictionary = zstd::bulk::Decompressor::with_dictionary(&idx.dict)?;
    for f in &idx.frames {
        let mut b = vec![0; f.size];
        input.read_exact(&mut b)?;
        archive.update(&b);
        ensure!(hash(&b) == f.sha, "bad frame at {}", f.offset);
        let raw = match f.kind {
            0 => zstd::bulk::decompress(&b, f.raw)?,
            1 => dictionary.decompress(&b, f.raw)?,
            _ => frames::expand(&dictionary.decompress(&b, f.raw + (1 << 20))?, f.raw)
                .context("bad copy record")?,
        };
        ensure!(raw.len() == f.raw);
        if full {
            restore.consume(&idx, dest, f.start, &raw)?;
        }
        if !full {
            break;
        }
    }
    if full {
        ensure!(
            format!("{:X}", archive.finalize()) == parts[5],
            "archive digest mismatch"
        );
    }
    println!(
        "{name}: {} frames {:?}, {len} bytes",
        idx.frames.len(),
        kinds
    );
    if full {
        restore.finish(&idx)?;
    }
    Ok((idx.frames.len(), len, restore.files))
}

fn main() -> Result<()> {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    ensure!(
        args.len() == 3
            || (args.len() == 5 && (args[3] == "--extract" || args[3] == "--plans"))
            || (args.len() == 4 && args[3] == "--full"),
        "expected SOURCE_ROOT BASE_DIR SALVO_DIR [--full | --extract NEW_DIR | --plans NEW_DIR]"
    );
    let root = Path::new(&args[0]);
    let maps = format!(
        "{}\n{}",
        fs::read_to_string(root.join("assets/maps.txt"))?,
        fs::read_to_string(root.join("assets/salvo.txt"))?
    );
    let dest = args.get(4).map(Path::new);
    if let Some(dir) = dest {
        fs::create_dir(dir)?;
    }
    let plans = args.len() == 5 && args[3] == "--plans";
    let mut totals = (0, 0, 0);
    for i in 0..19 {
        let name = match i {
            17 => "TTW.wsg".into(),
            18 => "SALVO2.wsg".into(),
            _ => format!("part{i:02}.wsg"),
        };
        let path = Path::new(&args[if i == 18 { 2 } else { 1 }]).join(&name);
        let dir = dest.map(|d| d.join(&name));
        let (frames, len, files) = probe(
            root,
            &path,
            &maps,
            args.len() >= 4,
            plans,
            if plans { dest } else { dir.as_deref() },
        )
        .context(name)?;
        totals.2 += files;
        totals.0 += frames;
        totals.1 += len;
    }
    if plans {
        return Ok(());
    }
    println!(
        "19 archives, {} files, {} frames, {} bytes, full={}",
        totals.2,
        totals.0,
        totals.1,
        args.len() >= 4
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::frames::*;
    #[test]
    fn ends_and_overflow() {
        assert!(fits(7, 3, 10));
        assert!(!fits(9, 2, 10));
        assert!(!fits(u64::MAX, 1, u64::MAX));
        assert!(!fits(11, 0, 10));
    }
    #[test]
    fn broken_metadata() {
        assert!(frame_ok(1, 1, 2, 3, 4, 4, 5, 0));
        assert!(!frame_ok(1, 0, 2, 3, 4, 4, 5, 0));
        assert!(!frame_ok(1, 1, 2, 3, 4, 5, 5, 0));
        assert!(!frame_ok(1, 1, 2, 3, 4, 4, 5, 3));
        assert!(!frame_ok(1, 1, 2, 3, u64::MAX, u64::MAX, 1, 0));
        assert!(!frame_ok(1, 1, 0, 3, 4, 4, 5, 1));
    }
    #[test]
    fn deduplicated_slice() {
        let input = [16, 0, 0, 0, 2, 0, 0, 0, 16, 0, 0, 0, 2, 0, 0, 0, 65, 66];
        assert_eq!(expand(&input, 4).unwrap(), b"ABAB");
        assert!(expand(&input, 3).is_none());
        for n in 0..input.len() {
            assert!(expand(&input[..n], 4).is_none());
        }
    }
    #[test]
    fn invalid_copy() {
        assert!(expand(&[0; 8], 1).is_none());
        assert!(expand(&[255, 255, 255, 255, 1, 0, 0, 0], 1).is_none());
        assert!(expand(&[], usize::MAX).is_none());
    }
}
