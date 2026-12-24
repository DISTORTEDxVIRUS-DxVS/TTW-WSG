#[path = "../../src/catalog.rs"]
mod catalog;
use anyhow::{ensure, Result};
use catalog::*;
use rayon::prelude::*;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    path::Path,
};
fn name(id: usize) -> String {
    if id == 17 {
        "TTW.wsg".into()
    } else {
        format!("part{id:02}.wsg")
    }
}
fn inspect(id: usize, base: &Path) -> Result<()> {
    let n = name(id);
    let path = base.join(&n);
    let expected = if id == 17 {
        include_str!("../ttw.sha").trim()
    } else {
        include_str!("../hash.txt").lines().nth(id).unwrap().trim()
    };
    let mut r = BufReader::with_capacity(20 << 20, File::open(&path)?);
    let mut idx = Index::default();
    let (mut offset, mut start) = (0, 0);
    let mut sha = Sha256::new();
    let mut out = BufWriter::with_capacity(4 << 20, File::create(format!("raw/{id}.bin"))?);
    let mut buf = vec![0; 18 << 20];
    let mut filled = 0;
    loop {
        while filled < buf.len() {
            let k = r.read(&mut buf[filled..])?;
            if k == 0 {
                break;
            }
            filled += k
        }
        if filled == 0 {
            break;
        }
        let size = zstd::zstd_safe::find_frame_compressed_size(&buf[..filled])
            .map_err(|_| anyhow::anyhow!("invalid frame {n} at {offset}"))?;
        let b = &buf[..size];
        sha.update(b);
        let data = zstd::bulk::decompress(b, 16 << 20)?;
        out.write_all(&data)?;
        idx.frames.push(Frame {
            offset,
            size,
            start,
            raw: data.len(),
            sha: hash(b),
            kind: 0,
        });
        offset += size as u64;
        start += data.len() as u64;
        buf.copy_within(size..filled, 0);
        filled -= size;
    }
    ensure!(format!("{:X}", sha.finalize()) == expected);
    out.flush()?;
    drop(out);
    let mut r = BufReader::with_capacity(1 << 20, File::open(format!("raw/{id}.bin"))?);
    let mut tag = [0; 8];
    r.read_exact(&mut tag)?;
    ensure!(&tag == b"WSG230\r\n");
    let mut count = 0;
    let mut pos = 8;
    loop {
        let mut k = [0; 4];
        r.read_exact(&mut k)?;
        pos += 4;
        let len = u32::from_le_bytes(k) as usize;
        if len == 0 {
            break;
        }
        let mut b = vec![0; len];
        r.read_exact(&mut b)?;
        pos += len as u64;
        let (size, h, dir, names): (u64, String, bool, Vec<(String, Option<u64>)>) =
            serde_json::from_slice(&b)?;
        let mut digest = Sha256::new();
        ensure!(io::copy(&mut (&mut r).take(size), &mut digest)? == size);
        ensure!(format!("{:X}", digest.finalize()) == h);
        if !dir {
            count += names.len()
        }
        idx.groups.push(Group(pos, size, h, dir, names));
        pos += size;
    }
    ensure!(pos == start);
    let data = zstd::bulk::compress(&serde_json::to_vec(&idx)?, 7)?;
    fs::write(format!("raw/{id}.idx"), &data)?;
    println!(
        "Verified {n} {count} files {} frames {} bytes",
        idx.frames.len(),
        offset
    );
    Ok(())
}
mod repack;
fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    for id in [17].into_iter().chain(0..17) {
        if args[1] == "pack" {
            repack::build(id, Path::new(&args[2]))?
        }
        if args[1] == "scan" {
            inspect(id, Path::new(&args[2]))?
        }
    }
    Ok(())
}
