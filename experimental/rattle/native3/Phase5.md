# Phase 5 Windows drive benchmarks and integrity investigation

Keep Windows Rust v2.7.0 for deployment. Phase 5 stopped on an incorrect reconstructed file in one of four full attempts. It detected the error and never reported success for that tree. The cause remains unresolved.

## Split-drive results

| Engine | First | Second | Third | Fresh retry | Median of completed runs |
| --- | ---: | ---: | ---: | ---: | ---: |
| Windows Rust v2.7.0 | 714.091 s | 789.808 s | 727.299 s | — | 727.299 s |
| Phase 5 under WSL 2 | 989.992 s | 990.953 s | Aborted | 895.377 s | 989.992 s |

The Phase 5 completed-run median was 36.1% longer than Rust and 16.6% shorter than the [Phase 4](Phase4.md) historical median of 1,187.213 s. The latter was a separate session. These differences include filesystem, concurrency and cache effects. The aborted attempt and forensic audit are excluded from elapsed medians. Only two original pairs completed successfully. See [attempt order](phase5.csv).

The [baseline and build instructions](README.md) apply. Each engine processed the same 19 private archives on F: into fresh NTFS directories on Q:. Rattle used the WSL mounts with six archive workers and parallel readback. Windows Rust used two archive workers with internal parallelism. Each completed pass verified files by SHA-256 and the harness independently checked 206,628 files totaling 168,197,723,829 bytes. The retry used the unchanged Phase 5 binary. Caches were not flushed. Timing excludes setup, plan creation, inventory and cleanup. As in Phase 4, Rattle includes process startup and physical archive hashing, while Rust restores timestamps. This compares extraction and verification only.

## Changes

The worker remembers each parent directory it created or checked within an archive. The plans indicate 91,044 parent transitions but only 7,233 distinct file parents across archive roots. Groups with multiple copies now reuse up to 4 MiB of reconstructed data. This covers an additional 22,029 duplicate outputs. Single files retain the 256 KiB buffering threshold. Larger duplicates stream from the first file. Every output still closes and reopens for verification.

Diagnostics identify the archive and compressed offset for frame failures, include actual and expected digests, and check readback length. A failed readback triggers a second diagnostic read with a fresh handle and digest context. The first failure is always fatal.

## Evidence and limits

- The earlier Phase 4 log lacked the failing stage. Its cause cannot be inferred from this new incident.
- The third Phase 5 attempt failed during reconstruction of a 680,808,222-byte file in TTW.wsg. The file on disk matched the digest computed on the reconstructed bytes before readback. Both earlier independent reference trees matched the plan. Byte comparison with the Rust reference found a single change at zero-based file offset 364,388,749, from 0xC1 to 0x41.
- All other 86,270 outputs present matched their references over the bytes written, including five interrupted prefixes. The compressed frame passed its integrity check. The source frame also passed an independent reread. This narrows the observed fault to the data available at reconstruction time. It does not identify a hardware, runtime or decoder cause. Windows System logs showed no warning or error in the checked failure windows.
- Replaying standard frame 947 against the corresponding 16 MiB reference slice succeeded 380 times per build on Phase 4 and Phase 5. The separate replay script below also passed a 19-copy smoke test. This isolates one frame and does not recreate all conditions of the full workload.
- Synthetic stress passed ten iterations per build, each with 10,117 independently checked files, including duplicate copies and frame, cache and batch boundaries. The Phase 4 control used its diagnostic build. Phase 5 fixtures rejected corrupted frames, reconstructed content, an incorrect archive digest and a post-close file change.

## Repeat diagnostics

Use trusted local files, Python 3.11 or later and a private temporary directory. Run from native3 after building. For the recorded frame, REFERENCE is the independently verified OldWorldBlues - Main.bsa file from the TTW archive. The final number gives its starting offset in the decoded archive.

~~~sh
ulimit -c 0
python3 fixtures.py ./wsg-native --readback
python3 stress.py ./wsg-native 10
python3 replay.py ./wsg-native "$BASE/TTW.wsg" "$PLANS/TTW.wsg.plan" 947 "$REFERENCE" 15973872303
~~~

The optional readback test depends on timing and reports a missed test window if it cannot modify the closed file before verification. Preserve diagnostics and use a fresh destination after any failure. A passing retry does not clear the original error. The next useful comparison is repeated full extraction on a second machine with the same verified inputs and independent memory diagnostics.
