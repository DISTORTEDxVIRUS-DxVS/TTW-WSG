# Phase 6 on Windows drives

All six full runs passed. The earlier single-bit error remains unexplained. Keep this hybrid path experimental.

## Results

| Engine | Pair 1 | Pair 2 | Pair 3 | Median |
| --- | ---: | ---: | ---: | ---: |
| Windows Rust v2.7.0 | 661.520 s | 1,566.069 s | 1,743.304 s | 1,566.069 s |
| WSL Rattle with Windows verification | 812.435 s | 1,134.170 s | 1,529.619 s | 1,134.170 s |

The hybrid median was 27.6% lower than Rust in this session. Rust won the first pair and had the fastest individual run. Both engines slowed over time. The hybrid median was 14.6% longer than the historical [Phase 5](Phase5.md) median. These measurements cannot isolate the speed benefit of moving readback to Windows.

We used the [Rust baseline](README.md) and the same F: archives and fresh Q: destinations for both engines. The [order](phase6.csv) was Rust/Rattle, Rattle/Rust, Rust/Rattle. Caches were not flushed. The Windows wrapper timed setup, launching WSL, native extraction and Windows verification. Rust timing began inside the baseline. Compilation, offline preparation of plans and decoded hashes, final inventory and cleanup were excluded. Rattle checks compressed frames and entire physical archives and skips timestamps. Each completed pass verified file content and a separate inventory confirmed 206,628 files and 168,197,723,829 bytes. These are engine trials, not installer UI tests.

During the third Rust run, a sample showed 0% idle time on Q: at about 84 MB/s of writes. The Rust test led process writes. Three post-test samples showed 99–100% idle with no outstanding requests. This supports a storage bottleneck during that sample. Temperature telemetry was unavailable. The measurements do not distinguish cache exhaustion, temperature limits or other causes.

## Integrity investigation

The [Phase 5 sample](Phase5.md) still differed by one bit at offset 364,388,749. A separate Python reader checked the compressed bytes, reassembled groups and verified their digests against the private plans. It uses the same system libzstd as Rattle. Its decoded TTW frame 947 matched the verified Rust reference. All 19 archives and 11,526 frames passed offline preparation.

With the optional sidecars, Rattle checks each frame immediately after decoding or expansion, before copying the bytes into any output. On disagreement it rechecks the compressed buffer and hashes the decoded buffer again for diagnostics, then stops. Reconstruction and post-close checks remain mandatory. A future failure can therefore be localized more precisely. Sidecars must be kept with the matching trusted plans. They cannot authenticate their own origin.

Four bounded WSL memory spot checks each allocated sixteen 64 MiB buffers and checked each digest sixteen times. All passed. This does not rule out transient memory, runtime or hardware problems. We did not reproduce the original fault or establish a root cause. A repeat on a second system and offline memory diagnostics would provide additional evidence.

## Windows readback

Rattle still decodes, reconstructs, hashes and writes files. It announces cumulative counts for closed files in plan order. Four Windows .NET readers use the same plans to open each output locally and verify length and SHA-256. This avoids carrying the full 156.65 GiB readback stream through WSL. The queue holds at most 32 batches. A batch ends at 128 files or after reaching 64 MiB. One large file may exceed that threshold.

Only the wrapper reports verified completion. The worker's PENDING line alone cannot authorize use or cleanup. The wrapper requires a successful process exit, complete per-archive counts and all reader tasks to pass. A second read on mismatch provides diagnostics only. Use private directories, trusted matching inputs, unique destinations and no concurrent writers or links. Do not deploy partial output.

## Reproduction

Build as in [the native README](README.md). Python 3.11+, Linux libzstd and Windows PowerShell Core 7.4+ are required for this path. In Linux, use absolute paths for the two archive directories, plans and a new hashes directory. The optional standalone invocation keeps readback in Linux.

~~~sh
ulimit -c 0
python3 frame_hashes.py "$PLANS" "$BASE" "$SALVO" "$HASHES"
python3 fixtures.py ./wsg-native --readback
python3 stress.py ./wsg-native 10
./wsg-native "$PLANS" "$BASE" "$SALVO" "$NEW" "$HASHES"
~~~

On Windows use the same plan files, absolute local drive paths and a separate unused destination. The wrapper uses the standard /mnt drive mapping. Supply the WSL distribution and Linux user if they differ from the defaults.

~~~powershell
./RunWindows.ps1 -Plans $plans -Base $base -Salvo $salvo -Destination $new -LinuxBinary $binary -LinuxHashes $hashes
~~~

For a small integration test use `python3 fixtures.py --emit "$FIXTURE"` on a fresh Windows-mounted directory from Linux. Use that directory for all input arguments including hashes, with the Linux path for LinuxHashes. Run the wrapper with a new output path, then run `./TestWindows.ps1 -Fixture $fixture` on Windows. This creates synthetic test files. The two 577-file integrations passed. Negative tests rejected wrong decoded hashes, modified files, missing results, skipped counts and duplicate completion. Standalone stress passed ten runs of 10,117 independently checked files each.
