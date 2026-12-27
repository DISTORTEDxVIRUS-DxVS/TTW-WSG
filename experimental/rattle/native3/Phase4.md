# Phase 4 extraction and verification

Keep the Windows Rust v2.7.0 engine for deployment. On the same F: to Q: workload the Phase 4 median was 65.4% longer than Rust. Linux-local Phase 4 took 13.3% less time than Phase 3. The latter comparison changes the engine while holding the Linux filesystem constant. The Linux-local result excludes staging and cannot predict Windows install time.

## Results

Elapsed seconds for extraction and verification of 19 archives, 11,526 frames and 206,628 files. Each completed tree contained 168,197,723,829 bytes. See [all attempts](phase4.csv).

| Storage and engine | Run 1 | Run 2 | Run 3 | Median |
| --- | ---: | ---: | ---: | ---: |
| WSL ext4 Phase 3 | 697.826 | 706.869 | 743.966 | 706.869 |
| WSL ext4 Phase 4 diagnostic build | 594.691 | 673.383 | 612.851 | 612.851 |
| Windows F: to Q: Rust v2.7.0 | 1123.561 | 717.971 | 695.341 | 717.971 |
| WSL mounted F: to Q: Phase 4 diagnostic build | 1265.951 | 1167.754 | 1187.213 | 1187.213 |

**Unresolved integrity failure.** The initial Phase 4 build passed twice on ext4 and aborted on a SHA-256 mismatch in the third run. Independent hashing then matched all 19 staged inputs against the plans. Six output files were shorter than expected when processing stopped. All other files present matched. The failing check was not recorded. The diagnostic build adds the check stage and file or frame context to failures. All six runs of that build passed. This does not establish the cause or prove a fix. Keep the experiment isolated and retain failed-run diagnostics. Never resume from a partial destination.

## Changes

- Reuse packed and decoded frame buffers where possible. Assemble files up to 256 KiB in memory and reuse those bytes for duplicates. Stream larger files and copy their duplicates from the first output.
- Prioritize larger jobs by archive bytes plus 4,096 times plan bytes. Workers take the next job from a shared queue. Use the smaller of half the available CPUs and half the available GiB, rounded down and bounded to 1–6 workers.
- Read completed files back for SHA-256 in batches of 256 files or 64 MiB, whichever threshold is reached first. A single large file may exceed this threshold. Allow one outstanding batch per worker, join before dispatching another and drain the tail. Use synchronous verification below two CPUs or two available GiB.

## Reproduction and limits

Use the [build, fixture and Rust baseline instructions](README.md). The tested system ran Ubuntu 24.04 on WSL 2 with a Q:-backed ext4 virtual disk. Phase 4 reported 32 CPUs, 14 GiB available, six workers and parallel readback. Phase 3 used two workers. The Windows baseline used two archive workers with internal parallelism and RAYON_NUM_THREADS=4.

For ext4, build Phase 3 from 8af7f41 into ~/native3/wsg-native and this version into ~/p4/native3/wsg-native. Put the timing scripts in ~/p4/native3, trusted plans in ~/p4/plans and verified copies of all 19 archives together in ~/p4/input. Run `python3 ~/p4/native3/local_run.py old` or substitute `new`. The helper deletes its fresh output only after successful verification and count and size checks. The initial order was old/new, new/old, old/new. The three diagnostic reruns followed the failure, so the Linux medians are unpaired.

For split drives use the original archives on F: and separate fresh destinations on Q: for every pass. Use the Windows baseline and the Linux timing wrapper with /mnt/f and /mnt/q. Run Rust/Rattle, Rattle/Rust, Rust/Rattle. Wait explicitly for the Windows test executable and require exit code zero and the expected total. Two prior launch attempts yielded no timed result before the harness was corrected.

Each engine verified its own files by SHA-256. An additional inventory checked file count and total size. Phase 4 did not repeat the separate Phase 3 cross-tree hash comparison. Rattle also hashes entire physical archives and skips timestamp restoration. Native timing includes process startup and Rust timing starts inside the test. Compilation, plan preparation, input staging, inventory and cleanup were excluded. Caches were not flushed. These are engine tests with trusted local data. The unproved Rattle build does not perform deployment, UI setup or game launch.
