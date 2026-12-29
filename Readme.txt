TTW WSG 2.8.0   |   Offline setup   |   Windows x64

Keep this private backup with your own licensed games and DLC.
Run TTW-WSG.exe as your normal Windows user. No Rust installation needed.
Keep the Index folder beside TTW-WSG.exe. Keep TTW.wsg and part00.wsg
through part16.wsg together. Select the folder with the complete set
from a matching release such as 2.5.0. Keep previous installers with their own releases.
The source ZIP, evidence and benchmark are optional.
Setup checks indexed compressed frames and restored file contents with
SHA-256 before applying PC-specific configuration changes.
Compression reduces the offline package size only. The installed game
and MO2 require the same space as before.

Keep WSG280.wsg beside Setup for either choice. Original WSG installs
WSG Extras. SALVO 2 adds WSG Extras (Salvo 2) and selects it by default.
For both profiles keep SALVO280.wsg beside Setup. Keep SALVO2.wsg beside
Setup, in the base archive folder or in a sibling TTW WSG v2.7.0 folder.
Use new destinations. Earlier installations retain their own installers.
Choose Windowed for OneTweak borderless mode. Close MO2 before switching
profiles. Select the profile in Setup and use Open MO2 or Shortcut.

1. Install clean English Steam Fallout New Vegas 1.4.0.525 with all DLC
   and packs. Run its launcher once on this PC, save Options, and exit.
   Keep Steam and the game's required runtimes installed.
2. Choose that game folder and the existing archive folder.
3. Choose two new local NTFS paths. Browse adds a suggested folder
   to the parent you select. Edit both paths directly as needed.
   Use short, simple paths without junctions, outside Steam and Setup.
   Allow 95 GiB for original MO2 or 146 GiB with SALVO, plus 25 GiB for the game.
4. Choose display size, window mode and a performance preset.
   Auto adapts to available memory and storage. Quiet reduces parallel
   work. Setup checks for conflicting output paths before extracting
   independent archives in parallel on suitable drives.
   Select Verify after install for an additional read of installed files.
   The graph and finish time are estimates. I/O counts Setup activity.
5. Install / Resume verifies compressed SHA-256 during extraction.
   Only use trusted backup media. The staging folders contain unverified
   data until extraction finishes. Never launch anything from staging.
   Pause and restart with identical folders to resume. Completed parts
   are rechecked against trusted indexes. Partial archives restart. Leave .wsg-stage folders
   and .wsg-lock files alone. Close tools that lock the folders.
6. Start ModOrganizer.exe from the new MO2 directory. Use the bundled
   profile and its configured game entry. Fallout Launcher opens the
   profile launcher via MO2 for graphics changes after installation.

After successful installation Setup removes its extraction checkpoints.
Pause keeps completed checkpoints. Finish older paused jobs using the
same version that started them. The ETA uses recent throughput and, when available, the median of
up to five successful fresh runs with matching drive letters and options.
Setup writes local JSON summaries alongside its logs in
%LOCALAPPDATA%\TTW WSG\Logs. Review them before sharing.

Setup options
Steam detection skips visibly modded installations. Check the chosen
source manually. Hardware details and space estimates help choose paths.
Auto uses disk detection, memory-aware buffers and pipelined extraction.
Smart TTW cache checks drive type, physical separation, free space
and sample read speed. It may skip caching. Allow 16 GiB extra for it.
Verify after install can check finished batches while extraction continues.
Setup retries damaged staged files once and checks them again. A failed
retry stops installation. Estimated progress includes verification.
Use Quiet to serialize archive extraction and verification.
Setup logs are under %LOCALAPPDATA%\TTW WSG\Logs when writable.
Open MO2 starts the installed manager. The optional desktop shortcut
uses Windows PowerShell. Some detection features also use PowerShell.

Maintenance
Close MO2 and the game first. Keep .wsg-maintenance intact. Before each
repair, Setup backs up profile-local saves under profiles\*\saves to
a sibling MO2.backup-<timestamp> folder and verifies the copies.
Global saves are outside this backup. Allow room for saves and originals.
Health checks paths, key files and settings without a full integrity scan.

Repair Mods hashes 202,026 mod files for WSG or 203,839 for both profiles.
It restores missing or changed files and the packaged load-order timestamps.
Extra files remain.
Reset Config restores the installation snapshot of ModOrganizer.ini,
three plugin JSON files and each profile's fallout.ini, falloutprefs.ini, falloutcustom.ini
and settings.ini. These two actions require a 2.8.0 installation.
Both can undo intentional changes. Replaced originals are backed up.

Full Repair checks the 575 TTW Data files and 15 runtime files against
the install manifest. Use the matching 2.8.0 folders and original clean
game. Damaged Data requires TTW.wsg and its index.
Only affected files are replaced. Original damaged files are retained
in a sibling repair folder. Allow up to 25 GiB for recovery.

Quick Repair trusts matching file sizes, creation times and last-write
times in WSG-quick.json. It hashes files with changed metadata and
restores missing or damaged files. If the index is absent, the first
scan hashes all files. Changes that preserve metadata can go undetected.

Verify files reads managed content without performing repairs.
Update mods supports compatible additions and replacements while keeping
the profile and load order. Local conflicts and removals may prevent an
update. Handled commit failures trigger rollback. Keep separate backups
before updating. Power failure can interrupt rollback.
Setup can prune older duplicate save backups beyond the latest five.
Keep independent copies of important saves and customizations.
