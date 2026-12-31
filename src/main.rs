#![windows_subsystem = "windows"]
mod catalog;
mod engine;
mod indexed;
mod maintenance;
mod pixels;
mod stats;
mod variant;
mod update_paths;
#[cfg(test)]
mod refresh_tests;

mod perf;
mod pipeline;
mod service;
mod solid;
mod system;
use perf::Mode;
mod ui;
mod win;
use anyhow::{bail, ensure, Context, Result};
use rayon::prelude::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{self, BufReader, Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    thread,
    time::{Duration, Instant},
};
const DATA: &str = include_str!("../assets/data.txt");
const ROOT: &str = include_str!("../assets/root.txt");
const TTW: &str = "TTW.wsg";
const PROFILE: &str = r"profiles\WSG Extras";
type Table = BTreeMap<String, String>;
static STOP: AtomicBool = AtomicBool::new(false);
static DONE: AtomicU64 = AtomicU64::new(0);
static TOTAL: AtomicU64 = AtomicU64::new(1);
struct Meter<R>(R, Sha256);
impl<R: Read> Read for Meter<R> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        if STOP.load(Relaxed) {
            return Err(io::Error::other(
                "Paused. Run again with the same paths to resume.",
            ));
        }
        let n = self.0.read(b)?;
        self.1.update(&b[..n]);
        DONE.fetch_add(n as u64, Relaxed);
        Ok(n)
    }
}
fn digest(p: &Path) -> Result<String> {
    Ok(digest_len(p)?.0)
}
fn retry_io<T>(mut op: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    for delay in [50, 100, 200, 400, 800] {
        match op() {
            Err(e) if matches!(e.raw_os_error(), Some(32 | 33)) && !STOP.load(Relaxed) => {
                thread::sleep(Duration::from_millis(delay))
            }
            other => return other,
        }
    }
    op()
}
#[test]
fn retries_locks_only() {
    let mut n = 0;
    let value = retry_io(|| {
        n += 1;
        if n == 1 {
            Err(io::Error::from_raw_os_error(32))
        } else {
            Ok(7)
        }
    })
    .unwrap();
    assert_eq!((n, value), (2, 7));
    let _ = retry_io::<()>(|| {
        n += 1;
        Err(io::Error::from_raw_os_error(5))
    });
    assert_eq!(n, 3);
}
fn digest_len(p: &Path) -> Result<(String, u64)> {
    let mut size = 0;
    let mut h = Sha256::new();
    let mut f = retry_io(|| File::open(p))?;
    thread_local! {static BUF:std::cell::RefCell<Vec<u8>>=std::cell::RefCell::new(vec![0;262144]);}
    BUF.with_borrow_mut(|b| {
        loop {
            if STOP.load(Relaxed) {
                bail!("Paused")
            }
            let n = f.read(b)?;
            if n == 0 {
                break;
            }
            size += n as u64;
            h.update(&b[..n]);
        }
        Ok((format!("{:X}", h.finalize()), size))
    })
}
fn packages() -> Vec<(String, String)> {
    let mut v: Vec<_> = include_str!("../assets/hash.txt")
        .lines()
        .enumerate()
        .map(|(i, s)| (format!("part{i:02}.wsg"), s.trim().to_owned()))
        .collect();
    v.push((variant::WSG_UPDATE.into(), variant::update_id(false).into()));
    if variant::enabled() {
        v.push((variant::PACK.into(), variant::id().into()));
        v.push((variant::SALVO_UPDATE.into(), variant::update_id(true).into()));
    }
    v.push((TTW.into(), include_str!("../assets/ttw.sha").trim().into()));
    v
}
fn clean(p: &Path) -> Result<String> {
    let s = p.to_str().context("Invalid filename")?.replace('/', r"\");
    let s = s.trim_start_matches(r".\").trim_end_matches('\\');
    ensure!(
        !s.contains(':')
            && s.split('\\')
                .all(|x| !x.is_empty() && !x.ends_with(['.', ' '])),
        "Unsafe entry {s}"
    );
    Ok(s.into())
}
#[cfg(test)]
fn extract(src: &Path, dest: &Path, expected: &str, filter: Option<&Table>) -> Result<Table> {
    extract_mode(src, dest, expected, filter, Mode::Auto)
}
fn extract_mode(
    src: &Path,
    dest: &Path,
    expected: &str,
    filter: Option<&Table>,
    mode: Mode,
) -> Result<Table> {
    if packages()
        .iter()
        .any(|(n, h)| src.file_name().is_some_and(|k| k == n.as_str()) && h == expected)
    {
        return indexed::restore(src, dest, expected, filter, mode)
            .with_context(|| src.display().to_string());
    }
    pipeline::buffered(mode, |writer| {
        perf::stream(src, expected, mode, |input| {
            solid::decode(input, dest, src.file_name().unwrap() == TTW, filter, writer)
        })
    })
}
fn rename(a: &Path, b: &Path) -> Result<()> {
    for i in 0..=12 {
        match fs::rename(a, b) {
            Ok(()) => return Ok(()),
            Err(e) if i < 12 && matches!(e.raw_os_error(), Some(5 | 32 | 33)) => {
                thread::sleep(Duration::from_millis(250 * (i + 1)))
            }
            Err(e) => {
                return Err(e).with_context(|| {
                    format!("Close programs using {} or {}", a.display(), b.display())
                })
            }
        }
    }
    unreachable!()
}
fn configure(stage: &Path, mo: &Path, game: &Path, mode: &str, window: bool) -> Result<()> {
    let m = mo.to_str().unwrap();
    let g = game.to_str().unwrap();
    for d in [
        "downloads",
        "logs",
        "webcache",
        "crashDumps",
        r"overwrite\NVSE",
    ] {
        fs::create_dir_all(stage.join(d))?
    }
    let saves = stage.join(PROFILE).join("saves");
    win::check_path(&saves)?;
    fs::create_dir_all(saves)?;
    fs::write(stage.join("portable.txt"), "")?;
    let nv = stage.join(r"overwrite\NVSE\nvse_config.ini");
    if !nv.exists() {
        fs::write(nv, include_bytes!("../assets/nvse_config.ini"))?
    }
    let ini = include_str!("../assets/config.ini")
        .replace(
            r"Q:\\SteamLibrary\\steamapps\\common\\Fallout New Vegas",
            &g.replace('\\', r"\\"),
        )
        .replace(
            "Q:/SteamLibrary/steamapps/common/Fallout New Vegas",
            &g.replace('\\', "/"),
        )
        .replace("Q:/Modding/MO2", &m.replace('\\', "/"));
    fs::write(stage.join("ModOrganizer.ini"), ini)?;
    let patch = |v: &mut Value| {
        v["mo2Path"] = json!(mo);
        v["gamePath"] = json!(game);
        for (key, d) in [
            ("modsPath", "mods"),
            ("downloadsPath", "downloads"),
            ("profilePath", "profiles"),
        ] {
            v[key] = json!(mo.join(d))
        }
    };
    for (i, name) in [
        "config.json",
        r"profiles\MO2__Default\mods.json",
        "mo2_improved_fomod.json",
    ]
    .iter()
    .enumerate()
    {
        let p = stage.join(r"plugins\data").join(name);
        let raw = fs::read_to_string(&p).with_context(|| p.display().to_string())?;
        let mut v: Value = serde_json::from_str(raw.trim_start_matches('\u{feff}'))?;
        match i {
            0 => {
                patch(&mut v);
                for x in v["savedModlists"].as_array_mut().context("savedModlists")? {
                    patch(x)
                }
            }
            1 => {
                for x in v.as_array_mut().context("mods")? {
                    for k in ["modPath", "metaPath"] {
                        let s = x[k]
                            .as_str()
                            .context("missing plugin path")?
                            .replace('/', r"\");
                        let prefix = r"Q:\Modding\MO2\mods\";
                        ensure!(
                            s.to_lowercase().starts_with(&prefix.to_lowercase()),
                            "Unexpected path {s}"
                        );
                        x[k] = json!(mo.join("mods").join(&s[prefix.len()..]));
                    }
                }
            }
            _ => {
                let mut map = json!({});
                for (k, value) in v.as_object().context("FOMOD")? {
                    let key = mo
                        .join("downloads")
                        .join(Path::new(k).file_name().context("download")?)
                        .display()
                        .to_string()
                        .to_lowercase();
                    if map.get(&key).is_none() || k.to_lowercase().starts_with("q:") {
                        map[key] = value.clone()
                    }
                }
                v = map
            }
        }
        fs::write(p, serde_json::to_vec(&v)?)?;
    }
    if variant::enabled() {
        fs::create_dir_all(stage.join(variant::ALT).join("saves"))?;
        let ini = fs::read_to_string(stage.join("ModOrganizer.ini"))?;
        let selector = |alt| format!("selected_profile=@ByteArray({})", variant::name(alt));
        ensure!(
            ini.contains(&selector(false)),
            "Missing original profile selection"
        );
        fs::write(
            stage.join("ModOrganizer.ini"),
            ini.replace(&selector(false), &selector(true)),
        )?;
        display_settings(stage, variant::ALT, mode, window)?;
    }
    display_settings(stage, PROFILE, mode, window)
}
fn display_settings(stage: &Path, profile: &str, mode: &str, window: bool) -> Result<()> {
    let (w, h) = mode.split_once('x').context("Resolution")?;
    let read =
        |p: PathBuf| -> Result<String> { Ok(fs::read(p)?.into_iter().map(char::from).collect()) };
    let prefs = read(win::preferences()?.join("FalloutPrefs.ini"))?;
    let card = prefs.lines().find_map(|s| {
        s.split_once('=')
            .filter(|(k, _)| k.trim().eq_ignore_ascii_case("sD3DDevice"))
            .map(|(_, v)| v)
    });
    for file in ["fallout.ini", "falloutprefs.ini", "falloutcustom.ini"] {
        let p = stage.join(profile).join(file);
        let raw = read(p.clone())?;
        let mut out = String::new();
        let mut skip = false;
        let mut found = false;
        for l in raw.lines() {
            if l.starts_with('[') {
                skip = l.eq_ignore_ascii_case("[Display]")
            }
            if skip
                && l.split_once('=').is_some_and(|(k, _)| {
                    matches!(
                        k.trim().to_lowercase().as_str(),
                        "isize w" | "isize h" | "badapter" | "iadapter" | "bfull screen"
                    ) || (card.is_some() && k.eq_ignore_ascii_case("sD3DDevice"))
                })
            {
                continue;
            }
            out.push_str(l);
            out.push_str("\r\n");
            if l.eq_ignore_ascii_case("[Display]") {
                found = true;
                out.push_str(&format!(
                    "iSize W={w}\r\niSize H={h}\r\nbFull Screen={}\r\niAdapter=0\r\n",
                    (!window) as u8
                ));
                if let Some(c) = card {
                    out.push_str(&format!("sD3DDevice={c}\r\n"))
                }
            }
        }
        ensure!(found, "Missing Display in {file}");
        fs::write(p, out.chars().map(|c| c as u8).collect::<Vec<_>>())?
    }
    Ok(())
}

fn extra(p: &Path, s: &str) -> PathBuf {
    PathBuf::from(format!("{}.{s}", p.display()))
}
fn safe_tree(p: &Path) -> Result<()> {
    use std::os::windows::fs::MetadataExt;
    for e in fs::read_dir(p)? {
        let e = e?;
        ensure!(
            e.metadata()?.file_attributes() & 1024 == 0,
            "Linked staging entry"
        );
        if e.file_type()?.is_dir() {
            safe_tree(&e.path())?
        }
    }
    Ok(())
}
fn lock(p: &Path) -> Result<File> {
    fs::create_dir_all(p.parent().unwrap())?;
    let l = extra(p, "wsg-lock");
    win::check_path(&l)?;
    Ok(OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(l)
        .context("Another installation may be running")?)
}
fn expected() -> Table {
    DATA.lines()
        .map(|l| {
            let (n, k) = l.split_once('|').unwrap();
            (k.into(), n.into())
        })
        .collect()
}
// The cache never supplies expected hashes. Changed metadata always triggers SHA-256.
fn fingerprint(p: &Path, expected: &str) -> Result<String> {
    use std::os::windows::fs::MetadataExt;
    let m = fs::metadata(p)?;
    ensure!(m.is_file(), "Expected file {}", p.display());
    Ok(format!(
        "{}:{}:{}:{expected}",
        m.file_size(),
        m.creation_time(),
        m.last_write_time()
    ))
}
fn save_index(game: &Path, hashes: &Table) -> Result<()> {
    let mut entries = Table::new();
    for (k, h) in hashes {
        entries.insert(k.clone(), fingerprint(&game.join(k), h)?);
    }
    let index = game.join("WSG-quick.json");
    win::check_path(&index)?;
    let tmp = game.join(format!(".wsg-index-{}.tmp", std::process::id()));
    let mut f = File::create_new(&tmp)?;
    f.write_all(&serde_json::to_vec(&entries)?)?;
    drop(f);
    if let Err(e) = rename(&tmp, &index) {
        let _ = fs::remove_file(tmp);
        return Err(e);
    }
    Ok(())
}
fn repair(
    source: &Path,
    mo: &Path,
    game: &Path,
    bundle: &Path,
    quick: bool,
    policy: Mode,
    report: &(impl Fn(String) + Sync),
) -> Result<String> {
    ensure!(
        fs::read_to_string(mo.join("WSG-deployment.txt"))? == game.to_str().unwrap()
            && fs::read_to_string(game.join("WSG-owner.txt"))? == mo.to_str().unwrap(),
        "Select the matching v2 folders"
    );
    let hashes: Table = serde_json::from_slice(&fs::read(game.join("WSG-files.json"))?)?;
    let mut want = expected();
    for k in ROOT.lines() {
        want.insert(k.into(), String::new());
    }
    ensure!(
        hashes.len() == want.len() && want.keys().all(|k| hashes.contains_key(k)),
        "Manifest mismatch"
    );
    let index = game.join("WSG-quick.json");
    win::check_path(&index)?;
    let known: Table = if quick {
        fs::read(&index)
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default()
    } else {
        Table::new()
    };
    let disk = system::disk(game);
    let n = policy.limit(perf::solid(disk));
    let checked = AtomicU64::new(0);
    let label = if quick {
        "Quick • checking file metadata"
    } else {
        "Full • SHA-256"
    };
    report(format!("{label} • {disk:?} • {n} threads"));
    TOTAL.store(if quick { 590 } else { 23480362819 + 15 }, Relaxed);
    let scan = |k: &&String| -> Result<Option<(String, String)>> {
        if STOP.load(Relaxed) {
            bail!("Paused")
        }
        let p = game.join(k);
        win::check_path(&p)?;
        let good = &hashes[*k];
        let broken = if !p.try_exists()? {
            true
        } else if quick && known.get(*k) == Some(&fingerprint(&p, good)?) {
            false
        } else {
            checked.fetch_add(1, Relaxed);
            digest(&p)? != *good
        };
        DONE.fetch_add(
            if quick {
                1
            } else {
                want[*k].parse().unwrap_or(1)
            },
            Relaxed,
        );
        Ok(broken.then(|| ((*k).clone(), good.clone())))
    };
    let keys: Vec<_> = want.keys().collect();
    let results: Vec<_> = rayon::ThreadPoolBuilder::new()
        .num_threads(n)
        .build()?
        .install(|| keys.par_iter().map(scan).collect::<Result<Vec<_>>>())?;
    let bad: Table = results.into_iter().flatten().collect();
    let count = checked.load(Relaxed);
    if bad.is_empty() {
        if !quick || count > 0 {
            save_index(game, &hashes)?;
        }
        return Ok(if quick {
            format!("Quick check passed • 590 files • {count} hashed")
        } else {
            "All 590 deployed files verified. No changes needed.".into()
        });
    }
    report(format!("Restoring {} files • {count} hashed", bad.len()));
    DONE.store(0, Relaxed);
    TOTAL.store(
        bundle.join(TTW).metadata().map(|m| m.len()).unwrap_or(1),
        Relaxed,
    );
    let stage = extra(
        game,
        &format!(
            "repair-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_millis()
        ),
    );
    fs::create_dir(&stage)?;
    let prepare = (|| -> Result<()> {
        if bad.keys().any(|k| k.starts_with("Data\\")) {
            let src = bundle.join(TTW);
            extract_mode(
                &src,
                &stage,
                &packages().last().unwrap().1,
                Some(&bad),
                policy,
            )?;
        }
        for (k, h) in &bad {
            let p = stage.join(k);
            if !k.contains('\\') {
                fs::copy(source.join(k), &p)?;
            }
            ensure!(digest(&p)? == *h, "Repair source differs for {k}");
        }
        Ok(())
    })();
    if let Err(error) = prepare {
        // Only remove the known entries we created before any live file was moved.
        for k in bad.keys() {
            let p = stage.join(k);
            if win::check_path(&p).is_ok() {
                let _ = fs::remove_file(&p);
                for parent in p.ancestors().skip(1).take_while(|a| *a != stage) {
                    let _ = fs::remove_dir(parent);
                }
            }
        }
        let _ = fs::remove_dir(&stage);
        return Err(error);
    }
    let backup = stage.join("originals");
    fs::create_dir(&backup)?;
    let mut journal = Vec::<(PathBuf, PathBuf, PathBuf)>::new();
    let result = (|| -> Result<()> {
        for k in bad.keys() {
            let p = game.join(k);
            let old = backup.join(k);
            let new = stage.join(k);
            fs::create_dir_all(p.parent().unwrap())?;
            if p.try_exists()? {
                fs::create_dir_all(old.parent().unwrap())?;
                ensure!(p.is_file(), "Expected file {k}");
                rename(&p, &old)?
            }
            journal.push((p.clone(), old, new.clone()));
            rename(&new, &p)?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        for (p, old, new) in journal.iter().rev() {
            if p.exists() {
                rename(p, new)?
            }
            if old.exists() {
                rename(old, p)?
            }
        }
        return Err(e);
    }
    save_index(game, &hashes)?;
    for k in bad.keys() {
        let p = stage.join(k);
        for parent in p.ancestors().skip(1).take_while(|a| *a != stage) {
            let _ = fs::remove_dir(parent);
        }
    }
    if fs::remove_dir(&backup).is_ok() {
        let _ = fs::remove_dir(stage.join("Data"));
        let _ = fs::remove_dir(&stage);
        return Ok(format!("Restored {} missing files", bad.len()));
    }
    let _ = fs::remove_dir(stage.join("Data"));
    Ok(format!(
        "Restored {} files. Backup in {}",
        bad.len(),
        backup.display()
    ))
}
fn execute(
    paths: [String; 4],
    ssd: bool,
    action: i32,
    mode: String,
    window: bool,
    policy: Mode,
    report: impl Fn(String) + Sync,
) -> Result<String> {
    DONE.store(0, Relaxed);
    TOTAL.store(1, Relaxed);
    let [source, mo, game, bundle] =
        paths.map(|p| PathBuf::from(p.trim().replace('/', r"\").trim_end_matches('\\')));
    let ms = extra(&mo, "wsg-stage");
    let gs = extra(&game, "wsg-stage");
    let all = [&source, &bundle, &mo, &game, &ms, &gs];
    for (i, p) in all.iter().enumerate() {
        let s = p.to_str().unwrap();
        ensure!(
            s.len() > 3
                && s.as_bytes()[0].is_ascii_alphabetic()
                && s[1..].starts_with(":\\")
                && !s[2..].contains([':', '"', '*', '?', '|', '<', '>'])
                && s[3..]
                    .split('\\')
                    .all(|x| !x.ends_with(['.', ' ']) && !x.is_empty()),
            "Choose full local paths below drive roots"
        );
        win::check_path(p)?;
        if i >= 2 {
            ensure!(
                s.is_ascii() && !s.contains([';', ',', '#', '%']),
                "Choose simple ASCII paths"
            );
            let a = format!("{}\\", s.to_lowercase());
            for other in &all[..i] {
                let b = format!("{}\\", other.display().to_string().to_lowercase());
                ensure!(
                    !a.starts_with(&b) && !b.starts_with(&a),
                    "Folders must be separate"
                )
            }
        }
    }
    ensure!(
        mo.as_os_str().len() <= 60 && game.as_os_str().len() <= 90,
        "Use shorter destinations (MO2 60 characters, game 90)"
    );
    win::version(&source.join("FalloutNV.exe"))?;
    for k in ROOT.lines() {
        ensure!(
            source
                .join(k)
                .metadata()
                .is_ok_and(|m| m.is_file() && m.len() > 0),
            "Missing {k}"
        )
    }
    for k in include_str!("../assets/vanilla.txt").lines() {
        ensure!(
            source
                .join("Data")
                .join(k)
                .metadata()
                .is_ok_and(|m| m.is_file() && m.len() > 0),
            "Missing {k}"
        )
    }
    for k in [
        r"Data\Fallout3.esm",
        r"Data\TaleOfTwoWastelands.esm",
        "nvse_loader.exe",
    ] {
        ensure!(
            !source.join(k).try_exists()?,
            "Choose clean Steam New Vegas"
        )
    }
    variant::detect(&mo, action)?;
    report(format!(
        "Profile set: {}",
        if variant::enabled() {
            "WSG + SALVO 2"
        } else {
            "WSG"
        }
    ));
    if action == 5 {
        return service::health(&mo, &game, &bundle);
    }
    if action == 0 {
        for p in [&mo, &game] {
            for ancestor in p.ancestors().skip(1) {
                ensure!(
                    !ancestor.join("ModOrganizer.exe").try_exists()?
                        && !ancestor.join("FalloutNV.exe").try_exists()?,
                    "Do not install inside an existing game or MO2 folder"
                );
            }
        }
    }
    let _locks = [lock(&mo)?, lock(&game)?];
    if action != 0 {
        service::pair(&mo, &game)?;
        if action == 7 {
            return maintenance::audit(&mo, &game, &bundle, &report);
        }
        let backup = service::backup(&mo)?;
        if action == 6 {
            return maintenance::update(&mo, &bundle, &backup, policy, &report);
        }

        if let Err(e) = maintenance::retain(&mo, &backup) {
            report(format!("Backup rotation skipped: {e}"))
        }
        report(format!("Save backup checked • {}", backup.display()));
        if action == 3 || action == 4 {
            return service::restore(&mo, &bundle, &backup, action == 4, policy, &report);
        }
        return repair(&source, &mo, &game, &bundle, action == 2, policy, &report);
    }
    let prefs = fs::read(win::preferences()?.join("FalloutPrefs.ini"))?;
    let raw = String::from_utf8_lossy(&prefs);
    for key in ["sD3DDevice", "iSize W", "iSize H"] {
        ensure!(
            raw.lines().any(|l| l.split_once('=').is_some_and(|(k, v)| k
                .trim()
                .eq_ignore_ascii_case(key)
                && if key == "sD3DDevice" {
                    !v.trim().trim_matches('"').is_empty()
                } else {
                    v.trim().parse::<u32>().unwrap_or(0) > 0
                })),
            "Save display settings in the vanilla launcher first"
        )
    }
    ensure!(
        win::modes(window).contains(&mode),
        "Select a supported resolution"
    );
    ensure!(!mo.try_exists()?, "Choose a new MO2 destination");
    let stamp = json!([
        env!("CARGO_PKG_VERSION"),
        source,
        mo,
        game,
        variant::enabled()
    ])
    .to_string();
    indexed::RECOVER.store(ms.exists() || gs.exists(), Relaxed);
    if indexed::RECOVER.load(Relaxed) {
        report("Recovering interrupted installation • validating existing files".into());
    }
    let ready = game.try_exists()?;
    if ready {
        ensure!(
            ms.exists() && !gs.exists() && fs::read_to_string(game.join(".wsg-id"))? == stamp,
            "Choose a new game destination"
        )
    }
    let gd = if ready { &game } else { &gs };
    let mut jobs = packages();
    jobs.rotate_right(1);
    let disks = [
        system::disk(&bundle),
        system::disk(&mo),
        system::disk(&game),
    ];
    let extra_space = if variant::enabled() { 51 } else { 0 };
    let required = extra_space
        + if win::drive(&mo) == win::drive(&game) {
            120
        } else {
            95
        };
    let requested = ssd;
    let eligible = engine::cache(
        requested,
        requested && win::distinct(&bundle, &mo),
        disks,
        win::free(&mo)? >> 30,
        required,
    );
    let eligible = eligible
        && !(policy == Mode::Auto
            && disks[0] == win::Disk::Hdd
            && disks[2] == win::Disk::Hdd
            && !win::distinct(&bundle, &game)
            && !ms.join(".wsg-verified").join(TTW).is_file());
    let ssd = if eligible && !ms.join(".wsg-verified").join(TTW).is_file() {
        let start = Instant::now();
        let n = io::copy(
            &mut File::open(bundle.join(TTW))?.take(32 << 20),
            &mut io::sink(),
        )?;
        let speed = n as f64 / 1048576. / start.elapsed().as_secs_f64().max(0.001);
        report(format!("Archive sample {speed:.1} MiB/s"));
        speed
            < if disks[1] == win::Disk::Nvme {
                800.
            } else {
                350.
            }
    } else {
        eligible
    };
    report(format!(
        "Smart cache requested={requested} enabled={ssd} • {disks:?}"
    ));
    let mut total = 0;
    for (k, _) in &jobs {
        total += variant::archive(&bundle, k)
            .metadata()
            .with_context(|| format!("Missing {k}"))?
            .len()
    }
    if ssd {
        total += bundle.join(TTW).metadata()?.len();
    }
    TOTAL.store(total, Relaxed);
    if !ms.exists() && !gd.exists() {
        let same = win::drive(&mo) == win::drive(&game);
        ensure!(
            win::free(&mo)? >> 30
                >= extra_space + (if same { 120 } else { 95 }) + if ssd { 16 } else { 0 }
                && win::free(&game)? >> 30 >= 25,
            "Allow {} GiB for MO2, 25 GiB for the game, plus 16 GiB with caching",
            95 + extra_space
        );
    }
    for p in [&ms, gd] {
        let marker = p.join(".wsg-id");
        if p.try_exists()? {
            ensure!(
                fs::read_to_string(marker)? == stamp,
                "Unrecognized staging directory"
            );
            safe_tree(p)?
        } else {
            fs::create_dir(p)?;
            fs::write(marker, &stamp)?
        }
    }
    let cache = ms.join(".wsg-verified");
    // Only discard the known incomplete cache in the locked, marker-validated staging tree.
    let partial = cache.join("TTW.partial");
    if partial.is_file() {
        retry_io(|| fs::remove_file(&partial))?;
        report("Removed interrupted TTW cache copy".into());
    }
    fs::create_dir_all(&cache)?;
    let mut schedule = perf::Scheduler::new(policy, disks);
    let mut seen = std::collections::HashSet::new();
    let mut plans = Vec::with_capacity(jobs.len());
    let deep = indexed::DEEP.load(Relaxed);
    let mut budget = 0;
    for (name, id) in &jobs {
        ensure!(!STOP.load(Relaxed), "Paused");
        if name == TTW {
            seen.clear()
        }
        let path = if ssd && name == TTW {
            cache.join(name)
        } else {
            variant::archive(&bundle, name)
        };
        let mut plan = engine::Plan::read(variant::archive(&bundle, name), id, &mut seen)?;
        plan.file = path;
        if name == TTW {
            seen.clear()
        }
        budget += plan.bytes / 4;
        plans.push(plan);
    }
    drop(seen);
    engine::FILES.store(plans.iter().map(|p| p.files.len() as u64).sum(), Relaxed);
    if deep {
        TOTAL.fetch_add(budget, Relaxed);
    }
    // Recalculate remaining space even when restarting with a partially populated stage.
    let needed = |group: &[engine::Plan], base: &Path| -> u64 {
        group
            .iter()
            .map(|p| {
                if indexed::RECOVER.load(Relaxed) && cache.join(&p.id).is_file() {
                    p.files.keys().fold(p.bytes, |n, k| {
                        n.saturating_sub(base.join(k).metadata().map_or(0, |m| m.len()))
                    })
                } else {
                    p.bytes
                }
            })
            .sum()
    };
    let mod_bytes = needed(&plans[1..], &ms)
        + if ssd && !cache.join(TTW).is_file() {
            bundle.join(TTW).metadata()?.len()
        } else {
            0
        };
    let game_bytes = if ready {
        0
    } else {
        needed(&plans[..1], gd)
            + ROOT
                .lines()
                .map(|k| source.join(k).metadata().map_or(0, |m| m.len()))
                .sum::<u64>()
    };
    let shared = win::drive(&mo) == win::drive(&game);
    ensure!(
        win::free(&mo)? >= mod_bytes + if shared { game_bytes } else { 0 }
            && win::free(&game)? >= game_bytes,
        "Insufficient space for remaining installation data"
    );
    if ssd {
        let tt = cache.join(TTW);
        let src = bundle.join(TTW);
        if tt.is_file()
            && tt.metadata()?.len() == src.metadata()?.len()
            && Some(digest(&tt)?.as_str()) == indexed::archive_sha(TTW, tt.metadata()?.len())
        {
            DONE.fetch_add(tt.metadata()?.len(), Relaxed);
            report("Reused verified TTW cache".into());
        } else {
            report("Caching TTW on the MO2 drive".into());
            pipeline::stage(&src, &cache)?;
        }
    }
    let mods = engine::pool(disks[1], policy)?;
    let data = engine::pool(disks[2], policy)?;
    let split = policy != Mode::Quiet && win::distinct(&mo, &game);
    let overlap = deep && policy != Mode::Quiet && perf::solid(disks[1]) && pipeline::ram().1 >= 6;
    report(format!("{disks:?} • {policy:?} • split verification={split} • overlap={overlap} • SHA-256 budget={budget}"));
    let _batch = engine::Batch::begin();
    let extract_job = |i: usize| -> Result<()> {
        let (name, id) = &jobs[i];
        let plan = &plans[i];
        let dst = if i == 0 { gd } else { &ms };
        let cp = cache.join(id);
        let started = Instant::now();
        if cp.is_file() || (i == 0 && ready) {
            report(format!("Checking resume files for {name}"));
            let bad = plan.check(dst, if i == 0 { &data } else { &mods }, false)?;
            ensure!(
                !ready || i != 0 || bad.is_empty(),
                "Published game changed during resume"
            );
            plan.recover(dst, &bad, &report)?;
            DONE.fetch_add(plan.file.metadata()?.len(), Relaxed);
            indexed::STEP.fetch_add(plan.entries, Relaxed);
            report(format!("Resumed {name} • {} recovered", bad.len()));
        } else {
            report(format!("Verifying and extracting {name}"));
            let t = extract_mode(&plan.file, dst, id, None, policy)?;
            ensure!(t == plan.files, "Unexpected output for {name}");
        }
        engine::EXTRACTED.fetch_add(plan.files.len() as u64, Relaxed);
        // Resume always checks files against hashes from validated indexes.
        fs::write(cp, id.as_bytes())?;
        report(format!(
            "{name} • {} files • {:.2}s",
            plan.files.len(),
            started.elapsed().as_secs_f64()
        ));
        Ok(())
    };
    let mut pos = 0;
    let mut peak = 1;
    let mut pending = 1;
    let verify_mods = |from: usize, to: usize| -> Result<()> {
        for p in &plans[from..to] {
            p.verify(&ms, &mods, false, &report)?
        }
        Ok(())
    };
    let early = deep
        && split
        && win::distinct(&bundle, &game)
        && pipeline::ram().1 >= 6
        && policy != Mode::Fixed(1);
    thread::scope(|scope| -> Result<()> {
        let mut check = None;
        while pos < jobs.len() {
            let free = pipeline::ram().1;
            let n = if pos == 0 || free < 6 {
                1
            } else {
                schedule
                    .n
                    .min(jobs.len() - pos)
                    .min(if free < 10 { 2 } else { 4 })
            };
            let batch = &plans[pos..pos + n];
            let before = DONE.load(Relaxed);
            let bytes = batch
                .iter()
                .try_fold(0u64, |a, p| p.file.metadata().map(|m| a + m.len()))?;
            indexed::STEPS.store(batch.iter().map(|p| p.entries).sum(), Relaxed);
            indexed::STEP.store(0, Relaxed);
            let started = Instant::now();
            let resumed = batch.iter().any(|p| cache.join(&p.id).exists());
            peak = peak.max(n);
            let run = || -> Result<()> {
                if n == 1 {
                    extract_job(pos)
                } else {
                    rayon::ThreadPoolBuilder::new()
                        .num_threads(n)
                        .build()?
                        .install(|| (pos..pos + n).into_par_iter().try_for_each(&extract_job))
                }
            };
            if overlap && pending < pos {
                thread::scope(|s| -> Result<()> {
                    let worker = s.spawn(|| verify_mods(pending, pos));
                    let result = run();
                    worker
                        .join()
                        .map_err(|_| anyhow::anyhow!("Verification worker stopped"))??;
                    result
                })?;
                pending = pos;
            } else {
                run()?
            }
            DONE.store(before + bytes, Relaxed);
            let speed = bytes as f64 / 1048576. / started.elapsed().as_secs_f64().max(0.01);
            if !resumed && pos != 0 {
                schedule.sample(speed)
            }
            report(format!(
                "{n} active • {speed:.1} MiB/s • next limit {}",
                schedule.n
            ));
            pos += n;
            if early && pos == 1 {
                report("Reading back TTW on independent game drive".into());
                check = Some(scope.spawn(|| plans[0].verify(gd, &data, ready, &report)));
            }
        }
        if let Some(task) = check {
            task.join()
                .map_err(|_| anyhow::anyhow!("TTW verification stopped"))??;
        }
        Ok(())
    })?;
    drop(_batch);
    if deep {
        report("Reading back remaining files • SHA-256".into());
        indexed::STEPS.store(
            (if early { 0 } else { plans[0].files.len() }
                + plans[pending..]
                    .iter()
                    .map(|p| p.files.len())
                    .sum::<usize>()) as u64,
            Relaxed,
        );
        indexed::STEP.store(0, Relaxed);
        let game_check = || plans[0].verify(gd, &data, ready, &report);
        if early {
            verify_mods(pending, plans.len())?;
        } else if split {
            thread::scope(|s| -> Result<()> {
                let worker = s.spawn(game_check);
                let result = verify_mods(pending, plans.len());
                worker
                    .join()
                    .map_err(|_| anyhow::anyhow!("Game verification stopped"))??;
                result
            })?;
        } else {
            game_check()?;
            verify_mods(pending, plans.len())?;
        }
        engine::CREDIT.store(budget, Relaxed);
    }
    report("Checking deployment and configuring MO2".into());
    let mut table = std::mem::take(&mut plans[0].files);
    ensure!(table.len() == 575, "Unexpected Data count {}", table.len());
    for (k, v) in expected() {
        ensure!(
            table.contains_key(&k) && gd.join(&k).metadata()?.len().to_string() == v,
            "Missing or incomplete {k}"
        )
    }
    if !ready {
        for k in ROOT.lines() {
            let p = gd.join(k);
            fs::copy(source.join(k), &p)?;
            table.insert(k.into(), digest(&p)?);
        }
        fs::write(gd.join("WSG-files.json"), serde_json::to_vec(&table)?)?;
        fs::write(gd.join("WSG-owner.txt"), mo.to_str().unwrap())?;
        save_index(gd, &table)?;
    }
    ensure!(
        ms.join("mods")
            .read_dir()?
            .filter(|e| e.as_ref().is_ok_and(|x| x.path().is_dir()))
            .count()
            == 623 + if variant::enabled() { variant::FOLDERS + 2 } else { 0 }
            && ms.join("ModOrganizer.exe").is_file(),
        "Incomplete MO2"
    );
    for f in ["plugins.txt", "loadorder.txt", "modlist.txt"] {
        ensure!(ms.join(PROFILE).join(f).exists(), "Missing {f}")
    }
    for line in fs::read_to_string(ms.join(PROFILE).join("modlist.txt"))?
        .lines()
        .filter(|l| l.starts_with(['+', '-']))
    {
        ensure!(ms.join("mods").join(&line[1..]).is_dir(), "Missing {line}")
    }
    if deep {
        for k in ROOT.lines() {
            ensure!(
                digest(&gd.join(k))? == digest(&source.join(k))?,
                "Game root copy differs: {k}"
            );
        }
    }
    service::index(&ms, plans.into_iter().skip(1))?;
    fs::remove_file(cache.join(&jobs[1].1))?;
    configure(&ms, &mo, &game, &mode, window)?;
    service::validate_paths(&ms, &mo, &game)?;
    if variant::enabled() {
        variant::check(&ms)?;
        fs::write(ms.join(".wsg-maintenance/salvo2"), variant::id())?;
    }
    fs::write(ms.join(".wsg-maintenance/release"), env!("CARGO_PKG_VERSION"))?;
    service::snapshot(&ms)?;
    fs::write(ms.join("WSG-deployment.txt"), game.to_str().unwrap())?;
    if STOP.load(Relaxed) {
        bail!("Paused before publishing")
    }
    report("Publishing folders • retrying temporary locks automatically".into());
    if !ready {
        rename(&gs, &game)?
    }
    if let Err(e) = rename(&ms, &mo) {
        if !ready {
            rename(&game, &gs)?
        }
        return Err(e);
    }
    let published = mo.join(".wsg-verified");
    for (_, hash) in &jobs {
        let _ = fs::remove_file(published.join(hash));
    }
    for name in [TTW, "TTW.partial"] {
        let _ = fs::remove_file(published.join(name));
    }
    let cleanup = if fs::remove_dir(&published).is_ok() {
        ""
    } else {
        " • cache retained"
    };
    for p in [&mo, &game] {
        let _ = fs::remove_file(p.join(".wsg-id"));
    }
    Ok(format!(
        "Installed TTW WSG • {mode} • {policy:?} • peak {peak}{cleanup}"
    ))
}
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.is_empty() {
        ui::show();
        return;
    }
    if args.len() < 5
        || !matches!(
            args[0].as_str(),
            "install" | "repair" | "quick" | "mods" | "config" | "health" | "update" | "verify"
        )
    {
        eprintln!("install|repair|quick|mods|config|health|update|verify SOURCE MO GAME ARCHIVES [WxH|native] [auto|quiet|balanced|maximum] [--salvo] [--verify]");
        std::process::exit(2)
    }
    let start = Instant::now();
    variant::SELECTED.store(args.iter().any(|x| x == "--salvo"), Relaxed);
    indexed::DEEP.store(args.iter().any(|x| x == "--verify"), Relaxed);
    let mode = args
        .get(5)
        .filter(|s| s.as_str() != "native")
        .cloned()
        .unwrap_or_else(|| win::modes(false).first().cloned().unwrap_or_default());
    match system::run(
        args[1..5].to_vec().try_into().unwrap(),
        match args[0].as_str() {
            "update" => 6,
            "verify" => 7,
            "repair" => 1,
            "quick" => 2,
            "mods" => 3,
            "config" => 4,
            "health" => 5,
            _ => 0,
        },
        mode,
        false,
        Mode::parse(args.get(6).map(String::as_str).unwrap_or("auto")).unwrap_or_else(|e| {
            eprintln!("{e}");
            std::process::exit(2)
        }),
        args.iter().any(|s| s == "--cache"),
        |s| println!("{:.2}s {s}", start.elapsed().as_secs_f32()),
    ) {
        Ok(s) => println!("{s}"),
        Err(e) => {
            eprintln!("{e:#}");
            std::process::exit(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn safe_entries() {
        for p in [
            r"..\m",
            r"C:\Windows\test",
            r"\\host\bad",
            "a:stream",
            "/root",
            "a/../b",
            "trailing.",
        ] {
            assert!(clean(Path::new(p)).is_err(), "{p}")
        }
        assert_eq!(
            clean(Path::new("./mods/folder/a.txt")).unwrap(),
            r"mods\folder\a.txt"
        );
    }
    #[test]
    fn manifest() {
        assert_eq!(packages().len(), 19);
        assert_eq!(expected().len(), 575);
        assert_eq!(
            expected()
                .values()
                .map(|x| x.parse::<u64>().unwrap())
                .sum::<u64>(),
            23480362819
        );
        for (_, hash) in packages() {
            assert_eq!(hash.len(), 64)
        }
    }
}
