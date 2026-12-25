# TTW WSG 2.6.0 development notes

Use the existing private archive set with the matching Index directory. Finish interrupted older jobs with their original installer.

## Installation and verification

- With verification enabled, read back TTW while extracting mods only when Windows confirms an independent game disk and memory allows it. Quiet and fixed single-worker runs defer it. The archive and game on the same HDD still share a read head. Auto skips fresh staging in that case.
- Adapt frame batches, write queues and worker limits to available RAM. After a throughput drop, wait two batches before increasing concurrency. Reuse directory lookups and verify independent game and MO2 trees concurrently during audits.
- Retain validated index data in memory through publication and write small checkpoint markers. Flush queued writes periodically. Resume checks existing files against trusted hashes and can reread compressed frames. A marker never supplies the expected hashes.
- Retry sharing and lock violations with bounded backoff. Remove only the known incomplete TTW cache inside a locked, matching staging tree. Preserve unknown folders, user data and backups. Recheck space on resume. Reject nested game and MO2 destinations.
- Check relocated plugin configuration before publishing. Create the profile saves directory. Health check also validates saved mod lists, mod path roots and FOMOD download paths.

## Display and reporting

- Add windowed sizes derived from the display aspect ratio and work area. Use flexible artwork width and compact spacing. Verified installs show archive-level extraction counts and per-file readback progress. Setup I/O includes cached operations.
- JSON summaries accompany local logs for installation, health checks and audits. Historical ETA uses matching successful fresh 2.6 runs. Earlier versions do not populate this history.

## Validation

Run Build.cmd and the archive recovery test in [the benchmark guide](Benchmark-250.md). Test v2.5.0 and v2.6.0 in alternating order on identical hardware, using separate fresh destinations. Record actual cache decisions, memory and elapsed time. Keep readback enabled. Run Verify files after each install. Check interruption and resume, lock recovery, repair, shortcut creation and profile isolation in disposable copies. Test independent game drives separately. Do not infer performance gains from the scheduler alone.
