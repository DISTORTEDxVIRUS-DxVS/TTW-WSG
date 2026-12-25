# TTW WSG

Windows x64 offline installer for a personal Tale of Two Wastelands setup. This source snapshot tracks **v2.6.0**. The installer and archive repacker are written in Rust.

[Changes and validation plan](docs/Development-260.md)

## Windows x64 download

[Download TTW WSG v2.6.0](Precompiled/TTW-WSG-2.6.0-win64.zip) · [SHA-256 checksum](Precompiled/SHA256.txt)

Extract the complete ZIP and keep the Index folder beside TTW-WSG.exe. Select the existing private archive folder under Offline Archives. The ZIP contains no game files or mod payloads. See [release notes](Precompiled/CHANGELOG.md).

## Build

1. Install the stable Rust MSVC toolchain, Visual Studio Desktop development with C++ and the Windows SDK.
2. Extract or clone the repository into a writable directory. Run `Build.cmd` to run the installer tests and build `TTW-WSG.exe`.
3. Keep the complete `Index` directory beside the executable. Cargo may need network access on the first build.

See [the Windows build guide](INSTALL-SOURCE.txt) and [manual Cargo and repacker instructions](Source-build.md).

## Use

Supply your own licensed game and matching private archive set. Choose a clean New Vegas source and two new destination folders for portable MO2 and the deployed game. The drives can differ. Enable **Verify after install** to check the written files before first launch.

[Installation and repair guide](Readme.txt) · [v2.5.0 benchmark plan](docs/Benchmark-250.md) · [Earlier benchmark notes](docs/Benchmark.txt) · [Release verification](docs/Verification.md)

## Project files

| Location | Purpose |
| --- | --- |
| `src/` | Installer UI, deployment, verification and maintenance |
| `pack/` | Repacker for the matching v2.3.0 archive set |
| `assets/` | UI artwork, configuration templates and expected hashes |
| `Index/` | Compressed file indexes for v2.3.0 and v2.4.0 |
| `tools/legacy-restore/` | Source for the separate offline backup recovery utilities |

The original drive strings in the configuration template and migration code identify old paths that Setup rewrites for the chosen installation. They are not required destination drives.

## Storage

Keep game archives, mod files, personal backups, accounts, local logs and saves outside Git. The source tree cannot reconstruct the game or the private payloads on its own. Keep the complete offline archive separately. See [legacy recovery](tools/legacy-restore/READ-ME.txt) for instructions.
