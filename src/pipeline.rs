use super::*;
use std::sync::{
    mpsc::{channel, sync_channel, Receiver, SyncSender},
    Arc,
};
#[repr(C)]
#[derive(Default)]
struct Memory {
    len: u32,
    load: u32,
    physical: u64,
    available: u64,
    rest: [u64; 5],
}
#[link(name = "kernel32")]
extern "system" {
    fn GlobalMemoryStatusEx(p: *mut Memory) -> i32;
}
pub fn ram() -> (u64, u64) {
    let mut m = Memory::default();
    m.len = std::mem::size_of::<Memory>() as u32;
    unsafe {
        GlobalMemoryStatusEx(&mut m);
    }
    (m.physical >> 30, m.available >> 30)
}
pub fn depth(mode: Mode) -> usize {
    let free = ram().1;
    let cap = match mode {
        Mode::Quiet => 1,
        Mode::Balanced => 3,
        Mode::Maximum => 8,
        _ => 5,
    };
    cap.min(if free < 3 {
        1
    } else if free < 8 {
        3
    } else {
        8
    })
}
enum Op {
    Barrier(SyncSender<()>),
    Write(Arc<File>, Vec<u8>),
    Finish(Arc<File>, u64),
}
fn apply(op: Op) -> Result<Option<Vec<u8>>> {
    match op {
        Op::Barrier(tx) => {
            let _ = tx.send(());
            Ok(None)
        }
        Op::Write(f, b) => {
            (&*f).write_all(&b)?;
            Ok(Some(b))
        }
        Op::Finish(f, t) => {
            f.set_modified(std::time::UNIX_EPOCH + Duration::from_secs(t))?;
            Ok(None)
        }
    }
}
pub struct Output {
    tx: Option<SyncSender<Op>>,
    pool: Receiver<Vec<u8>>,
    local: Vec<u8>,
}
impl Output {
    pub fn flush_queue(&mut self) -> Result<()> {
        if self.tx.is_some() {
            let (tx, rx) = sync_channel(0);
            self.send(Op::Barrier(tx))?;
            rx.recv()?;
        }
        Ok(())
    }
    fn send(&mut self, op: Op) -> Result<()> {
        if let Some(tx) = &self.tx {
            tx.send(op).map_err(|_| anyhow::anyhow!("Output stopped"))?
        } else if let Some(b) = apply(op)? {
            self.local = b
        }
        Ok(())
    }
    pub fn copy(
        &mut self,
        file: File,
        r: &mut dyn Read,
        time: Option<u64>,
        hash: bool,
    ) -> Result<String> {
        let f = Arc::new(file);
        let mut sha = Sha256::new();
        let mut size = 0u64;
        loop {
            if STOP.load(Relaxed) {
                bail!("Paused")
            }
            let mut b = if self.tx.is_some() {
                self.pool
                    .try_recv()
                    .unwrap_or_else(|_| std::mem::take(&mut self.local))
            } else {
                std::mem::take(&mut self.local)
            };
            b.resize(262144, 0);
            let n = r.read(&mut b)?;
            if n == 0 {
                self.local = b;
                break;
            }
            if hash {
                sha.update(&b[..n]);
            }
            size += n as u64;
            b.truncate(n);
            self.send(Op::Write(f.clone(), b))?;
        }
        if let Some(t) = time {
            self.send(Op::Finish(f, t))?
        }
        Ok(if hash {
            format!("{:X}", sha.finalize())
        } else {
            size.to_string()
        })
    }
}
pub fn buffered(mode: Mode, work: impl FnOnce(&mut Output) -> Result<Table>) -> Result<Table> {
    thread::scope(|scope| {
        let (back, pool) = channel();
        let (tx, rx) = sync_channel(depth(mode) * 4);
        let writer = if mode != Mode::Quiet {
            Some(scope.spawn(move || -> Result<()> {
                for op in rx {
                    if let Some(b) = apply(op)? {
                        let _ = back.send(b);
                    }
                }
                Ok(())
            }))
        } else {
            None
        };
        let mut out = Output {
            tx: writer.is_some().then_some(tx),
            pool,
            local: vec![],
        };
        let result = work(&mut out);
        drop(out);
        if let Some(handle) = writer {
            handle
                .join()
                .map_err(|_| anyhow::anyhow!("Writer exited"))??
        }
        result
    })
}
pub fn stage(src: &Path, cache: &Path) -> Result<()> {
    let dest = cache.join(TTW);
    let tmp = cache.join("TTW.partial");
    for p in [&dest, &tmp] {
        if p.try_exists()? {
            fs::remove_file(p)?
        }
    }
    let mut input = File::open(src)?;
    let mut out = File::create_new(&tmp)?;
    let mut buf = vec![0; 4194304];
    loop {
        if STOP.load(Relaxed) {
            bail!("Paused during SSD caching")
        }
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
        DONE.fetch_add(n as u64, Relaxed);
    }
    drop(out);
    rename(&tmp, &dest)
}

#[cfg(test)]
#[test]
fn ordered_writes() -> Result<()> {
    let file = std::env::temp_dir().join(format!("wsg-{}.tmp", std::process::id()));
    let bytes = (0..3_100_003).map(|n| (n % 251) as u8).collect::<Vec<_>>();
    buffered(Mode::Auto, |w| {
        let h = w.copy(
            File::create_new(&file)?,
            &mut &bytes[..],
            Some(1234567890),
            true,
        )?;
        assert_eq!(h, format!("{:X}", Sha256::digest(&bytes)));
        Ok(Table::new())
    })?;
    assert_eq!(fs::read(&file)?, bytes);
    fs::remove_file(file)?;
    Ok(())
}
