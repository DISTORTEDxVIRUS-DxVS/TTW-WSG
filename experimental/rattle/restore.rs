use crate::{frames, Index};
use anyhow::{ensure, Context, Result};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

pub(crate) fn child(root: &Path, key: &str) -> Result<PathBuf> {
    let mut p = root.to_owned();
    for part in key.split('\\') {
        let upper = part
            .split('.')
            .next()
            .unwrap()
            .trim_end()
            .to_ascii_uppercase();
        let device = matches!(
            upper.as_str(),
            "CON" | "NUL" | "PRN" | "AUX" | "CONIN$" | "CONOUT$"
        ) || (upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper[3..].chars().count() == 1
            && upper.ends_with(|c: char| c.is_ascii_digit() || "¹²³".contains(c));
        ensure!(
            !device
                && !part.is_empty()
                && !part.ends_with(['.', ' '])
                && !part
                    .chars()
                    .any(|c| c.is_control() || "/:<>\"|?*".contains(c)),
            "unsafe component in {key}"
        );
        p.push(part);
    }
    Ok(p)
}

fn create(p: &Path) -> Result<File> {
    fs::create_dir_all(p.parent().context("missing parent")?)?;
    Ok(File::create_new(p).with_context(|| format!("create {}", p.display()))?)
}
fn check(p: &Path, sha: &str, len: u64) -> Result<()> {
    let mut h = Sha256::new();
    let n = io::copy(&mut File::open(p)?, &mut h)?;
    ensure!(
        n == len && format!("{:X}", h.finalize()) == sha,
        "readback mismatch {}",
        p.display()
    );
    Ok(())
}

#[derive(Default)]
pub struct Restore {
    pub files: usize,
    group: usize,
    done: u64,
    digest: Sha256,
    writer: Option<File>,
}
impl Restore {
    pub fn consume(
        &mut self,
        idx: &Index,
        root: Option<&Path>,
        start: u64,
        data: &[u8],
    ) -> Result<()> {
        while let Some((pos, len, sha, dir, names)) = idx.groups.get(self.group) {
            ensure!(!names.is_empty(), "empty group");
            if *dir {
                ensure!(*len == 0, "directory with contents");
                for (k, _) in names {
                    let p = child(root.unwrap_or(Path::new("")), k)?;
                    if root.is_some() {
                        fs::create_dir_all(p)?;
                    }
                }
                self.group += 1;
                continue;
            }
            let (off, n) = frames::segment(start, data.len() as u64, *pos, *len, self.done)
                .context("unordered file spans")?;
            if *pos + self.done > start + data.len() as u64 || (n == 0 && self.done < *len) {
                break;
            }
            if let Some(base) = root {
                if self.writer.is_none() {
                    self.writer = Some(create(&child(base, &names[0].0)?)?);
                }
            }
            let slice = &data[off as usize..(off + n) as usize];
            self.digest.update(slice);
            if let Some(w) = &mut self.writer {
                w.write_all(slice)?;
            }
            self.done += n;
            if self.done < *len {
                break;
            }
            ensure!(
                format!("{:X}", self.digest.finalize_reset()) == *sha,
                "content mismatch at group {}",
                self.group
            );
            drop(self.writer.take());
            let base = root.unwrap_or(Path::new(""));
            let first = child(base, &names[0].0)?;
            for (i, (key, _)) in names.iter().enumerate() {
                let target = child(base, key)?;
                if root.is_some() {
                    if i != 0 {
                        io::copy(&mut File::open(&first)?, &mut create(&target)?)?;
                    }
                    check(&target, sha, *len)?;
                }
                self.files += 1;
            }
            self.group += 1;
            self.done = 0;
        }
        Ok(())
    }
    pub fn finish(&self, idx: &Index) -> Result<()> {
        ensure!(
            self.group == idx.groups.len() && self.writer.is_none(),
            "unfinished file reconstruction"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_paths() {
        for k in [
            "..\\x",
            "C:\\mods",
            "\\share",
            "a/b",
            "file:stream",
            "x\\NUL.txt",
            "COM1",
            "a. ",
            "a\\\\b",
        ] {
            assert!(child(Path::new("test"), k).is_err(), "{k}");
        }
        assert!(child(Path::new("test"), "mods\\Example\\data.bin").is_ok());
    }
    #[test]
    fn crossing() {
        assert_eq!(frames::segment(0, 6, 4, 5, 0), Some((4, 2)));
        assert_eq!(frames::segment(6, 7, 4, 5, 2), Some((0, 3)));
        assert_eq!(frames::segment(7, 6, 4, 5, 2), None);
        assert_eq!(frames::segment(0, 6, u64::MAX, 1, 0), None);
    }
    #[test]
    fn roundtrip() -> Result<()> {
        let root = std::env::temp_dir().join(format!("wsg-proof-test-{}", std::process::id()));
        fs::create_dir(&root)?;
        let mut idx = Index {
            frames: vec![],
            dict: vec![],
            groups: vec![
                (
                    2,
                    4,
                    crate::hash(b"abcd"),
                    false,
                    vec![("a".into(), None), ("b".into(), None)],
                ),
                (6, 0, crate::hash(b""), false, vec![("empty".into(), None)]),
            ],
        };
        let mut r = Restore::default();
        r.consume(&idx, Some(&root), 0, b"__ab")?;
        assert!(r.finish(&idx).is_err());
        r.consume(&idx, Some(&root), 4, b"cd")?;
        r.finish(&idx)?;
        assert_eq!(fs::read(root.join("b"))?, b"abcd");
        assert!(create(&root.join("a")).is_err());
        assert_eq!(r.files, 3);
        idx.groups[0].2 = crate::hash(b"bad");
        assert!(Restore::default()
            .consume(&idx, None, 0, b"__abcd")
            .is_err());
        for k in ["a", "b", "empty"] {
            fs::remove_file(root.join(k))?;
        }
        fs::remove_dir(root)?;
        Ok(())
    }
}
