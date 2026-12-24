# TTW WSG version history

Reconstructed from the archived readmes, project history and build tests. The original release had no version number in the archive. Versions 1.1 through 1.2.0 came from the saved rollback folders. All ten legacy executables matched the SHA-256 records in the offline catalog.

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
