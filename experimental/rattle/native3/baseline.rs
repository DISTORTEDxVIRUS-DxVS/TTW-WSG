// Append to src/main.rs only in a disposable v2.7.0 tree.
#[test]
#[ignore]
fn phase3_baseline() -> Result<()> {
    let base = PathBuf::from(std::env::var_os("WSG_BASE").unwrap());
    let alt = PathBuf::from(std::env::var_os("WSG_SALVO").unwrap());
    let dest = PathBuf::from(std::env::var_os("WSG_NEW").unwrap());
    fs::create_dir(&dest)?;
    variant::SELECTED.store(true, Relaxed);
    let mut jobs = packages();
    jobs.swap(17, 18);
    let start = Instant::now();
    let run = |id: usize| -> Result<usize> {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(2).build()?;
        let mut files = 0;
        for (name, h) in jobs.iter().skip(id).step_by(2) {
            let src = if name == variant::PACK {
                alt.join(name)
            } else {
                base.join(name)
            };
            let p = dest.join(name);
            fs::create_dir(&p)?;
            let table = indexed::restore(&src, &p, h, None, Mode::Auto)?;
            indexed::verify(&p, &table, &pool)?;
            files += table.len();
            println!(
                "Rust {name} {} files verified at {:.3}s",
                table.len(),
                start.elapsed().as_secs_f64()
            );
        }
        Ok(files)
    };
    let total = std::thread::scope(|s| {
        let a = s.spawn(|| run(0));
        let b = run(1);
        Ok::<usize, anyhow::Error>(a.join().unwrap()? + b?)
    })?;
    ensure!(total == 206628);
    println!(
        "Rust 2.7.0 total {total} files {:.3}s",
        start.elapsed().as_secs_f64()
    );
    Ok(())
}
