use super::*;
use rayon::ThreadPool;
use std::collections::HashSet;

pub static CHECKED: AtomicU64 = AtomicU64::new(0);
pub static FIXED: AtomicU64 = AtomicU64::new(0);
pub static EXTRACTED: AtomicU64 = AtomicU64::new(0);
pub static FILES: AtomicU64 = AtomicU64::new(0);
pub static CREDIT: AtomicU64 = AtomicU64::new(0);
pub static BATCH: AtomicBool = AtomicBool::new(false);

pub struct Plan {
    pub file: PathBuf,
    pub id: String,
    pub files: Table,
    pub bytes: u64,
    pub entries: u64,
}

impl Plan {
    pub fn read(file: PathBuf, id: &str, seen: &mut HashSet<String>) -> Result<Self> {
        let idx = indexed::load(&file, id)?;
        let mut files = Table::new();
        let mut bytes = 0;
        let mut entries = 0;
        for catalog::Group(_, len, sha, dir, names) in idx.groups {
            entries += names.len() as u64;
            if dir {
                continue;
            }
            for (key, _) in names {
                ensure!(clean(Path::new(&key))? == key && !key.starts_with(".wsg-"));
                ensure!(
                    seen.insert(key.to_lowercase()),
                    "Conflicting archive target {key}"
                );
                bytes += len;
                files.insert(key, sha.clone());
            }
        }
        Ok(Self {
            file,
            id: id.into(),
            files,
            bytes,
            entries,
        })
    }
    pub fn check(&self, base: &Path, pool: &ThreadPool, progress: bool) -> Result<Table> {
        let stamps=indexed::ordered_plugins(&self.file,&self.id)?;
        let bad: Result<Vec<_>> = pool.install(|| {
            self.files
                .par_iter()
                .map(|(k, h)| -> Result<_> {
                    ensure!(!STOP.load(Relaxed), "Paused");
                    let p = base.join(k);
                    let result = digest_len(&p);
                    let ok = result.as_ref().is_ok_and(|(v, _)| v == h)
                        && stamps.get(k).is_none_or(|s| indexed::time_matches(&p,*s));
                    ensure!(!STOP.load(Relaxed), "Paused");
                    if progress {
                        CHECKED.fetch_add(1, Relaxed);
                        CREDIT.fetch_add(result.map_or(0, |(_, len)| len / 4), Relaxed);
                        if !BATCH.load(Relaxed) {
                            indexed::STEP.fetch_add(1, Relaxed);
                        }
                    }
                    Ok((!ok).then(|| (k.clone(), h.clone())))
                })
                .collect()
        });
        Ok(bad?.into_iter().flatten().collect())
    }
    pub fn recover(
        &self,
        base: &Path,
        bad: &Table,
        report: &(impl Fn(String) + Sync),
    ) -> Result<()> {
        if bad.is_empty() {
            return Ok(());
        }
        ensure!(!STOP.load(Relaxed), "Paused");
        report(format!(
            "Restoring {} files from {} • first {}",
            bad.len(),
            self.file.display(),
            bad.keys().next().unwrap()
        ));
        let restored =
            indexed::restore_inner(&self.file, base, &self.id, Some(bad), Mode::Quiet, true)?;
        ensure!(&restored == bad, "Incomplete recovery");
        for (k, h) in bad {
            ensure!(
                digest(&base.join(k))? == *h,
                "SHA-256 failed after retry for {k}"
            );
        }
        Ok(())
    }
    pub fn verify(
        &self,
        base: &Path,
        pool: &ThreadPool,
        published: bool,
        report: &(impl Fn(String) + Sync),
    ) -> Result<()> {
        let start = Instant::now();
        report(format!(
            "Checking SHA-256 for {}",
            self.file.file_name().unwrap().to_string_lossy()
        ));
        let bad = self.check(base, pool, true)?;
        ensure!(
            !published || bad.is_empty(),
            "Published game changed. Run Full Repair."
        );
        self.recover(base, &bad, report)?;
        FIXED.fetch_add(bad.len() as u64, Relaxed);
        let elapsed = start.elapsed().as_secs_f64();
        report(format!(
            "SHA-256 {} • {} files • {} restored • {:.2}s • {:.1} MiB/s",
            self.file.file_name().unwrap().to_string_lossy(),
            self.files.len(),
            bad.len(),
            elapsed,
            self.bytes as f64 / 1048576. / elapsed.max(0.001)
        ));
        Ok(())
    }
}
pub fn pool(d: win::Disk, mode: Mode) -> Result<ThreadPool> {
    let n = if perf::solid(d) {
        mode.limit(true).min(4)
    } else {
        1
    };
    Ok(rayon::ThreadPoolBuilder::new().num_threads(n).build()?)
}
pub fn cache(
    request: bool,
    separate: bool,
    disks: [win::Disk; 3],
    space: u64,
    required: u64,
) -> bool {
    request
        && separate
        && perf::solid(disks[1])
        && space >= required + 16
        && (!perf::solid(disks[0]) || disks[1] == win::Disk::Nvme && disks[0] != win::Disk::Nvme)
}

