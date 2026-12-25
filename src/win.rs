use anyhow::{ensure, Context, Result};
use std::{
    fs::{self, OpenOptions},
    mem,
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle},
    path::{Path, PathBuf},
    ptr,
};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    Storage::FileSystem::*,
    System::{Ioctl::IOCTL_STORAGE_QUERY_PROPERTY, IO::DeviceIoControl},
    UI::{
        Shell::SHGetFolderPathW,
        WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA},
    },
};
fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(Some(0)).collect()
}
pub fn version(exe: &Path) -> Result<()> {
    let p = wide(exe);
    unsafe {
        let len = GetFileVersionInfoSizeW(p.as_ptr(), ptr::null_mut());
        ensure!(
            len > 0 && len < 16_777_216,
            "Missing version information for FalloutNV.exe"
        );
        let mut data = vec![0u8; len as usize];
        ensure!(
            GetFileVersionInfoW(p.as_ptr(), 0, len, data.as_mut_ptr().cast()) != 0,
            "Cannot read game version"
        );
        let (mut info, mut bytes) = (ptr::null_mut(), 0u32);
        ensure!(
            VerQueryValueW(
                data.as_ptr().cast(),
                wide(Path::new("\\")).as_ptr(),
                &mut info,
                &mut bytes
            ) != 0
                && bytes >= mem::size_of::<VS_FIXEDFILEINFO>() as u32,
            "Missing game version"
        );
        let v = ptr::read_unaligned(info as *const VS_FIXEDFILEINFO);
        ensure!(
            v.dwFileVersionMS == 0x10004 && v.dwFileVersionLS == 525,
            "Select Steam New Vegas 1.4.0.525"
        );
    }
    Ok(())
}
pub fn preferences() -> Result<PathBuf> {
    let mut path = [0u16; 260];
    unsafe {
        ensure!(
            SHGetFolderPathW(ptr::null_mut(), 5, ptr::null_mut(), 0, path.as_mut_ptr()) == 0,
            "Cannot locate Documents"
        );
    }
    let p = PathBuf::from(String::from_utf16_lossy(
        &path[..path.iter().position(|x| *x == 0).unwrap_or(260)],
    ))
    .join(r"My Games\FalloutNV");
    ensure!(
        p.join("Fallout.ini").is_file() && p.join("FalloutPrefs.ini").is_file(),
        "Run the vanilla launcher and save Options first."
    );
    Ok(p)
}
pub fn modes(window: bool) -> Vec<String> {
    unsafe {
        let mut dm: DEVMODEW = mem::zeroed();
        dm.dmSize = mem::size_of::<DEVMODEW>() as u16;
        if EnumDisplaySettingsW(ptr::null(), ENUM_CURRENT_SETTINGS, &mut dm) == 0 {
            return vec![];
        }
        let current = (dm.dmPelsWidth, dm.dmPelsHeight);
        let mut list = Vec::new();
        let mut area: windows_sys::Win32::Foundation::RECT = mem::zeroed();
        if window {
            SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                (&mut area as *mut windows_sys::Win32::Foundation::RECT).cast(),
                0,
            );
        } else {
            list.push(current);
        }
        for i in 0..4096 {
            if EnumDisplaySettingsW(ptr::null(), i, &mut dm) == 0 {
                break;
            }
            let (w, h) = (dm.dmPelsWidth, dm.dmPelsHeight);
            if w < 800
                || h < 600
                || dm.dmBitsPerPel != 32
                || dm.Anonymous2.dmDisplayFlags & 2 != 0
                || w > current.0
                || h > current.1
            {
                continue;
            }
            if window
                && (w as i32 + 18 > area.right - area.left
                    || h as i32 + 48 > area.bottom - area.top)
            {
                continue;
            }
            if !list.contains(&(w, h)) {
                list.push((w, h))
            }
        }
        if window && area.right > area.left && area.bottom > area.top {
            for percent in [90u32, 80, 70] {
                let w = (current.0 * percent / 100) & !1;
                let h = (current.1 * percent / 100) & !1;
                if w >= 800
                    && h >= 600
                    && w + 18 <= (area.right - area.left) as u32
                    && h + 48 <= (area.bottom - area.top) as u32
                    && !list.contains(&(w, h))
                {
                    list.push((w, h));
                }
            }
        }
        list.sort_by_key(|&(w, h)| std::cmp::Reverse(w * h));
        list.iter().map(|(w, h)| format!("{w}x{h}")).collect()
    }
}
pub fn drive(p: &Path) -> String {
    format!(
        "{}:\\",
        p.display()
            .to_string()
            .chars()
            .next()
            .unwrap()
            .to_ascii_uppercase()
    )
}
pub fn free(p: &Path) -> Result<u64> {
    let mut n = 0;
    unsafe {
        ensure!(
            GetDiskFreeSpaceExW(
                wide(Path::new(&drive(p))).as_ptr(),
                &mut n,
                ptr::null_mut(),
                ptr::null_mut()
            ) != 0,
            "Cannot check free space at {}",
            p.display()
        );
    }
    Ok(n)
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Disk {
    Unknown,
    Hdd,
    Ssd,
    Nvme,
}
pub fn disk(p: &Path) -> Disk {
    let volume = format!(r"\\.\{}", drive(p).trim_end_matches('\\'));
    let Ok(f) = OpenOptions::new().access_mode(0).share_mode(7).open(volume) else {
        return Disk::Unknown;
    };
    let detected = probe(&f);
    if detected != Disk::Unknown {
        return detected;
    }
    use windows_sys::Win32::System::Ioctl::IOCTL_STORAGE_GET_DEVICE_NUMBER;
    let mut id = [0u32; 3];
    let mut bytes = 0;
    let ok = unsafe {
        DeviceIoControl(
            f.as_raw_handle(),
            IOCTL_STORAGE_GET_DEVICE_NUMBER,
            ptr::null(),
            0,
            id.as_mut_ptr().cast(),
            12,
            &mut bytes,
            ptr::null_mut(),
        )
    };
    if ok != 0 && bytes >= 8 && id[1] != u32::MAX {
        if let Ok(physical) = OpenOptions::new()
            .access_mode(0)
            .share_mode(7)
            .open(format!(r"\\.\PhysicalDrive{}", id[1]))
        {
            return probe(&physical);
        }
    }
    Disk::Unknown
}
fn probe(f: &std::fs::File) -> Disk {
    let query = |key: u32| -> Option<[u8; 1024]> {
        let req = [key, 0, 0];
        let mut buf = [0u8; 1024];
        let mut n = 0;
        let ok = unsafe {
            DeviceIoControl(
                f.as_raw_handle(),
                IOCTL_STORAGE_QUERY_PROPERTY,
                req.as_ptr().cast(),
                12,
                buf.as_mut_ptr().cast(),
                1024,
                &mut n,
                ptr::null_mut(),
            )
        };
        (ok != 0 && n >= 9).then_some(buf)
    };
    if query(0).is_some_and(|v| v[28] == 17) {
        return Disk::Nvme;
    }
    match query(7) {
        Some(v) if v[8] != 0 => Disk::Hdd,
        Some(_) => Disk::Ssd,
        None if query(8).is_some_and(|v| v[8] == 1) => Disk::Ssd,
        _ => Disk::Unknown,
    }
}
pub fn check_path(p: &Path) -> Result<()> {
    use std::os::windows::fs::MetadataExt;
    for parent in p.ancestors() {
        match fs::symlink_metadata(parent) {
            Ok(m) => ensure!(
                m.file_attributes() & 0x400 == 0,
                "Links or junctions are not permitted: {}",
                parent.display()
            ),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e).context(format!("Checking {}", parent.display())),
        }
    }
    Ok(())
}

