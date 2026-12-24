use super::*;
#[repr(C)]
#[derive(Default)]
struct Io {
    read: u64,
    write: u64,
    other: u64,
    rb: u64,
    wb: u64,
    ob: u64,
}
#[link(name = "kernel32")]
extern "system" {
    fn GetSystemTimes(i: *mut u64, k: *mut u64, u: *mut u64) -> i32;
    fn GetCurrentProcess() -> *mut std::ffi::c_void;
    fn GetProcessIoCounters(p: *mut std::ffi::c_void, v: *mut Io) -> i32;
    fn GetLocalTime(t: *mut u16);
}
#[derive(Default)]
pub struct Monitor {
    idle: u64,
    total: u64,
    bytes: u64,
    time: f64,
    pub history: Vec<f32>,
}
impl Monitor {
    pub fn poll(&mut self, t: f64, speed: f64) -> Option<String> {
        if t - self.time < 1. {
            return None;
        }
        let (mut i, mut k, mut u) = (0, 0, 0);
        let mut io = Io::default();
        unsafe {
            GetSystemTimes(&mut i, &mut k, &mut u);
            GetProcessIoCounters(GetCurrentProcess(), &mut io);
        }
        let cpu =
            100. * (1. - (i.saturating_sub(self.idle) as f64) / (k + u - self.total).max(1) as f64);
        let bytes = io.rb + io.wb;
        let disk = if self.time > 0. {
            bytes.saturating_sub(self.bytes) as f64 / (t - self.time) / 1e6
        } else {
            0.
        };
        self.bytes = bytes;
        self.idle = i;
        self.total = k + u;
        self.time = t;
        let (ram, free) = pipeline::ram();
        if self.history.len() >= 48 {
            self.history.remove(0);
        }
        self.history.push((speed / 1e6) as f32);
        Some(format!(
            "CPU {cpu:.0}%    •    RAM {}/{ram} GiB    •    Setup I/O {disk:.0} MB/s",
            ram.saturating_sub(free)
        ))
    }
}
pub fn finish(s: u64) -> String {
    let mut t = [0u16; 8];
    unsafe { GetLocalTime(t.as_mut_ptr()) };
    let m = (t[4] as u64 * 60 + t[5] as u64 + (t[6] as u64 + s) / 60) % 1440;
    format!("{:02}:{:02}", m / 60, m % 60)
}
