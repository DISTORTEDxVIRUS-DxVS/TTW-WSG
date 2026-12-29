include!("salvo_counts.rs");
use super::*;
pub const PACK: &str = "SALVO2.wsg";
pub const WSG_UPDATE: &str = "WSG280.wsg";
pub const SALVO_UPDATE: &str = "SALVO280.wsg";
pub const REFRESH: &str = include_str!("../assets/refresh.txt");
pub fn update_id(salvo: bool) -> &'static str {
    REFRESH
        .lines()
        .nth(salvo as usize)
        .unwrap()
        .split_whitespace()
        .nth(2)
        .unwrap()
}
pub const ALT: &str = r"profiles\WSG Extras (Salvo 2)";
pub const MAP: &str = include_str!("../assets/salvo.txt");
pub static SELECTED: AtomicBool = AtomicBool::new(false);
pub fn enabled() -> bool {
    SELECTED.load(Relaxed)
}
pub fn profile(salvo: bool) -> &'static str {
    if salvo {
        ALT
    } else {
        PROFILE
    }
}
pub fn name(salvo: bool) -> &'static str {
    profile(salvo).strip_prefix("profiles\\").unwrap()
}
pub fn archive(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    if matches!(name, PACK | WSG_UPDATE | SALVO_UPDATE) && !path.is_file() {
        if let Some(parent) = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_owned))
        {
            let local = parent.join(name);
            if name == PACK && !local.is_file() {
                for p in [dir, &parent] {
                    if let Some(root) = p.parent() {
                        let old = root.join("TTW WSG v2.7.0").join(PACK);
                        if old.is_file() {
                            return old;
                        }
                    }
                }
            }
            return local;
        }
    }
    path
}
pub fn detect(mo: &Path, action: i32) -> Result<()> {
    if action != 0 && mo.is_dir() {
        ensure!(fs::read_to_string(mo.join(".wsg-maintenance/release")).as_deref().ok()==Some(env!("CARGO_PKG_VERSION")),
            "Select an installed v2.8.0 copy. Keep earlier installations separate and use fresh folders for v2.8.0.");
        let marker = mo.join(".wsg-maintenance/salvo2");
        let found = marker.try_exists()?;
        if found {
            ensure!(
                fs::read_to_string(marker)? == id(),
                "SALVO package version differs"
            );
        }
        SELECTED.store(found, Relaxed);
    }
    Ok(())
}
pub fn id() -> &'static str {
    MAP.split_whitespace().nth(2).expect("Missing SALVO id")
}
pub fn check(mo: &Path) -> Result<()> {
    let profile = mo.join(ALT);
    let settings = fs::read_to_string(profile.join("settings.ini"))?.to_ascii_lowercase();
    ensure!(
        settings.lines().any(|l| l.trim() == "localsaves=true")
            && settings.lines().any(|l| l.trim() == "localsettings=true"),
        "SALVO requires profile-local saves and settings"
    );
    ensure!(profile.join("saves").is_dir(), "Missing SALVO save folder");
    let mods = fs::read_to_string(profile.join("modlist.txt"))?;
    for name in mods.lines().filter_map(|l| l.strip_prefix('+')) {
        ensure!(
            !name.contains(['/', '\\', ':']) && mo.join("mods").join(name).is_dir(),
            "Missing SALVO mod {name}"
        );
    }
    let plugins = fs::read_to_string(profile.join("plugins.txt"))?;
    for required in [
        "SALVO 2 - CORE.esp",
        "SALVO 2 - PRIME.esp",
        "SALVO 2 - LOD TTW.esp",
        "SALVO 2 WSG Object LOD.esp",
    ] {
        ensure!(
            plugins
                .lines()
                .any(|l| l.trim_start_matches('*') == required),
            "Missing SALVO plugin {required}"
        );
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection() {
        assert_ne!(name(true), name(false));
        assert_eq!(name(true), "WSG Extras (Salvo 2)");
        assert!(!name(true).contains("Build"));
        assert_eq!(id().len(), 64);
    }
}

pub fn mod_count() -> usize {
    202026 + if enabled() { FILES + 171 } else { 0 }
}