pub fn dos_timestamp(date: u16, time: u16) -> Option<u64> {
    use windows_sys::Win32::Foundation::FILETIME;
    #[link(name = "kernel32")]
    extern "system" {
        fn DosDateTimeToFileTime(date: u16, time: u16, value: *mut FILETIME) -> i32;
    }
    unsafe {
        let mut local: FILETIME = mem::zeroed();
        let mut utc: FILETIME = mem::zeroed();
        if DosDateTimeToFileTime(date, time, &mut local) == 0
            || LocalFileTimeToFileTime(&local, &mut utc) == 0
        {
            return None;
        }
        let ticks = ((utc.dwHighDateTime as u64) << 32) | utc.dwLowDateTime as u64;
        (ticks / 10_000_000).checked_sub(11_644_473_600)
    }
}

pub fn distinct(a: &Path, b: &Path) -> bool {
    fn number(p: &Path) -> Option<u32> {
        use windows_sys::Win32::System::Ioctl::VOLUME_DISK_EXTENTS;
        const IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS: u32 = 0x00560000;
        let volume = format!(r"\\.\{}", drive(p).trim_end_matches('\\'));
        let f = OpenOptions::new()
            .access_mode(0)
            .share_mode(7)
            .open(volume)
            .ok()?;
        let mut id: VOLUME_DISK_EXTENTS = unsafe { mem::zeroed() };
        let mut bytes = 0;
        let ok = unsafe {
            DeviceIoControl(
                f.as_raw_handle(),
                IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS,
                ptr::null(),
                0,
                (&mut id as *mut VOLUME_DISK_EXTENTS).cast(),
                mem::size_of_val(&id) as u32,
                &mut bytes,
                ptr::null_mut(),
            )
        };
        (ok != 0
            && bytes as usize >= mem::size_of_val(&id)
            && id.NumberOfDiskExtents == 1
            && id.Extents[0].DiskNumber != u32::MAX)
            .then_some(id.Extents[0].DiskNumber)
    }
    drive(a) != drive(b) && matches!((number(a),number(b)),(Some(x),Some(y)) if x!=y)
}
