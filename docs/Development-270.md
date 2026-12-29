# TTW WSG 2.7.0

## Profile selection

Original WSG installs the standard profile. SALVO 2 adds a second profile with local saves and settings. Close MO2 before selecting a different profile in Setup and using Open MO2. The Shortcut button creates a profile-specific link. Use fresh destinations when moving from a standard-only installation to both profiles.

## Offline package

The 18 base archives remain unchanged. The optional SALVO2.wsg adds 24 mod folders, 1,642 mod files and 13 profile files. The packer deduplicates identical files and checks compressed frames before writing the archive. Setup uses the matching index for extraction and verification. Maintenance detects the installed variant from its marker.

For maintainers building a new private package, use an empty output directory and a reviewed portable MO2 source. The packer reads enabled mods absent from the base indexes and an explicit list of profile files. Review those inputs for private data before packaging. Run these commands from the project root in the developer shell.

~~~powershell
cargo run --locked --release --example salvo -- $moRoot $outputDir
cargo run --locked --release --example salvo_counts -- $outputDir
Copy-Item "$outputDir\salvo.idx" Index\salvo.idx
Copy-Item "$outputDir\salvo.txt" assets\salvo.txt
~~~

Rebuild Setup after updating the index, manifest and generated counts. Keep the archive private. To include the sample repair test, set WSG_ARCHIVES to the base archive folder and WSG_TEST_SALVO to the SALVO archive folder, then run `cargo test --locked --release -- --include-ignored`.

## Validation

All 19 tests passed, including sample repair across all 19 archives. A split-drive installation completed in 692 seconds with 206,628 files verified and zero repairs. Original WSG and SALVO 2 opened in portable MO2. The SALVO shortcut, new game, profile-local save and two Alt+Tab cycles worked.

The initial standard-user launch returned Windows error 5. After a reboot, directly launching the test MO2 and game succeeded without elevation. The shortcut itself was configured for elevation during that retest. Both profiles recorded 3096 × 1296 windowed. OneTweak displayed a 3440 × 1440 borderless window. Internal rendering resolution was not measured.
