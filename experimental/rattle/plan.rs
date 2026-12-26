use crate::{hash, Index};
use anyhow::{ensure, Result};
use std::{fs, io::Write, path::Path};

fn word(b: &mut Vec<u8>, n: u64) {
    b.extend_from_slice(&n.to_le_bytes());
}
fn digest(b: &mut Vec<u8>, s: &str) -> Result<()> {
    ensure!(s.len() == 64 && s.is_ascii());
    for i in (0..64).step_by(2) {
        b.push(u8::from_str_radix(&s[i..i + 2], 16)?);
    }
    Ok(())
}
pub fn save(dir: &Path, name: &str, len: u64, physical: &str, idx: &Index) -> Result<()> {
    let mut b = b"WSGPLN03".to_vec();
    word(&mut b, len);
    digest(&mut b, physical)?;
    word(&mut b, idx.dict.len() as u64);
    b.extend_from_slice(&idx.dict);
    word(&mut b, idx.frames.len() as u64);
    for f in &idx.frames {
        for v in [
            f.offset,
            f.size as u64,
            f.start,
            f.raw as u64,
            f.kind as u64,
        ] {
            word(&mut b, v);
        }
        digest(&mut b, &f.sha)?;
    }
    word(&mut b, idx.groups.len() as u64);
    for (pos, len, sha, dir, names) in &idx.groups {
        for v in [*pos, *len, *dir as u64, names.len() as u64] {
            word(&mut b, v);
        }
        digest(&mut b, sha)?;
        for (path, _) in names {
            crate::restore::child(Path::new(""), path)?;
            let key = path.replace('\\', "/");
            word(&mut b, key.len() as u64);
            b.extend_from_slice(key.as_bytes());
        }
    }
    let mut out = fs::File::create_new(dir.join(format!("{name}.plan")))?;
    out.write_all(&b)?;
    println!("{name} plan SHA-256 {}", hash(&b));
    Ok(())
}
