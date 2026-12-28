# Phase 7 adaptive disk pacing

The adaptive engine kept the destination drive near saturation less often, but Rust finished faster in all three pairs. Use the unchanged Windows Rust baseline when elapsed time matters. The experimental hybrid option is useful when keeping disk activity lower matters more.

## Controlled comparison

| Engine | Pair 1 | Pair 2 | Pair 3 | Median elapsed | Median share of samples at least 95% busy |
| --- | ---: | ---: | ---: | ---: | ---: |
| Windows Rust v2.7.0 | 661.756 s | 702.766 s | 692.453 s | 692.453 s | 44.76% |
| Phase 7 adaptive | 1,243.587 s | 1,305.296 s | 1,461.142 s | 1,305.296 s | 8.54% |

The median difference was 612.843 seconds. The longest consecutive sequence of high-activity samples in any adaptive run was 13, compared with 197 for Rust. This measures physical disk activity across all processes. No interactive responsiveness measurements were taken. See [per-run data in execution order](phase7.csv).

Each trial used the same 19 archives on F: and a new NTFS directory on Q:. The order was Rust/adaptive, adaptive/Rust, Rust/adaptive. Each run verified SHA-256 content and a separate inventory checked 206,628 files and 168,197,723,829 bytes before cleanup. No mismatch appeared. The earlier [single-bit incident](Phase5.md) remains unexplained.

Wall timing includes starting the engine and completing verification, including the Windows reader tasks. The CSV also includes the engine's own timing. Compilation, offline plans and frame hashes, recovery, inventory and cleanup are excluded. Rust used the [original baseline](README.md) with four Rayon threads and two archive workers. The hybrid engine used six archive workers, the [Phase 6 checks](Phase6.md) and four Windows readers. Caches were not flushed. The two engines differ in more than write pacing. This comparison does not isolate pacing's effect relative to unthrottled Rattle.

## Controller

The Windows monitor records physical drive counters at approximately one-second intervals. Recovery requires at least 300 seconds before each run and 30 consecutive samples with both drives at most 10% busy and destination queue length zero. This provides idle time without assuming the SSD has completely replenished its cache. A gap over three seconds clears the quiet streak. Extended gaps over twelve seconds restart the recovery countdown when telemetry resumes. The default timeout is twenty minutes.

The adaptive write budget starts at 192 MiB/s. Every five samples, the first matching rule uses mean destination activity and queue depth.

| Condition | Change |
| --- | --- |
| Busy ≥95% or queue ≥5 | Multiply by 0.72 and round down |
| Busy ≥85% or queue ≥2 | Subtract 16 MiB/s |
| Busy <65% and queue <1 | Add 16 MiB/s |
| Otherwise | Hold |

Limits range from 48 to 320 MiB/s. A shared monotonic schedule reserves slots across all workers. Each worker charges eight KiB per file plus output bytes, accumulates small charges to 256 KiB and splits large writes into at most two MiB. The rate controls submitted work. Windows caching can produce higher instantaneous physical write rates. The worker falls back to at most 64 MiB/s on the next poll for a missing or invalid signal, or after ten seconds without an advancing heartbeat. Verification remains mandatory.

## Measurement limits

Two recovery attempts stopped when disk telemetry stalled. Both occurred before engine startup and were restarted with a full recovery window. The recovery handler was updated before the last pair to wait for telemetry and restart its timer automatically. Other file copying was observed during a recovery period, and free space changed between trials. We left that activity alone. The final adaptive trial had one 7.596-second sampling gap. Sample percentages exclude unsampled periods. The recovery intervals and pacing reduce sustained load but do not guarantee that the drive never hits 100%.

## Reproduce

Use PowerShell 7.4+ with English Windows physical disk counters, the TTW-Rattle distribution and wsgbuild account. Build the current worker using the [native instructions](README.md) and prepare the trusted [Phase 6 frame hashes](Phase6.md). Run from native3. Use fresh, private, absolute output paths for each invocation. Keep results outside the destination. The script retains output trees for the caller.

~~~powershell
./TestDriveControl.ps1
./MeasureWindows.ps1 -Engine adaptive -Base $base -Salvo $salvo -Plans $plans -Destination $new -Results $results -LinuxBinary $binary -LinuxHashes $hashes
./MeasureWindows.ps1 -Engine rust -Base $base -Salvo $salvo -Destination $other -Results $otherResults -RustTest $testExe
~~~

The Rust executable must be the disposable baseline test build. Each results directory receives disk.csv and a live status file. Capture the command output for elapsed times. Recovery defaults can be adjusted with -RecoverySeconds and -QuietSeconds. Direct RunWindows.ps1 calls without -RateFile preserve the unpaced path.

For Linux-only pacing tests, run `python3 stress.py ./wsg-native 1 48` and repeat with 320, missing and broken. The test checks the shared cap and independently hashes all 10,117 outputs. The measured charged rates were 48.05, 318.70, 64.05 and 64.04 MiB/s respectively. Two standalone stress iterations and two Windows 577-file integrations also passed.
