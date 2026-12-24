use super::*;
use std::{
    os::windows::process::CommandExt,
    process::Command,
    sync::{Mutex, OnceLock},
};
fn ps(script: &str) -> Command {
    let mut c = Command::new(
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default())
            .join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
    );
    c.creation_flags(0x08000000)
        .args(["-NoProfile", "-NonInteractive", "-Command", script]);
    c
}
pub fn disk(p: &Path) -> win::Disk {
    use win::Disk::*;
    let d = win::disk(p);
    if d != Unknown {
        return d;
    }
    static MAP: OnceLock<Mutex<BTreeMap<String, win::Disk>>> = OnceLock::new();
    let drive = win::drive(p);
    let mut map = MAP.get_or_init(Default::default).lock().unwrap();
    *map.entry(drive.clone()).or_insert_with(||{
 let script=r#"$ErrorActionPreference='Stop';$d=Get-Partition -DriveLetter $env:WSG_VOLUME | Get-Disk; if ($d.BusType -eq 'NVMe'){'NVMe'}else{Get-PhysicalDisk | Where-Object {$_.DeviceId -eq $d.Number -and $_.FriendlyName -eq $d.FriendlyName} | Select-Object -ExpandProperty MediaType}"#;
 if let Ok(o)=ps(script).env("WSG_VOLUME",&drive[..1]).output(){match String::from_utf8_lossy(&o.stdout).trim(){"HDD"=>Hdd,"SSD"=>Ssd,"NVMe"=>Nvme,_=>Unknown}}else{Unknown}
 })
}
pub fn steam() -> Option<PathBuf> {
    let mut roots = vec![];
    if let Ok(o)=ps("(Get-ItemProperty -LiteralPath 'HKCU:\\Software\\Valve\\Steam' -ErrorAction SilentlyContinue).SteamPath").output(){
 let s=String::from_utf8_lossy(&o.stdout).trim().to_owned();if !s.is_empty(){roots.push(PathBuf::from(s.replace('/',r"\")))}
 }
    if let Some(p) = std::env::var_os("ProgramFiles(x86)") {
        roots.push(PathBuf::from(p).join("Steam"))
    }
    for dir in roots.clone() {
        if let Ok(s) = fs::read_to_string(dir.join(r"steamapps\libraryfolders.vdf")) {
            for l in s.lines() {
                let mut parts = l.split('"');
                if parts.nth(1) == Some("path") {
                    if let Some(p) = parts.nth(1) {
                        roots.push(PathBuf::from(p.replace(r"\\", r"\")))
                    }
                }
            }
        }
    }
    for c in 'C'..='Z' {
        roots.push(PathBuf::from(format!(r"{c}:\SteamLibrary")))
    }
    roots
        .into_iter()
        .filter(|d| {
            d.to_str()
                .is_some_and(|s| s.as_bytes().get(1) == Some(&b':'))
        })
        .map(|d| d.join(r"steamapps\common\Fallout New Vegas"))
        .find(|p| {
            p.is_absolute()
                && p.join("FalloutNV.exe").is_file()
                && !p.join("nvse_loader.exe").exists()
                && !p.join(r"Data\TaleOfTwoWastelands.esm").exists()
        })
}
pub fn shortcut(mo: &Path) -> Result<()> {
    ensure!(
        mo.is_absolute()
            && mo.join("WSG-deployment.txt").is_file()
            && mo.join("ModOrganizer.exe").is_file(),
        "Choose an installed MO2"
    );
    let script = r#"$ErrorActionPreference='Stop';$path=Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'TTW WSG 2.4.0.lnk';if(Test-Path -LiteralPath $path){throw 'Shortcut already exists'};$s=(New-Object -ComObject WScript.Shell).CreateShortcut($path);$s.TargetPath=Join-Path $env:WSG_FOLDER 'ModOrganizer.exe';$s.WorkingDirectory=$env:WSG_FOLDER;$s.Save()"#;
    let out = ps(script).env("WSG_FOLDER", mo).output()?;
    ensure!(
        out.status.success(),
        "Cannot create desktop shortcut. Check for an existing shortcut."
    );
    Ok(())
}
pub fn space(s: &str) -> String {
    let p = Path::new(s);
    if !p.is_absolute() || s.as_bytes().get(1) != Some(&b':') {
        return String::new();
    }
    win::free(p)
        .map(|b| format!("   •   {} GiB free", b >> 30))
        .unwrap_or_default()
}
pub fn hardware(paths: [String; 3]) -> String {
    let (ram, available) = pipeline::ram();
    let mut info = format!(
        "{} logical CPUs    •    {ram} GiB RAM ({available} GiB free)",
        thread::available_parallelism().map_or(1, usize::from)
    );
    for (label, s) in ["Archives", "MO2", "Game"].iter().zip(paths) {
        let p = Path::new(&s);
        if p.is_absolute() && s.as_bytes().get(1) == Some(&b':') {
            info += &format!(
                "\n{label}   {}   {:?} {}",
                win::drive(p),
                disk(p),
                space(&s)
            );
        }
    }
    info
}
pub fn run(
    paths: [String; 4],
    action: i32,
    mode: String,
    window: bool,
    policy: Mode,
    ssd: bool,
    report: impl Fn(String) + Sync,
) -> Result<String> {
    let start = Instant::now();
    let dir = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(r"TTW WSG\Logs");
    let log = dir.join(format!(
        "{}-{}.log",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_millis(),
        std::process::id()
    ));
    let f = Mutex::new(
        fs::create_dir_all(&dir)
            .and_then(|_| File::create_new(&log))
            .ok(),
    );
    let write = |s: &str| {
        if let Some(file) = f.lock().unwrap().as_mut() {
            let _ = writeln!(file, "{:.2}s {s}", start.elapsed().as_secs_f64());
        }
    };
    let name = [
        "Install",
        "Full Repair",
        "Quick Repair",
        "Repair mods",
        "Reset configuration",
        "Health check",
        "Update mods",
        "Verify files",
    ][action as usize];
    write(&format!(
        "2.4.0 {name} {policy:?} {mode} windowed={window} cache={ssd}\n{paths:?}"
    ));
    indexed::RESTORED.store(0, Relaxed);
    indexed::STEP.store(0, Relaxed);
    indexed::STEPS.store(1, Relaxed);
    let result = execute(paths, ssd, action, mode, window, policy, |s| {
        write(&s);
        report(s)
    });
    match &result {
        Ok(s) => write(&format!(
            "{s} • {} files written • {:.2} s",
            indexed::RESTORED.load(Relaxed),
            start.elapsed().as_secs_f64()
        )),
        Err(e) => write(&format!("ERROR {e:#}")),
    }
    result
}
