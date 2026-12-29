use super::*;
const STORE: &str = ".wsg-maintenance";
fn configs() -> Vec<String> {
    let mut v = vec![
        "ModOrganizer.ini".to_string(),
        r"plugins\data\config.json".into(),
        r"plugins\data\profiles\MO2__Default\mods.json".into(),
        r"plugins\data\mo2_improved_fomod.json".into(),
    ];
    for k in ["fallout.ini", "falloutprefs.ini", "falloutcustom.ini", "settings.ini"] {
        v.push(format!(r"{PROFILE}\{k}"))
    }
    if variant::enabled() {
        for k in ["fallout.ini", "falloutprefs.ini", "falloutcustom.ini", "settings.ini"] {
            v.push(format!(r"{}\{k}", variant::ALT));
        }
    }
    v
}
pub fn index(mo: &Path, plans: impl Iterator<Item = engine::Plan>) -> Result<()> {
    let root = mo.join(STORE);
    fs::create_dir_all(&root)?;
    let mut count = 0;
    for plan in plans {
        let h = plan.id;
        let mut t = plan.files;
        t.retain(|k, _| k.starts_with("mods\\"));
        count += t.len();
        fs::write(root.join(h), serde_json::to_vec(&t)?)?;
    }
    ensure!(
        count == variant::mod_count(),
        "Unexpected indexed mod file count: {count}"
    );
    Ok(())
}
pub fn snapshot(mo: &Path) -> Result<()> {
    let root = mo.join(STORE);
    let mut hashes = Table::new();
    for k in configs() {
        let p = mo.join(&k);
        let dest = root.join(&k);
        fs::create_dir_all(dest.parent().unwrap())?;
        fs::copy(&p, &dest)?;
        hashes.insert(k, digest(&dest)?);
    }
    fs::write(
        root.join("config-hashes.json"),
        serde_json::to_vec(&hashes)?,
    )?;
    Ok(())
}
pub fn pair(mo: &Path, game: &Path) -> Result<()> {
    ensure!(
        fs::read_to_string(mo.join("WSG-deployment.txt"))? == game.to_str().unwrap()
            && fs::read_to_string(game.join("WSG-owner.txt"))? == mo.to_str().unwrap(),
        "Choose matching WSG folders"
    );
    Ok(())
}
fn save_tree(src: &Path, to: &Path) -> Result<usize> {
    win::check_path(src)?;
    let mut count = 0;
    for e in fs::read_dir(src)? {
        let e = e?;
        let p = e.path();
        win::check_path(&p)?;
        let dst = to.join(e.file_name());
        if p.is_dir() {
            count += save_tree(&p, &dst)?;
        } else {
            fs::create_dir_all(to)?;
            fs::copy(&p, &dst)?;
            ensure!(
                digest(&p)? == digest(&dst)?,
                "Save backup verification failed"
            );
            count += 1;
        }
    }
    Ok(count)
}
pub fn backup(mo: &Path) -> Result<PathBuf> {
    let root = extra(
        mo,
        &format!(
            "backup-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_millis()
        ),
    );
    fs::create_dir(&root)?;
    let profiles = mo.join("profiles");
    win::check_path(&profiles)?;
    let mut count = 0;
    for e in fs::read_dir(&profiles)? {
        let e = e?;
        let saves = e.path().join("saves");
        if saves.try_exists()? {
            count += save_tree(
                &saves,
                &root.join("profiles").join(e.file_name()).join("saves"),
            )?
        }
    }
    fs::write(
        root.join("backup.txt"),
        format!("Verified {count} local save files for {}", mo.display()),
    )?;
    Ok(root)
}
pub fn commit(mo: &Path, backup: &Path, stage: &Path, files: &Table) -> Result<()> {
    for (k, h) in files {
        let p = stage.join(k);
        win::check_path(&p)?;
        ensure!(digest(&p)? == *h, "Restore content mismatch {k}");
        let live = mo.join(k);
        win::check_path(&live)?;
        ensure!(
            !live.try_exists()? || live.is_file(),
            "Unexpected directory {k}"
        );
    }
    let mut journal = vec![];
    let res = (|| -> Result<()> {
        for k in files.keys() {
            if STOP.load(Relaxed) {
                bail!("Repair stopped")
            }
            let live = mo.join(k);
            let src = stage.join(k);
            let old = backup.join("originals").join(k);
            fs::create_dir_all(live.parent().unwrap())?;
            if live.try_exists()? {
                fs::create_dir_all(old.parent().unwrap())?;
                rename(&live, &old)?
            }
            journal.push((live.clone(), old, src.clone()));
            rename(&src, &live)?;
        }
        Ok(())
    })();
    if let Err(e) = res {
        for (live, old, src) in journal.iter().rev() {
            if live.exists() {
                rename(live, src)?
            }
            if old.exists() {
                rename(old, live)?
            }
        }
        return Err(e);
    }
    for k in files.keys() {
        let p = stage.join(k);
        for d in p.ancestors().skip(1).take_while(|a| *a != stage) {
            let _ = fs::remove_dir(d);
        }
    }
    let _ = fs::remove_dir(stage);
    Ok(())
}
fn different(p: &Path, h: &str) -> Result<bool> {
    win::check_path(p)?;
    Ok(!p.try_exists()? || digest(p)? != h)
}
pub fn restore(
    mo: &Path,
    bundle: &Path,
    backup: &Path,
    config: bool,
    policy: Mode,
    report: &(impl Fn(String) + Sync),
) -> Result<String> {
    let root = mo.join(STORE);
    win::check_path(&root)?;
    ensure!(
        root.is_dir(),
        "Requires an installation with WSG maintenance records"
    );
    let stage = backup.join("staging");
    fs::create_dir(&stage)?;
    let mut bad = Table::new();
    if config {
        let hashes: Table = serde_json::from_slice(&fs::read(root.join("config-hashes.json"))?)?;
        TOTAL.store(configs().len() as u64, Relaxed);
        for k in configs() {
            let h = hashes.get(&k).context("Missing configuration record")?;
            if different(&mo.join(&k), h)? {
                let p = stage.join(&k);
                fs::create_dir_all(p.parent().unwrap())?;
                fs::copy(root.join(&k), p)?;
                bad.insert(k, h.clone());
            }
            DONE.fetch_add(1, Relaxed);
        }
    } else {
        let mut jobs = vec![];
        let n = policy.limit(perf::solid(win::disk(mo)));
        let pool = rayon::ThreadPoolBuilder::new().num_threads(n).build()?;
        TOTAL.store(
            91619486748 + 133166310 + if variant::enabled() { variant::BYTES + 121637053 } else { 0 },
            Relaxed,
        );
        let mut count = 0;
        for (archive, h) in packages() {
            if archive == TTW {
                continue;
            }
            report(format!("Checking installed mods • {archive} • {n} threads"));
            let table: Table = serde_json::from_slice(&fs::read(root.join(&h))?)?;
            let stamps=indexed::ordered_plugins(&variant::archive(bundle,&archive),&h)?;
            count += table.len();
            let rows = table.iter().collect::<Vec<_>>();
            let found = pool.install(|| {
                rows.par_iter()
                    .map(|&(k, v)| -> Result<Option<(String, String)>> {
                        ensure!(
                            k.starts_with("mods\\") && clean(Path::new(k))? == *k,
                            "Invalid mod record"
                        );
                        let p = mo.join(k);
                        let diff = different(&p, v)? || stamps.get(k).is_some_and(|s|!indexed::time_matches(&p,*s));
                        DONE.fetch_add(p.metadata().map(|m| m.len()).unwrap_or(0), Relaxed);
                        Ok(diff.then(|| (k.clone(), v.clone())))
                    })
                    .collect::<Result<Vec<_>>>()
            })?;
            let changes = found.into_iter().flatten().collect::<Table>();
            if !changes.is_empty() {
                jobs.push((archive, h, changes))
            }
        }
        ensure!(count == variant::mod_count(), "Incomplete mod index");
        if !jobs.is_empty() {
            let mut total = 0;
            for (k, _, _) in &jobs {
                total += variant::archive(bundle, k).metadata()?.len()
            }
            DONE.store(0, Relaxed);
            TOTAL.store(total, Relaxed);
            for (k, h, t) in jobs {
                report(format!("Restoring {} files from {k}", t.len()));
                extract_mode(&variant::archive(bundle, &k), &stage, &h, Some(&t), policy)?;
                bad.extend(t);
            }
        }
    }
    commit(mo, backup, &stage, &bad)?;
    Ok(format!(
        "{} check complete • {} restored • backup {}",
        if config { "Config" } else { "Mods" },
        bad.len(),
        backup.display()
    ))
}
pub fn validate_paths(stage: &Path, mo: &Path, game: &Path) -> Result<()> {
    let read = |name: &str| -> Result<Value> {
        Ok(serde_json::from_slice(&fs::read(
            stage.join(r"plugins\data").join(name),
        )?)?)
    };
    let v = read("config.json")?;
    let check = |x: &Value| -> Result<()> {
        for (key, path) in [
            ("gamePath", game.to_owned()),
            ("mo2Path", mo.to_owned()),
            ("modsPath", mo.join("mods")),
            ("downloadsPath", mo.join("downloads")),
            ("profilePath", mo.join("profiles")),
        ] {
            ensure!(x[key] == json!(path), "Plugin path mismatch: {key}");
        }
        Ok(())
    };
    check(&v)?;
    for entry in v["savedModlists"].as_array().context("savedModlists")? {
        check(entry)?;
    }
    let mods = read(r"profiles\MO2__Default\mods.json")?;
    for entry in mods.as_array().context("mods")? {
        for key in ["modPath", "metaPath"] {
            let path = Path::new(entry[key].as_str().context("Missing mod path")?);
            ensure!(
                path.starts_with(mo.join("mods"))
                    && !path
                        .components()
                        .any(|c| matches!(c, std::path::Component::ParentDir)),
                "Invalid {key}"
            );
        }
    }
    let map = read("mo2_improved_fomod.json")?;
    for key in map.as_object().context("FOMOD")?.keys() {
        ensure!(
            Path::new(key).parent()
                == Some(Path::new(
                    &mo.join("downloads").to_string_lossy().to_lowercase()
                )),
            "FOMOD path mismatch"
        );
    }
    Ok(())
}
pub fn health(mo: &Path, game: &Path, bundle: &Path) -> Result<String> {
    win::preferences()?;
    for (k, _) in packages() {
        ensure!(
            variant::archive(bundle, &k)
                .metadata()
                .is_ok_and(|m| m.len() > 0),
            "Missing {k}"
        )
    }
    if !game.exists() && !mo.exists() {
        return Ok(
            "Source, launcher preferences and required archives found. Ready for installation."
                .into(),
        );
    }
    pair(mo, game)?;
    if variant::enabled() {
        variant::check(mo)?;
    }
    for f in [
        "ModOrganizer.exe",
        "portable.txt",
        r"mods\Root - xNVSE 6.4.9\Root\nvse_loader.exe",
        r"plugins\data\config.json",
    ] {
        ensure!(mo.join(f).is_file(), "Missing {f}")
    }
    for f in ROOT.lines() {
        ensure!(game.join(f).is_file(), "Missing {f}")
    }
    for f in include_str!("../assets/masters.txt").lines() {
        ensure!(game.join("Data").join(f).is_file(), "Missing master {f}")
    }
    let ini = fs::read_to_string(mo.join("ModOrganizer.ini"))?;
    let g = game.to_str().unwrap();
    ensure!(
        ini.contains(&format!("1\\binary={}/FalloutNV.exe", g.replace('\\', "/")))
            && ini.contains(&g.replace('\\', r"\\")),
        "Launcher path mismatch"
    );
    let v: Value = serde_json::from_slice(&fs::read(mo.join(r"plugins\data\config.json"))?)?;
    ensure!(
        v["gamePath"] == json!(game) && v["mo2Path"] == json!(mo),
        "Plugin paths differ"
    );
    validate_paths(mo, mo, game)?;
    let profile = mo.join(PROFILE);
    let settings = fs::read_to_string(profile.join("settings.ini"))?.to_ascii_lowercase();
    ensure!(
        settings.contains("localsaves=true") && settings.contains("localsettings=true"),
        "Check local saves and profile settings"
    );
    for f in [
        "plugins.txt",
        "loadorder.txt",
        "fallout.ini",
        "falloutprefs.ini",
    ] {
        ensure!(profile.join(f).is_file(), "Missing {f}")
    }
    for line in fs::read_to_string(profile.join("modlist.txt"))?
        .lines()
        .filter(|l| l.starts_with('+'))
    {
        ensure!(
            mo.join("mods").join(&line[1..]).is_dir(),
            "Missing enabled mod {line}"
        )
    }
    Ok("Health check passed • source, archives, masters, profile and launcher paths".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn relocated_settings() -> Result<()> {
        let stage = std::env::temp_dir().join(format!("relocation-{}", std::process::id()));
        let mo = Path::new(r"Q:\Example\Portable");
        let game = Path::new(r"E:\Example\New Vegas");
        let data = stage.join(r"plugins\data");
        fs::create_dir_all(data.join(r"profiles\MO2__Default"))?;
        let v = json!({"gamePath":game,"mo2Path":mo,"downloadsPath":mo.join("downloads"),"modsPath":mo.join("mods"),"profilePath":mo.join("profiles"),"savedModlists":[]});
        fs::write(data.join("config.json"), v.to_string())?;
        fs::write(data.join("mo2_improved_fomod.json"), "{}")?;
        let p = data.join(r"profiles\MO2__Default\mods.json");
        fs::write(&p, "[]")?;
        validate_paths(&stage, mo, game)?;
        fs::write(
            &p,
            json!([{"modPath":mo.join(r"mods\..\outside"),"metaPath":mo.join("mods")}]).to_string(),
        )?;
        assert!(validate_paths(&stage, mo, game).is_err());
        fs::remove_dir_all(stage)?;
        Ok(())
    }
    #[test]
    fn backup_and_restore() -> Result<()> {
        let p = std::env::temp_dir().join(format!(
            "wsg-maint-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        fs::create_dir(&p)?;
        let mo = p.join("MO2");
        let saves = mo.join(PROFILE).join("saves");
        fs::create_dir_all(&saves)?;
        fs::write(saves.join("test.fos"), b"local save")?;
        fs::write(saves.join("test.nvse"), b"sidecar")?;
        let copy = backup(&mo)?;
        for k in ["test.fos", "test.nvse"] {
            assert_eq!(
                digest(&saves.join(k))?,
                digest(&copy.join(PROFILE).join("saves").join(k))?
            )
        }
        let stage = copy.join("stage");
        fs::create_dir(&stage)?;
        fs::write(mo.join("a"), "old")?;
        fs::write(stage.join("a"), "new")?;
        let mut files = Table::from([("a".into(), "invalid".into())]);
        assert!(commit(&mo, &copy, &stage, &files).is_err());
        assert_eq!(fs::read(mo.join("a"))?, b"old");
        files.insert("a".into(), digest(&stage.join("a"))?);
        commit(&mo, &copy, &stage, &files)?;
        assert_eq!(fs::read(mo.join("a"))?, b"new");
        assert_eq!(fs::read(copy.join("originals/a"))?, b"old");
        fs::remove_dir_all(p)?;
        Ok(())
    }
}
