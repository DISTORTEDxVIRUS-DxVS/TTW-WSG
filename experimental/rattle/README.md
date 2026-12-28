# TTW WSG archive reader experiment

[Phase 3 native Linux extraction, benchmark and reproduction steps](native3/README.md)

[Phase 4 optimizations and comparison with Windows Rust v2.7.0](native3/Phase4.md)

[Phase 5 Windows drive results and reconstruction failure investigation](native3/Phase5.md)

[Phase 6 decoded frame checks, Windows readback and benchmark results](native3/Phase6.md)

[Phase 7 adaptive write pacing, SSD recovery and controlled comparison](native3/Phase7.md)

The Windows installer remains at the repository root. This directory contains an isolated prototype for the v2.7.0 archive format. Use only trusted manifests and private archive sets. No game installation, extraction to disk, save access or archive conversion is required.

## Run the compatibility tests

From this directory, set BASE_DIR to the folder with part00.wsg through part16.wsg and TTW.wsg. Set SALVO_DIR to the folder with SALVO2.wsg. Both can point to the same directory.

~~~sh
cargo test --locked --release
cargo run --locked --release -- ../.. "$BASE_DIR" "$SALVO_DIR" --full
sh smoke.sh
~~~

The Rust host selects the manifest row by archive name and length. It verifies the compressed index digest, validates frame coverage and group ranges, and reads frames in order. Without --full it decodes only the first frame of each archive. Full mode checks every compressed frame digest, decoded length and whole archive SHA-256. It uses the sixth manifest field for the physical digest because optimized archives can share a logical ID with a different encoding.

The shared src/frames.rt module checks bounds and expands kind 2 copy records. The Rust host provides file access, JSON, SHA-256 and Zstandard including dictionary decompression. The 64 MiB frame limit is specific to this prototype. See Phase 2 below for file reconstruction and extraction.

## Native Rattle target

src/main.rt exercises the shared module in the Rust dialect. The separate smoke.sh script compiles the same example with rustc in a temporary directory. It removes the dialect directive and uses the Rust module extension. This checks behavior only.

Use the [upstream bootstrap guide](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/README.md) on x86-64 Linux. The tested upstream revision is 3237c1496bb7566637d2bacf51c67d8c984d4e56. After bootstrap, point RATTLE_DIR at the subdirectory containing build/rattle and library. From this experiment directory run

~~~sh
export RATTLE_DIR=/opt/wsg-rattle/rattle
bash native.sh
~~~

This invokes the self-hosted compiler directly, builds the standard library from source and runs the native smoke executable. It needs no Bazel configuration. The Bazel target is experimental and untested. Both the reference build and native.sh use --unproved. No formal proof has been checked.

The compiler bootstrap completed in Ubuntu 24.04 under WSL 2 with six logical CPUs assigned via taskset. Stages 4 and 5 matched byte for byte. The resulting compiler SHA-256 was f33002fbf311d44a0c1d4df229dbcbed5bdb06e401a992fb12f615fdc35747e0. Two native builds produced identical smoke binaries. Changing an expected two-byte segment to three bytes in a temporary copy triggered the intended assertion.

## Initial results

The Windows Rust host checked 19 private archives, 72,139,657,088 compressed bytes and 11,526 frames across all three frame kinds. Four Rust tests passed. The compatibility smoke passed on Ubuntu 24.04 under WSL 2. These checks do not establish native Rattle compatibility or a formal correctness proof.

## Phase 2 reconstruction

Run these commands from experimental/rattle with the repository root two levels up. The output directory must be new, on a trusted local disk with ample free space. Keep it separate from MO2, Steam, saves and the source archives. Use a path owned exclusively by the test process.

~~~sh
cargo test --locked --release
cargo run --locked --release -- ../.. "$BASE_DIR" "$SALVO_DIR" --full
cargo run --locked --release -- ../.. "$BASE_DIR" "$SALVO_DIR" --extract "$NEW_OUTPUT"
~~~

Full mode reconstructs each unique file in memory a segment at a time and checks its SHA-256. Extraction also writes separate trees named after the 19 archives. It exclusively creates files, copies duplicate records and hashes every output again from disk. Metadata gaps between records are skipped. Zero-byte files are included. It does not apply timestamps, merge archives, install games or run extracted programs. On failure, treat the entire output as incomplete. Never launch it or point the installer at it.

The shared Rattle segment function checks ranges before calculating how much of a file belongs to the current frame. Rust handles archive I/O, hashing, decompression, path checks and output. Use only trusted indexes and archives. The path checks are not a sandbox against concurrent directory replacement.

### Results

All seven host tests passed. The full extraction checked 206,628 files across all 19 archives and verified the output hashes. The native Linux smoke exercises boundary cases, cross-frame reconstruction and repeated copy records with synthetic data. It does not read private archives.

For the native reference test, set RATTLE_DIR to the upstream rattle subdirectory at the revision above. After building AnTT and generating bootstrap sources, run `bash reference.sh` in Linux. Use paths without spaces for the upstream checkout and temporary directory. The upstream stage 0 compiler requires an explicit ExitCode entry point. The reference build is unproved. A successful run is a compatibility check only.
