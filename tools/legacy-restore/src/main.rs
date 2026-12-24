use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};
mod capture;
fn old(i: usize) -> String {
    match i {
        17 => "TTW.tar.zst".into(),
        0..=3 => format!("part{i:02}.tar.zst"),
        _ => format!("part{i:02}.zip"),
    }
}
fn name(i: usize) -> String {
    if i == 17 {
        "TTW.wsg".into()
    } else {
        format!("part{i:02}.wsg")
    }
}
fn number(r: &mut impl Read) -> Result<u64> {
    let mut b = [0; 8];
    r.read_exact(&mut b)?;
    Ok(u64::from_le_bytes(b))
}
fn build_tar(raw: &Path, rec: &Path, out: &Path) -> Result<()> {
    let mut data = BufReader::with_capacity(256 << 10, File::open(raw)?);
    let mut r = BufReader::new(File::open(rec)?);
    let mut w = zstd::Encoder::new(BufWriter::with_capacity(4 << 20, File::create_new(out)?), 1)?;
    w.include_checksum(true)?;
    loop {
        let mut op = [0];
        r.read_exact(&mut op)?;
        if op[0] == 255 {
            break;
        }
        let len = number(&mut r)?;
        match op[0] {
            0 => {
                ensure!(io::copy(&mut (&mut r).take(len), &mut w)? == len)
            }
            1 => {
                data.seek(SeekFrom::Start(number(&mut r)?))?;
                ensure!(io::copy(&mut (&mut data).take(len), &mut w)? == len)
            }
            _ => anyhow::bail!("invalid tar instruction"),
        }
    }
    w.finish()?.flush()?;
    Ok(())
}
fn main() -> Result<()> {
    let a: Vec<_> = std::env::args_os().map(PathBuf::from).collect();
    match a[1].to_str().unwrap() {
        "capture" => capture::run(
            &a[2],
            &a[3],
            a[4].to_str().unwrap().parse()?,
            a[5].to_str().unwrap().parse()?,
        )?,
        "unpack" => {
            let mut w = BufWriter::with_capacity(4 << 20, File::create_new(&a[3])?);
            for i in 0..18 {
                println!("Extracting {}", name(i));
                let mut r = zstd::Decoder::new(BufReader::with_capacity(
                    4 << 20,
                    File::open(a[2].join(name(i)))?,
                ))?;
                io::copy(&mut r, &mut w)?;
            }
            w.flush()?
        }
        "tar" => build_tar(&a[2], &a[3], &a[4])?,
        "compress" => {
            let mut w = zstd::Encoder::new(BufWriter::new(File::create_new(&a[3])?), 21)?;
            w.include_checksum(true)?;
            io::copy(&mut File::open(&a[2])?, &mut w)?;
            w.finish()?.flush()?
        }
        "expand" => {
            let mut w = BufWriter::new(File::create_new(&a[3])?);
            zstd::stream::copy_decode(File::open(&a[2])?, &mut w)?;
            w.flush()?
        }
        _ => anyhow::bail!("Use Restore.exe"),
    }
    Ok(())
}