pub struct Batch;
impl Batch {
    pub fn begin() -> Self {
        BATCH.store(true, Relaxed);
        Self
    }
}
impl Drop for Batch {
    fn drop(&mut self) {
        BATCH.store(false, Relaxed)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use win::Disk::*;
    #[test]
    fn caching() {
        let d = [Hdd, Nvme, Hdd];
        assert!(cache(true, true, d, 111, 95));
        assert!(!cache(true, true, d, 110, 95));
        assert!(!cache(true, false, d, 111, 95));
        assert!(!cache(false, true, d, 111, 95));
        assert!(!cache(true, true, [Nvme, Nvme, Ssd], 111, 95));
    }
    #[test]
    fn checksum_scan() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("scan-{}", std::process::id()));
        fs::create_dir(&dir)?;
        fs::write(dir.join("ok"), b"sample")?;
        fs::write(dir.join("bad"), b"Sample")?;
        let h = digest(&dir.join("ok"))?;
        let p = Plan {
            file: dir.clone(),
            id: String::new(),
            files: ["ok", "bad", "missing"]
                .iter()
                .map(|s| (s.to_string(), h.clone()))
                .collect(),
            bytes: 18,
            entries: 3,
        };
        let pool = pool(Ssd, Mode::Balanced)?;
        assert_eq!(
            p.check(&dir, &pool, false)?.into_keys().collect::<Vec<_>>(),
            vec!["bad", "missing"]
        );
        fs::write(dir.join("bad"), b"sample")?;
        fs::write(dir.join("missing"), b"sample")?;
        assert!(p.check(&dir, &pool, false)?.is_empty());
        for k in p.files.keys() {
            fs::remove_file(dir.join(k))?
        }
        fs::remove_dir(dir)?;
        Ok(())
    }
}
#[cfg(test)]
#[test]
#[ignore = "Requires a complete local WSG archive set"]
fn archive_roundtrip() -> Result<()> {
    let source = PathBuf::from(std::env::var("WSG_ARCHIVES")?);
    let extra = std::env::var_os("WSG_TEST_SALVO").map(PathBuf::from);
    let refresh = std::env::var_os("WSG_REFRESH").map(PathBuf::from);
    let scratch = std::env::temp_dir().join(format!("roundtrip-{}", std::process::id()));
    fs::create_dir(&scratch)?;
    let mut seen = HashSet::new();
    let mut files = 0;
    let pool = pool(win::Disk::Ssd, Mode::Balanced)?;
    let mut archives = packages();
    if extra.is_some() {
        archives.insert(archives.len()-1, (variant::PACK.into(),variant::id().into()));
        archives.insert(archives.len()-1, (variant::SALVO_UPDATE.into(),variant::update_id(true).into()));
    }
    for (name, id) in archives {
        if name == TTW {
            seen.clear()
        }
        let supplement=matches!(name.as_str(),variant::WSG_UPDATE|variant::SALVO_UPDATE);
        let dir = if supplement {
            refresh.as_ref().unwrap_or(&source)
        } else if name==variant::PACK {
            extra.as_ref().unwrap()
        } else { &source };
        let mut p = Plan::read(dir.join(&name), &id, &mut seen)?;
        files += p.files.len();
        let idx = indexed::load(&p.file, &id)?;
        let sample = idx
            .groups
            .iter()
            .filter(|g| !g.3 && g.1 > 0 && (!supplement || g.4[0].1.is_some()))
            .min_by_key(|g| g.1)
            .context("No nonempty file")?;
        p.bytes = sample.1;
        let key = &sample.4[0].0;
        p.files.retain(|k, _| k == key);
        ensure!(p.files.len() == 1);
        let target = scratch.join(key);
        fs::create_dir_all(target.parent().unwrap())?;
        fs::write(&target, b"Corrupt test sample")?;
        ensure!(p.check(&scratch, &pool, false)?.len() == 1);
        p.verify(&scratch, &pool, false, &|s| println!("{s}"))?;
        ensure!(p.check(&scratch, &pool, false)?.is_empty());
        if supplement {
            let f=OpenOptions::new().write(true).open(&target)?;
            f.set_modified(std::time::SystemTime::now())?;
            drop(f);
            ensure!(p.check(&scratch, &pool, false)?.len()==1);
            p.verify(&scratch, &pool, false, &|s| println!("{s}"))?;
            ensure!(p.check(&scratch, &pool, false)?.is_empty());
        }
        fs::remove_file(target)?;
    }
    assert_eq!(files, 205310 + if extra.is_some() { variant::FILES + 171 + 13 } else { 0 });
    fs::remove_dir_all(scratch)?;
    Ok(())
}
