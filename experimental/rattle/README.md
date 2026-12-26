# TTW WSG archive reader experiment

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

The unproved stage 0 native smoke passed. Formal proofs remain pending. Follow the [upstream bootstrap guide](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/README.md) on x86-64 Linux. With RATTLE_DIR pointing at the bootstrapped rattle subdirectory containing MODULE.bazel and user.bazelrc, the intended command is

~~~sh
bazel --bazelrc="$RATTLE_DIR/user.bazelrc" run --override_module=rattle="$RATTLE_DIR" //:wsg_frames
~~~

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
