use super::*;
use catalog::*;
use std::{
    collections::VecDeque,
    io::{Seek, SeekFrom},
    sync::{Arc, Mutex},
};
pub static FILE: Mutex<String> = Mutex::new(String::new());
pub static STEP: AtomicU64 = AtomicU64::new(0);
pub static STEPS: AtomicU64 = AtomicU64::new(1);
pub static RESTORED: AtomicU64 = AtomicU64::new(0);
pub static DEEP: AtomicBool = AtomicBool::new(false);
pub static RECOVER: AtomicBool = AtomicBool::new(false);
pub fn load(src: &Path, h: &str) -> Result<Index> {
    let n = src.file_name().unwrap().to_str().unwrap();
    let size = src.metadata()?.len();
    let line = include_str!("../assets/maps.txt")
        .lines()
        .chain(variant::MAP.lines())
        .chain(variant::REFRESH.lines())
        .find(|s| s.starts_with(&format!("{n} {size} ")))
        .with_context(|| format!("Wrong version or damaged archive {n} ({size} bytes)"))?;
    let parts = line.split_whitespace().collect::<Vec<_>>();
    ensure!(parts[2] == h, "Unexpected archive ID");
    let path = std::env::current_exe()?
        .parent()
        .unwrap()
        .join("Index")
        .join(parts[3]);
    #[cfg(test)]
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("Index")
        .join(path.file_name().unwrap());
    let b = fs::read(&path).with_context(|| path.display().to_string())?;
    ensure!(hash(&b) == parts[4], "Index for {n} is damaged");
    let mut idx: Index = serde_json::from_slice(&zstd::bulk::decompress(&b, 128 << 20)?)?;
    // The v2.8 supplements own both renamed profiles and three shared INIs.
    // Prune at index load so extraction, recovery and audit see identical targets.
    if n.starts_with("part") || n == variant::PACK {
        for group in &mut idx.groups {
            group.4.retain(|(key, _)| {
                !key.starts_with("profiles\\") && !update_paths::REPLACED.contains(&key.as_str())
            });
        }
        idx.groups.retain(|group| !group.4.is_empty());
    }
    Ok(idx)
}
pub fn archive_sha(n: &str, size: u64) -> Option<&'static str> {
    include_str!("../assets/maps.txt")
        .lines()
        .chain(variant::MAP.lines())
        .chain(variant::REFRESH.lines())
        .find(|s| s.starts_with(&format!("{n} {size} ")))?
        .split_whitespace()
        .nth(5)
}
struct Stream<'a> {
    file: File,
    idx: &'a Index,
    next: usize,
    buf: VecDeque<Vec<u8>>,
    pos: u64,
    width: usize,
    partial: bool,
}
impl Stream<'_> {
    fn refill(&mut self) -> Result<()> {
        let i = self
            .idx
            .frames
            .partition_point(|f| f.start + f.raw as u64 <= self.pos);
        ensure!(i < self.idx.frames.len(), "Unexpected end of archive");
        if i < self.next && i + self.buf.len() >= self.next {
            while self.next - self.buf.len() < i {
                self.buf.pop_front();
            }
            if !self.buf.is_empty() {
                return Ok(());
            }
        }
        self.buf.clear();
        let end = (i + self.width).min(self.idx.frames.len());
        let slice = &self.idx.frames[i..end];
        self.file.seek(SeekFrom::Start(slice[0].offset))?;
        let mut blocks = vec![];
        for f in slice {
            if STOP.load(Relaxed) {
                bail!("Paused")
            }
            let mut b = vec![0; f.size];
            self.file.read_exact(&mut b)?;
            blocks.push(b);
        }
        let dict = &self.idx.dict;
        let data = blocks
            .into_par_iter()
            .zip(slice)
            .map(|(b, f)| decode(f, &b, dict))
            .collect::<Result<Vec<_>>>()?;
        self.buf = data.into();
        self.next = end;
        Ok(())
    }
    fn consume(&mut self, mut len: u64, mut dest: impl Write) -> Result<String> {
        let mut sha = Sha256::new();
        while len > 0 {
            self.refill()?;
            let f = &self.idx.frames[self.next - self.buf.len()];
            let from = (self.pos - f.start) as usize;
            let n = (len as usize).min(f.raw - from);
            let b = &self.buf[0][from..from + n];
            sha.update(b);
            dest.write_all(b)?;
            len -= n as u64;
            self.pos += n as u64;
            if !self.partial {
                DONE.fetch_add((n as u64 * f.size as u64) / f.raw as u64, Relaxed);
            }
        }
        Ok(format!("{:X}", sha.finalize()))
    }
}
fn target(p: &Path, len: u64) -> Result<File> {
    if p.try_exists()? {
        win::check_path(p)?;
        retry_io(|| fs::remove_file(p))?
    }
    let f = retry_io(|| File::create_new(p)).with_context(|| p.display().to_string())?;
    if len >= 1 << 20 {
        f.set_len(len)?
    }
    Ok(f)
}
fn stamp(f: &File, t: Option<u64>) -> Result<()> {
    if let Some(s) = solid::timestamp(t) {
        f.set_modified(std::time::UNIX_EPOCH + Duration::from_secs(s))?
    }
    Ok(())
}
pub fn time_matches(p: &Path, expected: u64) -> bool {
    p.metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .is_some_and(|t| t.as_secs() == expected)
}
pub fn ordered_plugins(src: &Path, h: &str) -> Result<BTreeMap<String, u64>> {
    let mut stamps = BTreeMap::new();
    if src
        .file_name()
        .is_some_and(|n| n == variant::WSG_UPDATE || n == variant::SALVO_UPDATE)
    {
        for g in load(src, h)?.groups {
            for (key, t) in g.4 {
                if let Some(stamp) = t {
                    stamps.insert(key, stamp);
                }
            }
        }
    }
    Ok(stamps)
}
type Task = (PathBuf, Option<u64>, Arc<Vec<u8>>);
fn flush(queue: &mut Vec<Task>, pool: &rayon::ThreadPool) -> Result<()> {
    pool.install(|| {
        queue.par_drain(..).try_for_each(|(p, t, b)| -> Result<()> {
            if STOP.load(Relaxed) {
                bail!("Paused")
            }
            let mut f = target(&p, b.len() as u64)?;
            f.write_all(&b)?;
            stamp(&f, t)?;
            RESTORED.fetch_add(1, Relaxed);
            Ok(())
        })
    })
}
pub fn restore(
    src: &Path,
    dest: &Path,
    h: &str,
    filter: Option<&Table>,
    mode: Mode,
) -> Result<Table> {
    restore_inner(src, dest, h, filter, mode, false)
}
pub fn restore_inner(
    src: &Path,
    dest: &Path,
    h: &str,
    filter: Option<&Table>,
    mode: Mode,
    retry: bool,
) -> Result<Table> {
    let idx = load(src, h)?;
    let file = OpenOptions::new().read(true).share_mode(1).open(src)?;
    let partial = filter.is_some();
    let fast = perf::solid(system::disk(dest));
    let wide = mode != Mode::Quiet
        && pipeline::ram().1 >= 5
        && thread::available_parallelism().is_ok_and(|n| n.get() > 3);
    let free = pipeline::ram().1;
    let width = if partial || !wide || mode == Mode::Fixed(1) {
        1
    } else if free >= 16
        && system::disk(src) == win::Disk::Hdd
        && idx
            .frames
            .iter()
            .all(|f| f.raw <= 16 << 20 && f.size <= 20 << 20)
    {
        3
    } else {
        2
    };
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(if fast && wide {
            mode.limit(true).min(4)
        } else {
            1
        })
        .build()?;
    let mut stream = Stream {
        file,
        idx: &idx,
        next: 0,
        buf: VecDeque::new(),
        pos: 0,
        width,
        partial,
    };
    let mut table = Table::new();
    let mut queue = vec![];
    let mut queued = 0;
    let mut parents = std::collections::HashSet::new();
    let mut last_tick = Instant::now();
    if !engine::BATCH.load(Relaxed) && !retry {
        STEPS.store(idx.groups.iter().map(|g| g.4.len() as u64).sum(), Relaxed);
        STEP.store(0, Relaxed);
    }
    let limit = if wide && free >= 10 {
        16 << 20
    } else if wide {
        8 << 20
    } else {
        2 << 20
    };
    let mut done = 0;
    let mut checkpoint = Instant::now();
    for Group(pos, len, sha, dir, names) in &idx.groups {
        if STOP.load(Relaxed) {
            bail!("Paused")
        }
        if let Some(want) = filter {
            if !names.iter().any(|(k, _)| want.contains_key(k)) {
                continue;
            }
        }
        let mut targets = vec![];
        for (key, t) in names {
            if filter.is_some_and(|f| !f.contains_key(key)) {
                continue;
            }
            ensure!(clean(Path::new(key))? == *key && !key.starts_with(".wsg-"));
            let p = dest.join(key);
            if *dir {
                fs::create_dir_all(&p)?;
                continue;
            }
            let parent = p.parent().unwrap();
            if !parents.contains(parent) {
                fs::create_dir_all(parent)?;
                parents.insert(parent.to_path_buf());
            }
            table.insert(key.clone(), sha.clone());
            if !partial
                && RECOVER.load(Relaxed)
                && p.metadata().is_ok_and(|m| m.is_file() && m.len() == *len)
                && digest(&p)? == *sha
                && (!key.contains(" - Profile Load Order\\")
                    || t.is_some_and(|s| time_matches(&p, s)))
            {
                continue;
            }
            targets.push((p, *t));
        }
        if !partial || !retry {
            STEP.fetch_add(names.len() as u64, Relaxed);
        }
        if targets.is_empty() {
            continue;
        }
        if last_tick.elapsed().as_millis() > 100 || *len > 1 << 24 {
            *FILE.lock().unwrap() = names[0].0.clone();
            last_tick = Instant::now()
        }
        if !partial {
            while stream.pos < *pos {
                stream.refill()?;
                let f = &idx.frames[stream.next - stream.buf.len()];
                stream.pos = (*pos).min(f.start + f.raw as u64);
            }
        }
        stream.pos = *pos;
        if *len <= limit {
            let mut data = Vec::with_capacity(*len as usize);
            ensure!(
                stream.consume(*len, &mut data)? == *sha,
                "File digest mismatch {}",
                names[0].0
            );
            let data = Arc::new(data);
            queued += *len;
            for (p, t) in targets {
                queue.push((p, t, data.clone()));
                if queue.len() >= 128 || queued >= limit {
                    flush(&mut queue, &pool)?;
                    queued = 0
                }
            }
        } else {
            flush(&mut queue, &pool)?;
            queued = 0;
            for (j, (p, t)) in targets.iter().enumerate() {
                let mut f = target(p, *len)?;
                if j == 0 {
                    ensure!(
                        stream.consume(*len, &mut f)? == *sha,
                        "File digest mismatch {}",
                        p.display()
                    )
                } else {
                    let mut source = File::open(&targets[0].0)?;
                    ensure!(io::copy(&mut source, &mut f)? == *len);
                    ensure!(digest(p)? == *sha)
                }
                stamp(&f, *t)?;
                RESTORED.fetch_add(1, Relaxed);
            }
        }
        // Bound outstanding writes on slow destinations. Resume rehashes each file.
        if !partial && !queue.is_empty() && checkpoint.elapsed() >= Duration::from_secs(2) {
            flush(&mut queue, &pool)?;
            queued = 0;
            checkpoint = Instant::now();
        }
        done += 1;
    }
    flush(&mut queue, &pool)?;
    if !partial {
        let end = idx.frames.last().unwrap();
        while stream.pos < end.start + end.raw as u64 {
            stream.refill()?;
            let f = &idx.frames[stream.next - stream.buf.len()];
            stream.pos = f.start + f.raw as u64;
        }
    }
    if partial {
        ensure!(done > 0, "No matching repair records");
        if !retry {
            DONE.fetch_add(src.metadata()?.len(), Relaxed);
        }
    }
    Ok(table)
}
pub fn verify(base: &Path, t: &Table, pool: &rayon::ThreadPool) -> Result<()> {
    pool.install(|| {
        t.par_iter().try_for_each(|(k, h)| -> Result<()> {
            ensure!(clean(Path::new(k))? == *k);
            ensure!(digest(&base.join(k))? == *h, "Verification failed {k}");
            STEP.fetch_add(1, Relaxed);
            Ok(())
        })
    })
}
