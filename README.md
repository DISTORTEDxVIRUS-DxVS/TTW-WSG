# TTW WSG

Windows x64 offline installer for a personal Tale of Two Wastelands setup. This source snapshot tracks **v2.8.0**. The installer and archive repacker are written in Rust.

[Changes and test results](docs/Development-280.md)

## Build

1. Install the stable Rust MSVC toolchain, Visual Studio Desktop development with C++ and the Windows SDK.
2. Extract or clone the repository into a writable directory. Run `Build.cmd` to run the installer tests and build `TTW-WSG.exe`.
3. Keep the complete `Index` directory beside the executable. Cargo may need network access on the first build.

See [the Windows build guide](INSTALL-SOURCE.txt) and [manual Cargo and repacker instructions](Source-build.md).

## Use

Supply your own licensed game and matching private archive set. Choose a clean New Vegas source and two new destination folders for portable MO2 and the deployed game. The drives can differ. Enable **Verify after install** to check the written files before first launch.

[Installation and repair guide](Readme.txt) · [v2.5.0 benchmark plan](docs/Benchmark-250.md) · [Earlier benchmark notes](docs/Benchmark.txt) · [Release verification](docs/Verification.md)

Keep `WSG280.wsg` next to Setup. Select **Original WSG** for WSG Extras alone. **SALVO 2** installs both updated profiles and also requires `SALVO280.wsg` and the existing `SALVO2.wsg` from v2.7.0. Keep the original 18 base archives together. Close MO2 before switching profiles with **Open MO2**. Use fresh destinations for v2.8.0.

## Project files

| Location | Purpose |
| --- | --- |
| `src/` | Installer UI, deployment, verification and maintenance |
| `pack/` | Repacker for the matching v2.3.0 archive set |
| `assets/` | UI artwork, configuration templates and expected hashes |
| `Index/` | Compressed file indexes for v2.3.0 and v2.4.0 |
| [tools/dashboard/](tools/dashboard/README.md) | Optional live progress monitor for verified CLI installations |
| `tools/legacy-restore/` | Source for the separate offline backup recovery utilities |

The original drive strings in the configuration template and migration code identify old paths that Setup rewrites for the chosen installation. They are not required destination drives.

## Storage

Keep game archives, mod files, personal backups, accounts, local logs and saves outside Git. The source tree cannot reconstruct the game or the private payloads on its own. Keep the complete offline archive separately. See [legacy recovery](tools/legacy-restore/READ-ME.txt) for instructions.
