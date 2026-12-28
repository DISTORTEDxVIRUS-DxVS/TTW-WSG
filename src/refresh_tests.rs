use super::*;
use std::collections::HashSet;

#[test]
fn refresh_metadata() -> Result<()> {
    for (alt, file, count, plugins) in [
        (false, variant::WSG_UPDATE, 353, 157),
        (true, variant::SALVO_UPDATE, 184, 166),
    ] {
        let line = variant::REFRESH.lines().nth(alt as usize).unwrap();
        let cols: Vec<_> = line.split_whitespace().collect();
        assert_eq!(cols[0], file);
        assert_eq!(cols[2], variant::update_id(alt));
        let bytes = fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("Index")
                .join(cols[3]),
        )?;
        assert_eq!(catalog::hash(&bytes), cols[4]);
        let index: catalog::Index =
            serde_json::from_slice(&zstd::bulk::decompress(&bytes, 128 << 20)?)?;
        let paths: Vec<_> = index.groups.iter().flat_map(|g| &g.4).collect();
        assert_eq!(paths.len(), count);
        assert_eq!(
            paths
                .iter()
                .filter(|(k, _)| k.starts_with(variant::profile(alt)))
                .count(),
            13
        );
        let mut dates = HashSet::new();
        for (key, t) in paths {
            assert!(key.starts_with("mods\\") || key.starts_with(variant::profile(alt)));
            assert!(!key.to_lowercase().contains("\\saves\\"));
            assert_eq!(key.contains(" - Profile Load Order\\"), t.is_some());
            if let Some(stamp) = t {
                assert!(dates.insert(stamp));
            }
        }
        assert_eq!(dates.len(), plugins);
    }
    Ok(())
}

#[test]
#[ignore = "Requires private v2.5, v2.7 and v2.8 archive directories and fresh verification destination"]
fn check_release() -> Result<()> {
    let dir = |key| std::env::var(key).map(PathBuf::from);
    let base = dir("WSG_ARCHIVES")?;
    let salvo = dir("WSG_TEST_SALVO")?;
    let refresh = dir("WSG_REFRESH")?;
    let dest = dir("WSG_CHECK_DEST")?;
    fs::create_dir(&dest)?;
    let pool = engine::pool(win::Disk::Ssd, Mode::Balanced)?;
    let mut seen = HashSet::new();
    let mut mods = HashSet::new();
    let mut count = 0;
    let mut files = 0;
    let mut targets = Table::new();
    variant::SELECTED.store(true, Relaxed);
    for (name, id) in packages() {
        let supplement = matches!(name.as_str(), variant::WSG_UPDATE | variant::SALVO_UPDATE);
        let src = if supplement {
            &refresh
        } else if name == variant::PACK {
            &salvo
        } else {
            &base
        };
        if name == TTW {
            seen.clear();
        }
        let plan = engine::Plan::read(src.join(&name), &id, &mut seen)?;
        let idx = indexed::load(&plan.file, &id)?;
        for g in idx.groups {
            for (path, _) in g.4 {
                if let Some(rest) = path.strip_prefix("mods\\") {
                    mods.insert(rest.split('\\').next().unwrap().to_lowercase());
                }
                if path.starts_with("profiles\\") {
                    ensure!(supplement, "Old profile survived: {path}");
                }
            }
        }
        files += plan.files.len();
        count += plan
            .files
            .keys()
            .filter(|k| k.starts_with("mods\\"))
            .count();
        if name != TTW {
            targets.extend(plan.files.clone());
        }
        if supplement || matches!(name.as_str(), "part00.wsg" | "part10.wsg" | variant::PACK) {
            let table = indexed::restore(&plan.file, &dest, &id, None, Mode::Quiet)?;
            ensure!(
                table == plan.files && plan.check(&dest, &pool, false)?.is_empty(),
                "Restore failed {name}"
            );
            println!("Restored and verified {name} ({} files)", table.len());
        }
        if supplement {
            let alt = name == variant::SALVO_UPDATE;
            let profile = dest.join(variant::profile(alt));
            let list = fs::read_to_string(profile.join("modlist.txt"))?;
            for line in list
                .lines()
                .filter(|s| s.starts_with('+') || (!alt && s.starts_with('-')))
            {
                ensure!(mods.contains(&line[1..].to_lowercase()), "Missing {line}");
            }
            let load = fs::read_to_string(profile.join("loadorder.txt"))?;
            let mut stamps: Vec<_> = indexed::ordered_plugins(&plan.file, &id)?
                .into_iter()
                .collect();
            stamps.sort_by_key(|(_, t)| *t);
            let ordered: Vec<_> = stamps
                .iter()
                .map(|(k, _)| k.rsplit('\\').next().unwrap())
                .collect();
            assert_eq!(
                ordered,
                load.lines()
                    .filter(|l| ordered.contains(l))
                    .collect::<Vec<_>>()
            );
            if !alt {
                assert_eq!((mods.len(), count, files), (623, 202026, 205310 - 575));
            }
        }
    }
    assert_eq!(
        (mods.len(), count, files),
        (649, variant::mod_count(), 207136)
    );
    for k in update_paths::REPLACED {
        ensure!(targets.contains_key(k));
    }
    if let Ok(audit) = dir("WSG_ACTIVE_AUDIT") {
        let rows = fs::read_to_string(audit)?;
        for row in rows.lines() {
            let parts: Vec<_> = row.split('\t').collect();
            ensure!(
                targets.get(parts[5]).is_some_and(|h| h == parts[4]),
                "Live file differs: {}",
                parts[5]
            );
        }
        println!(
            "Matched {} active files to final installer catalog",
            rows.lines().count()
        );
    }
    println!(
        "PASS {files} total files, {count} mod files, {} mods",
        mods.len()
    );
    Ok(())
}
