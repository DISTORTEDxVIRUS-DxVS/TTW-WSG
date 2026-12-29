# TTW WSG version history

Reconstructed from the archived readmes, project history and build tests. The original release had no version number in the archive. Versions 1.1 through 1.2.0 came from the saved rollback folders. All ten legacy executables matched the SHA-256 records in the offline catalog.

## [v2.8.0](TTW-WSG-2.8.0-win64.zip)

Updated both profiles and added two small supplements so the installer can reuse the existing archives. Setup verifies and repairs plugin timestamps and checks the installed version before maintenance. Use fresh installation folders.

Both profile health checks passed. Extraction and repair tests covered the changed files and all 21 archives. Full deployment and gameplay testing are still pending for this build.

[Source commit](https://github.com/DISTORTEDxVIRUS-DxVS/TTW-WSG/commit/7c224c866c3b947ebb97ad9e7fa3c2c81efde7c2) · [Profile details and test coverage](https://github.com/DISTORTEDxVIRUS-DxVS/TTW-WSG/blob/7c224c866c3b947ebb97ad9e7fa3c2c81efde7c2/docs/Development-280.md)

## [v2.7.0](TTW-WSG-2.7.0-win64.zip)

Added the SALVO 2 option, profile-specific desktop shortcuts and separate settings and saves. The split-drive test covered switching profiles, starting a new game and returning to gameplay after two Alt+Tab cycles.

[Source commit](https://github.com/DISTORTEDxVIRUS-DxVS/TTW-WSG/commit/9b91331543403f50cb7d46664c589f1d88d51c2c) · [Profile setup](https://github.com/DISTORTEDxVIRUS-DxVS/TTW-WSG/blob/9b91331543403f50cb7d46664c589f1d88d51c2c/docs/Development-270.md)

## [v2.6.0](TTW-WSG-2.6.0-win64.zip)

Added drive-aware verification, separate progress bars, automatic profile save folders and checks for relocated plugin paths. The split-drive test verified 204,973 files and a 3096 × 1296 windowed launch. The smaller progress bars can expand from the center.

[Source commit](https://github.com/DISTORTEDxVIRUS-DxVS/TTW-WSG/commit/6267b6307c0798a380ea63d4e5cd7b5d8f1bc20d) · [Build notes](https://github.com/DISTORTEDxVIRUS-DxVS/TTW-WSG/blob/6267b6307c0798a380ea63d4e5cd7b5d8f1bc20d/docs/Development-260.md)

## [v2.5.0](TTW-WSG-2.5.0-win64.zip)

Enabled adaptive archive scheduling, overlapping verification, reusable hashing workers and selective recovery of damaged staged files. Added smart caching, verification-aware progress and per-archive timing. Full installation benchmarking is pending.

[Source commit](https://github.com/DISTORTEDxVIRUS-DxVS/TTW-WSG/commit/166f2ebb71c3809dee022104f5dfc656c28fb1d3)

## [v2.4.0](TTW-WSG-2.4.0-win64.zip)

Added indexed extraction, optional post-install SHA-256 readback, installed-file audits and updated maintenance tools. Supports the v2.3.0 and v2.4.0 WSG sets. This download uses the tested develop build at 1ad74d2.

[Source commit](https://github.com/DISTORTEDxVIRUS-DxVS/TTW-WSG/commit/1ad74d28ed42570c9f93ac1d1c7b19b81aa3a3dc)

## [v2.3.0](TTW-WSG-2.3.0-win64.zip)

Switched to 18 WSG archives with Zstandard level 22 frames and deduplication. Restored duplicates as separate files and checked file contents with SHA-256. Supported pause and resume, mod repair and configuration reset.

## [v2.2.0](TTW-WSG-2.2.0-win64.zip)

Added Steam source detection, storage and memory checks, optional SSD staging, setup logs, an MO2 launch button and desktop shortcuts.

## [v2.1.0](TTW-WSG-2.1.0-win64.zip)

Added Quick Repair using recorded metadata alongside Full Repair with file hashing. Added performance presets and parallel verification.

## [v2.0.1](TTW-WSG-2.0.1-win64.zip)

Fixed the progress bar so it fills from left to right.

## [v2.0.0](TTW-WSG-2.0.0-win64.zip)

Rebuilt Setup in Rust for Windows x64. Kept compatibility with the 18 v1.2.1 archives and added a separate Rust deployment repair path.

## [v1.2.1](TTW-WSG-1.2.1-win64.zip)

Added automatic retries for temporary folder locks during finalization and refined display configuration and progress estimates.

## [v1.2.0](TTW-WSG-1.2.0-win64.zip)

Introduced the New Vegas themed setup interface, overall progress bar and display resolution selection.

## [v1.1.1](TTW-WSG-1.1.1-win64.zip)

Added independent MO2 and game destinations, including separate drives. Updated plugin paths to follow the selected installation.

## [v1.1](TTW-WSG-1.1-win64.zip)

Added private TTW deployment from a clean Steam New Vegas installation with DLC and a repair option for deployed game files.

## [Original](TTW-WSG-original-win64.zip)

Restored the portable MO2 mod list onto an existing TTW 3.4 setup. Required the original check.tar.zst and 17 matching parts.
