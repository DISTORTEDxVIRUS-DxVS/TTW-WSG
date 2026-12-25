use super::*;
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender};
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mode {
    Auto,
    Quiet,
    Balanced,
    Maximum,
    Fixed(usize),
}
impl Mode {
    pub fn parse(s: &str) -> Result<Self> {
        Ok(match s.to_ascii_lowercase().as_str() {
            "auto" | "0" => Self::Auto,
            "quiet" => Self::Quiet,
            "balanced" => Self::Balanced,
            "maximum" => Self::Maximum,
            "1" | "2" | "3" | "4" => Self::Fixed(s.parse()?),
            _ => bail!("Use auto, quiet, balanced or maximum"),
        })
    }
    pub fn limit(self, fast: bool) -> usize {
        let cores = thread::available_parallelism().map_or(2, usize::from);
        match self {
            Self::Quiet => 1,
            Self::Balanced => {
                if fast {
                    2
                } else {
                    1
                }
            }
            Self::Maximum => 4,
            Self::Fixed(n) => n,
            Self::Auto => {
                if fast {
                    4
                } else {
                    1
                }
            }
        }
        .min(cores)
    }
}
pub fn solid(d: win::Disk) -> bool {
    matches!(d, win::Disk::Nvme | win::Disk::Ssd)
}
pub struct Scheduler {
    pub n: usize,
    prev: f64,
    cap: usize,
    auto: bool,
    unknown: bool,
    cooldown: u8,
}
impl Scheduler {
    pub fn new(mode: Mode, disks: [win::Disk; 3]) -> Self {
        let fast = solid(disks[0]) && solid(disks[1]);
        let cap = mode.limit(fast);
        Self {
            n: if mode == Mode::Auto { 1 } else { cap },
            prev: 0.,
            cooldown: 0,
            cap,
            auto: mode == Mode::Auto,
            unknown: disks[0] == win::Disk::Unknown && solid(disks[1]),
        }
    }
    pub fn sample(&mut self, speed: f64) {
        if !self.auto {
            return;
        }
        if self.unknown && speed > 280. {
            self.cap = Mode::Auto.limit(true).min(2)
        }
        if self.prev > 0. && speed < self.prev * 0.82 && self.n > 1 {
            self.n -= 1;
            self.cooldown = 2;
        } else if self.cooldown > 0 {
            self.cooldown -= 1;
        } else if self.prev == 0. || speed > self.prev * 1.06 {
            self.n = (self.n + 1).min(self.cap);
        }
        self.prev = speed;
    }
}
fn read_window(mode: Mode, disk: win::Disk, free: u64) -> (usize, usize) {
    let depth = pipeline::depth(mode);
    if free < 4 {
        (1, 512 << 10)
    } else if disk == win::Disk::Hdd && free >= 12 {
        (depth.min(4), 4 << 20)
    } else {
        (depth, 2 << 20)
    }
}
#[test]
fn bounded_windows() {
    assert_eq!(read_window(Mode::Maximum, win::Disk::Nvme, 2), (1, 524288));
    let (n, b) = read_window(Mode::Auto, win::Disk::Hdd, 12);
    assert!(n * b <= 16 << 20);
}
// Bounded, recycled blocks. A blocked producer is released if decoding fails.
struct Ahead {
    rx: Receiver<Vec<u8>>,
    back: Sender<Vec<u8>>,
    buf: Vec<u8>,
    pos: usize,
}
impl Read for Ahead {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        if STOP.load(Relaxed) {
            return Err(io::Error::other("Paused"));
        }
        if self.pos == self.buf.len() {
            if self.pos != 0 {
                let _ = self.back.send(std::mem::take(&mut self.buf));
            }
            self.pos = 0;
            match self.rx.recv() {
                Ok(v) => self.buf = v,
                Err(_) => return Ok(0),
            }
        }
        let n = out.len().min(self.buf.len() - self.pos);
        out[..n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}
pub fn stream(
    src: &Path,
    hash: &str,
    mode: Mode,
    decode: impl FnOnce(&mut dyn Read) -> Result<Table>,
) -> Result<Table> {
    let mut file = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .custom_flags(0x08000000)
        .open(src)?;
    if mode == Mode::Quiet || mode == Mode::Fixed(1) {
        let mut r = Meter(file, Sha256::new());
        let records = decode(&mut r)?;
        ensure!(
            format!("{:X}", r.1.finalize()) == hash,
            "Archive SHA-256 mismatch"
        );
        return Ok(records);
    }
    thread::scope(|scope| {
        let (depth, block_size) = read_window(mode, system::disk(src), pipeline::ram().1);
        let (tx, rx) = sync_channel(depth);
        let (back, recycle) = channel::<Vec<u8>>();
        let producer = scope.spawn(move || -> Result<String> {
            let mut h = Sha256::new();
            loop {
                if STOP.load(Relaxed) {
                    bail!("Paused")
                }
                let mut block = recycle.try_recv().unwrap_or_default();
                block.resize(block_size, 0);
                let n = file.read(&mut block)?;
                if n == 0 {
                    break;
                }
                block.truncate(n);
                h.update(&block);
                if tx.send(block).is_err() {
                    break;
                }
                DONE.fetch_add(n as u64, Relaxed);
            }
            Ok(format!("{:X}", h.finalize()))
        });
        let mut r = Ahead {
            rx,
            back,
            buf: Vec::new(),
            pos: 0,
        };
        let decoded = decode(&mut r);
        drop(r);
        let actual = producer
            .join()
            .map_err(|_| anyhow::anyhow!("Archive reader stopped"))??;
        let t = decoded?;
        ensure!(actual == hash, "Archive SHA-256 mismatch");
        Ok(t)
    })
}
#[derive(Default)]
pub struct Rate {
    last: u64,
    when: f64,
    pub speed: f64,
}
impl Rate {
    pub fn eta(&mut self, t: f64, done: u64, total: u64) -> String {
        if done < self.last {
            self.last = done;
            self.when = t;
            self.speed = 0.;
        }
        let dt = t - self.when;
        if dt >= 2. {
            let rate = done.saturating_sub(self.last) as f64 / dt;
            self.speed = if self.speed == 0. {
                rate
            } else {
                if rate == 0. {
                    0.
                } else {
                    let weight = 1. - (-dt / 10.).exp();
                    self.speed + weight * (rate - self.speed)
                }
            };
            self.when = t;
            self.last = done;
        }
        if t < 5. || self.speed < 1. || done >= total {
            return String::new();
        }
        let avg = done as f64 / t;
        let estimate = if t < 20. {
            self.speed
        } else {
            0.7 * avg + 0.3 * self.speed.clamp(avg * 0.5, avg * 1.6)
        };
        let seconds = ((total - done) as f64 / estimate.max(1.)).ceil() as u64;
        format!(
            "   /   ~{}:{:02} left   /   ETA {}",
            seconds / 60,
            seconds % 60,
            stats::finish(seconds)
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_modes() {
        use win::Disk::*;
        for (label, mode) in [
            ("quiet", Mode::Quiet),
            ("auto", Mode::Auto),
            ("balanced", Mode::Balanced),
            ("maximum", Mode::Maximum),
        ] {
            assert_eq!(Mode::parse(label).unwrap(), mode);
            assert!((1..=4).contains(&mode.limit(true)));
        }
        assert_eq!(Mode::Quiet.limit(true), 1);
        assert_eq!(Mode::Balanced.limit(false), 1);
        assert!(Mode::parse("bad").is_err());
        let mut s = Scheduler::new(Mode::Auto, [Hdd, Nvme, Nvme]);
        s.sample(500.);
        assert_eq!(s.n, 1);
        let mut s = Scheduler::new(Mode::Auto, [Unknown, Nvme, Nvme]);
        s.sample(120.);
        assert_eq!(s.n, 1);
    }
    #[test]
    fn throttle() {
        let mut s = Scheduler {
            n: 1,
            prev: 0.,
            cap: 4,
            auto: true,
            unknown: false,
            cooldown: 0,
        };
        s.sample(400.);
        assert_eq!(s.n, 2);
        s.sample(520.);
        assert_eq!(s.n, 3);
        s.sample(200.);
        assert_eq!(s.n, 2);
        s.sample(300.);
        s.sample(340.);
        assert_eq!(s.n, 2);
        s.sample(400.);
        assert_eq!(s.n, 3);
    }
    #[test]
    fn stalled_eta() {
        let mut r = Rate::default();
        assert!(!r.eta(6., 600, 1200).is_empty());
        assert!(r.eta(10., 600, 1200).is_empty());
        assert!(r.eta(12., 800, 1200).contains("0:04"));
    }
    #[test]
    fn eta() {
        let mut r = Rate::default();
        assert!(r.eta(1., 10, 100).is_empty());
        assert!(r.eta(10., 100, 700).contains("1:00"));
        assert!(r.eta(20., 700, 700).is_empty());
    }
}
