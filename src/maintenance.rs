use super::*;
fn mods(index: catalog::Index) -> Table {
    let mut t = Table::new();
    for catalog::Group(_, _, h, d, paths) in index.groups {
        if !d {
            for (k, _) in paths {
                if k.starts_with("mods\\") {
                    t.insert(k, h.clone());
                }
            }
        }
    }
    t
}
pub fn update(
    mo: &Path,
    bundle: &Path,
    backup: &Path,
    mode: Mode,
    report: &(impl Fn(String) + Sync),
) -> Result<String> {
    let dir = mo.join(".wsg-maintenance");
    win::check_path(&dir)?;
    let mut prior = Table::new();
    let active = dir.join("active.json");
    let names: Vec<String> = if active.exists() {
        serde_json::from_slice(&fs::read(active)?)?
    } else {
        fs::read_dir(&dir)?
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| n.len() == 64)
            .collect()
    };
    for id in names {
        ensure!(id.len() == 64 && id.bytes().all(|x| x.is_ascii_hexdigit()));
        let old: Table = serde_json::from_slice(&fs::read(dir.join(id))?)?;
        for (k, v) in old {
            ensure!(prior.insert(k, v).is_none(), "Ambiguous prior installation")
        }
    }
    ensure!(!prior.is_empty(), "No previous mod index");
    let stage = backup.join("staging");
    fs::create_dir(&stage)?;
    fs::create_dir(stage.join(".wsg-maintenance"))?;
    let mut changes = Table::new();
    let mut ids = vec![];
    TOTAL.store(
        packages()
            .iter()
            .filter(|(n, _)| n != TTW)
            .map(|(n, _)| {
                variant::archive(bundle, n)
                    .metadata()
                    .map_or(0, |m| m.len())
            })
            .sum(),
        Relaxed,
    );
    for (n, id) in packages() {
        if n == TTW {
            continue;
        }
        report(format!("Comparing {n} with installed manifest"));
        let src = variant::archive(bundle, &n);
        let now = mods(indexed::load(&src, &id)?);
        let mut delta = Table::new();
        for (k, v) in &now {
            ensure!(clean(Path::new(k))? == *k);
            let old = prior.remove(k);
            if old.as_ref() == Some(v) {
                continue;
            }
            let p = mo.join(k);
            win::check_path(&p)?;
            if p.try_exists()? {
                let seen = digest(&p)?;
                if seen == *v {
                    continue;
                }
                ensure!(
                    old.as_ref() == Some(&seen),
                    "Local edit conflicts with update: {k}"
                )
            }
            delta.insert(k.clone(), v.clone());
        }
        if !delta.is_empty() {
            extract_mode(&src, &stage, &id, Some(&delta), mode)?;
            changes.extend(delta)
        } else {
            DONE.fetch_add(src.metadata()?.len(), Relaxed);
        }
        let key = format!(r".wsg-maintenance\{id}");
        if !dir.join(&id).exists() {
            fs::write(stage.join(&key), serde_json::to_vec(&now)?)?;
            changes.insert(key.clone(), digest(&stage.join(key))?);
        }
        ids.push(id);
    }
    ensure!(
        prior.is_empty(),
        "Update removes managed files. Use a fresh install to retain the old setup."
    );
    let count = changes.keys().filter(|k| k.starts_with("mods\\")).count();
    let key = r".wsg-maintenance\active.json";
    fs::write(stage.join(key), serde_json::to_vec(&ids)?)?;
    changes.insert(key.into(), digest(&stage.join(key))?);
    service::commit(mo, backup, &stage, &changes)?;
    Ok(format!(
        "Incremental update complete • {count} changed mod files • originals in {}",
        backup.display()
    ))
}
pub fn audit(
    mo: &Path,
    game: &Path,
    bundle: &Path,
    report: &(impl Fn(String) + Sync),
) -> Result<String> {
    let settings: Table =
        serde_json::from_slice(&fs::read(mo.join(".wsg-maintenance/config-hashes.json"))?)?;
    let runtime: Table = serde_json::from_slice(&fs::read(game.join("WSG-files.json"))?)?;
    init_steps();
    let mods = engine::pool(system::disk(mo), Mode::Auto)?;
    let data = engine::pool(system::disk(game), Mode::Auto)?;
    let audit_group = |is_game: bool| -> Result<usize> {
        let mut count = 0;
        for (n, h) in packages()
            .into_iter()
            .filter(|(n, _)| (n == TTW) == is_game)
        {
            report(format!("Reading installed files • {n}"));
            let mut files = Table::new();
            for catalog::Group(_, _, sha, dir, paths) in
                indexed::load(&variant::archive(bundle, &n), &h)?.groups
            {
                if !dir {
                    for (k, t) in paths {
                        if n==variant::WSG_UPDATE || n==variant::SALVO_UPDATE {
                            if let Some(stamp)=t {
                                ensure!(indexed::time_matches(&mo.join(&k),stamp),"Plugin timestamp changed: {k}. Run mod repair.");
                            }
                        }
                        files.insert(k.clone(), settings.get(&k).unwrap_or(&sha).clone());
                    }
                }
            }
            if n == TTW {
                for k in ROOT.lines() {
                    files.insert(
                        k.into(),
                        runtime
                            .get(k)
                            .context("Missing game manifest entry")?
                            .clone(),
                    );
                }
            } else if n == "part00.wsg" {
                files.extend(
                    settings
                        .iter()
                        .filter(|(k, _)| !k.starts_with(variant::ALT))
                        .map(|(k, v)| (k.clone(), v.clone())),
                );
                files.insert("portable.txt".into(), catalog::hash(&[]));
            }
            indexed::verify(
                if n == TTW { game } else { mo },
                &files,
                if n == TTW { &data } else { &mods },
            )?;
            count += files.len();
            DONE.fetch_max(indexed::STEP.load(Relaxed), Relaxed);
        }
        Ok(count)
    };
    let count = if win::distinct(mo, game) && pipeline::ram().1 >= 6 {
        let (a, b) = rayon::join(|| audit_group(true), || audit_group(false));
        a? + b?
    } else {
        audit_group(true)? + audit_group(false)?
    };
    Ok(format!("Verified {count} installed file checks • SHA-256"))
}
fn init_steps() {
    indexed::STEP.store(0, Relaxed);
    indexed::STEPS.store(205000, Relaxed);
    TOTAL.store(205000, Relaxed);
}
fn snapshot(p: &Path, base: &Path, t: &mut Table) -> Result<()> {
    for e in fs::read_dir(p)? {
        let path = e?.path();
        win::check_path(&path)?;
        if path.is_dir() {
            snapshot(&path, base, t)?
        } else {
            t.insert(
                path.strip_prefix(base)?.display().to_string(),
                digest(&path)?,
            );
        }
    }
    Ok(())
}
pub fn retain(mo: &Path, latest: &Path) -> Result<()> {
    let marker = format!("TTW WSG 2.8.0\n{}", mo.display());
    fs::write(latest.join(".wsg-managed"), &marker)?;
    let prefix = format!("{}.backup-", mo.file_name().unwrap().to_string_lossy());
    let mut dirs = vec![];
    for e in fs::read_dir(mo.parent().unwrap())? {
        let p = e?.path();
        if !p
            .file_name()
            .unwrap()
            .to_string_lossy()
            .strip_prefix(&prefix)
            .is_some_and(|v| v.parse::<u64>().is_ok())
        {
            continue;
        }
        win::check_path(&p)?;
        if fs::read_to_string(p.join(".wsg-managed")).ok().as_ref() == Some(&marker) {
            dirs.push(p)
        }
    }
    dirs.sort();
    let mut current = Table::new();
    snapshot(latest, latest, &mut current)?;
    for d in dirs.iter().rev().skip(5) {
        if d == latest || d.join("originals").exists() || d.join("staging").exists() {
            continue;
        }
        let mut old = Table::new();
        snapshot(d, d, &mut old)?;
        if old == current
            && old
                .keys()
                .all(|k| k == "backup.txt" || k == ".wsg-managed" || k.starts_with("profiles\\"))
        {
            for k in old.keys() {
                fs::remove_file(d.join(k))?
            }
            remove_empty(d)?;
        }
    }
    Ok(())
}
fn remove_empty(d: &Path) -> Result<()> {
    for e in fs::read_dir(d)? {
        let e = e?;
        if e.file_type()?.is_dir() {
            remove_empty(&e.path())?
        }
    }
    fs::remove_dir(d)?;
    Ok(())
}
#[cfg(test)]
#[test]
fn failed_update_rolls_back() -> Result<()> {
    let root = std::env::temp_dir().join(format!("rollback-{}", std::process::id()));
    let b = root.join("backup");
    let s = b.join("staging");
    fs::create_dir_all(&s)?;
    for n in ["a", "b"] {
        fs::write(root.join(n), "old")?;
        fs::write(s.join(n), "new")?
    }
    fs::create_dir_all(b.join("originals/b"))?;
    let files = Table::from([
        ("a".into(), catalog::hash(b"new")),
        ("b".into(), catalog::hash(b"new")),
    ]);
    assert!(service::commit(&root, &b, &s, &files).is_err());
    assert_eq!(fs::read(root.join("a"))?, b"old");
    assert_eq!(fs::read(root.join("b"))?, b"old");
    fs::remove_dir_all(root)?;
    Ok(())
}
