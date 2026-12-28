# TTW WSG v2.8.0

This Rust release uses the updated WSG Extras and WSG Extras (Salvo 2) profiles. Start in fresh folders and keep v2.7.0 for comparison. The maintenance actions check the v2.8.0 release marker before changing an installation.

| Choice | Default MO2 profile | Enabled mods | Plugins | Additional private files |
| --- | --- | ---: | ---: | --- |
| Original WSG | WSG Extras | 449 | 175 | WSG280.wsg |
| SALVO 2 | WSG Extras (Salvo 2) | 447 | 184 | WSG280.wsg, SALVO2.wsg, SALVO280.wsg |

Both choices need the same 18 v2.5.0 base archives. SALVO 2 installs both profiles. Put the new supplements beside Setup. For SALVO2.wsg, Setup checks the selected archive directory, its own directory and sibling TTW WSG v2.7.0 directories. Keep each version's own Index with its executable.

## Changes

- The supplements supply 13 settings and list files per profile, four new mod folders and three changed shared INIs. The archived profiles and superseded INIs are filtered from the older indexes in memory. The original archive files remain byte-for-byte identical.
- The load-order overrides contain 157 standard and 166 SALVO plugins. Each copy carries its own timestamp, including deduplicated files. Verification and mod repair check timestamps. Keep both profile-local save directories separate.
- Display settings apply to FalloutCustom.ini as well as Fallout.ini and FalloutPrefs.ini. Config reset includes all three. The saved timing history is specific to v2.8.0.
- Disabled legacy entries in the SALVO mod list are preserved as supplied. Only enabled mods are required for that profile. No new game saves or live MO2 session files are packaged.

## Maintainer checks

The release build passed 19 standard tests and both private checks. All 19 reused archives matched their expected SHA-256 digests. The five affected archives restored 25,001 files to an isolated scratch tree. All 537 supplement files matched their source hashes, including 323 plugin copies with matching modification times. The combined catalog matched 69,627 files across 475 enabled mod folders. The repair test restored one damaged sample per archive and corrected a timestamp-only change in each supplement. This validation covers packaging and extraction. It does not cover a full deployment or gameplay.

The committed indexes and hashes correspond to one private snapshot. Build Setup with Build.cmd. Repack only from reviewed inputs with an empty output directory. The refresh example expects this release's file counts, reads only the four named mod folders, three INIs and profile allowlist, and rejects linked inputs beneath the MO2 root.

~~~powershell
cargo run --release --locked --example refresh -- $mo2 $emptyOutput
~~~

When the inputs change, review the emitted indexes and manifests before rebuilding. Copy WSG280.idx and SALVO280.idx into Index. Concatenate WSG280.txt then SALVO280.txt, one line each, into assets/refresh.txt. Recheck profile names, file counts, space totals and superseded paths. Keep private .wsg files out of Git.

For private verification, supply the three archive folders and a new scratch destination. Run one test at a time. The release check fully restores the five affected archives and validates the combined catalog. The repair test deliberately damages isolated samples and checks restoration across all archives. The release check leaves its scratch destination for inspection.

~~~powershell
$env:WSG_ARCHIVES=$baseFolder
$env:WSG_TEST_SALVO=$v270Folder
$env:WSG_REFRESH=$v280Folder
$env:WSG_CHECK_DEST=$newScratchPath
cargo test --locked --release --bin ttw-wsg refresh_tests::check_release -- --exact --ignored --nocapture
cargo test --locked --release --bin ttw-wsg engine::archive_roundtrip -- --exact --ignored --nocapture
~~~
