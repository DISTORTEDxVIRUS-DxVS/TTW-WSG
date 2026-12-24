# Comparing TTW WSG 2.5.0 and 2.4.0

Keep both release directories and the same clean Steam source. Use one complete v2.4.0 archive set for both builds. Do not point either build at an existing MO2 profile, deployment or save folder.

1. Run each executable from its release folder with its matching Index. Use new empty destination paths on the same two physical drives for each trial.
2. Start with Auto, 3024 × 1296 windowed if supported, verification enabled and caching disabled. Repeat with caching requested. Record whether Smart TTW cache actually ran.
3. Alternate build order for at least three trials each. Avoid other disk activity. Compare median elapsed time, peak memory and total bytes read and written. Record cold and warm runs separately.
4. Retain the setup logs from %LOCALAPPDATA%\TTW WSG\Logs. Verification timings can overlap extraction. Do not add them to the elapsed time.
5. Run Verify files on each completed pair. Compare managed files against their expected hashes. Compare generated paths, display settings, desktop shortcut and profile-local saves separately.
6. Use only disposable test copies to exercise pause, resume and repair. Check that a persistent mismatch blocks publishing.

## Optional archive recovery test

From an x64 Visual Studio developer shell with Rust installed, set WSG_ARCHIVES to the private archive directory and run the following in PowerShell from the source folder.

    $env:RUSTFLAGS = "-C target-feature=+crt-static"
    cargo test --locked --release --target x86_64-pc-windows-msvc archive_roundtrip -- --ignored --nocapture

This checks the indexes and uses a temporary directory to restore one deliberately damaged sample per archive. It does not install the game. A full installation is needed to measure overall performance and check every output file.
