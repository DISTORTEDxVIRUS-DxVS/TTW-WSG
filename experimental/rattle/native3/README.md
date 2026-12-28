# Native extraction benchmark

See [Phase 7 adaptive pacing](Phase7.md) and [Phase 6 diagnostics and Windows readback](Phase6.md) for the current implementation. The [Phase 5 incident](Phase5.md) remains unresolved. The two-worker design and single pair below describe Phase 3 at commit `8af7f41`. The build and baseline commands also work with Phase 7.

The self-hosted Rattle compiler builds a Linux x86-64 executable. Two Rattle workers own separate decompression and hash contexts. Each reads one archive at a time, checks compressed frames, reconstructs files across frame boundaries, exclusively creates output files, materializes duplicate copies and reads each file back for SHA-256 verification. Rattle also checks the full physical archive digest. Rattle calls libzstd for dictionary and standard decompression and OpenSSL EVP for SHA-256 through the C ABI. The kind 2 copy decoder is in frames.rt.

The native process consumes binary plans prepared once by the Rust index converter. Rust is not called during native extraction. Plans contain file names and expected hashes, so keep them private and trusted. The converter checks each index against the repository manifest. Protect the plan directory against changes after conversion. The native process trusts these plans and does not authenticate their origin. Use only trusted local data and a fresh, private output directory without competing writers or symlinks. Failures may leave partial output. This build is unproved and does not apply timestamps, merge archive roots, deploy the game or launch MO2.

## Reproduce

Use the upstream Rattle revision and bootstrap procedure in the [parent README](../README.md). Keep stage 5 compiler artifacts in place. Install GCC, libzstd-dev, libssl-dev and Python 3 in Linux. Work from experimental/rattle. Set BASE, SALVO, PLANS and NEW to absolute paths. PLANS and NEW must be absent, and their parents must exist. The Rust conversion can run on Windows with equivalent Windows paths before switching to Linux.

~~~sh
cargo test --release --locked
cargo run --release --locked -- ../.. "$BASE" "$SALVO" --plans "$PLANS"
export RATTLE_DIR=/opt/wsg-rattle/rattle
bash native3/build.sh
ulimit -c 0
python3 native3/fixtures.py native3/wsg-native
python3 native3/time_run.py native3/wsg-native "$PLANS" "$BASE" "$SALVO" "$NEW"
~~~

The current fixture generates 19 tiny archives, checks 577 outputs including duplicates and empty files, and expects failures for an existing destination, changed compressed bytes, incorrect content hashes and traversal. The timing wrapper requires all 206,628 files from the tested private set. Budget at least 157 GiB plus filesystem overhead per real output tree.

## Windows Rust baseline

Use a disposable copy of v2.7.0 at commit 9b91331543403f50cb7d46664c589f1d88d51c2c with Index intact. Append baseline.rs to that copy's src/main.rs only. In an x64 Visual Studio developer PowerShell, set WSG_BASE and WSG_SALVO to the matching archive directories and WSG_NEW to an unused destination. Run from the copy's root.

~~~powershell
$env:RUSTFLAGS='-C target-feature=+crt-static'
$env:RAYON_NUM_THREADS='4'
cargo test --locked --release --bin ttw-wsg phase3_baseline -- --exact --ignored --nocapture
~~~

## Single paired run

| Engine | Extraction and readback | Files |
| --- | ---: | ---: |
| Windows Rust v2.7.0 | 636.912 s | 206,628 |
| Linux Rattle on WSL 2 | 3,635.157 s | 206,628 |

Both runs used the same 19 archives (72,139,657,088 bytes) on F: and fresh separate NTFS directories on Q:. Rust ran first. The native time was 5.71 times the Rust time. See [per-archive completion times](timings.csv). Times in the CSV are cumulative since each run began, so concurrent archive times overlap.

These are end-to-end engine measurements with two archive workers using the same even/odd assignment. They exclude compilation, offline plan preparation and the independent comparison. Rust uses the v2.7.0 indexed restore and verify routines, including their internal parallelism and timestamp handling. Rattle uses two workers, immediate readback, an extra whole-archive hash and WSL mounted Windows drives. Rust timing starts inside the harness. Rattle timing includes starting the process. Caches were not flushed. A single pair cannot separate compiler, workload, thread count and filesystem effects. A Linux-local filesystem control would help measure the WSL mount cost.

## Independent comparison

A separate PowerShell pass found 206,628 matching relative paths, file lengths and SHA-256 digests, totaling 168,197,723,829 bytes per tree. Use PowerShell 7 to repeat the content comparison with `./native3/Compare.ps1 -RustRoot $rustOutput -NativeRoot $nativeOutput`. This comparison excludes metadata and empty directories.
