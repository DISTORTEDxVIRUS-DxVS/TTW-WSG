# v2.4.0 verification

The benchmark and the interactive installation were separate runs.

The release build passed 12 installer tests on Windows x64. The full interactive test used a clean source, MO2 and the deployed game on separate drives, automatic performance selection, SSD staging and post-install SHA-256 verification. It ran for 21 minutes 23 seconds and reported 204,973 files written.

- The progress bar filled from left to right and reached 100%.
- The desktop shortcut opened the isolated portable MO2 instance.
- The test profile used local saves and profile-specific settings.
- The game launched at 3024 × 1296 windowed and reached the TTW menu.
- A new game reached gameplay and wrote an autosave and NVSE sidecar to the test profile.
- All 24 monitored existing save files and 16 original configuration and executable files retained their hashes.

The shortcut and new game steps included manual input. This is a launch and save-isolation check, not a long-term stability test. See [the earlier benchmark](Benchmark.txt) for a repaired one-byte mismatch and performance measurements. Keep post-install verification enabled.

The separate legacy archive completed a full trial restore of 177 files with SHA-256 checks. It is stored offline and is independent of v2.4.0.
