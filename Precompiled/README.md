# TTW WSG Windows x64 downloads

Choose a version below and use **Download raw file** on its ZIP page. Extract each build into a separate folder. No compiler is required. Keep the Index folder next to the executable when supplied.

[Version history](CHANGELOG.md) · [SHA-256 checksums](SHA256.txt)

| Download | Installer | Required private files |
| --- | --- | --- |
| [v2.8.0](TTW-WSG-2.8.0-win64.zip) | TTW-WSG.exe | 18 base archives and WSG280.wsg. SALVO 2 also needs SALVO2.wsg and SALVO280.wsg |
| [v2.7.0](TTW-WSG-2.7.0-win64.zip) | TTW-WSG.exe | 18 base archives. Add SALVO2.wsg for both profiles |
| [v2.6.0](TTW-WSG-2.6.0-win64.zip) | TTW-WSG.exe | 18 base archives from the matching v2.5.0 set |
| [v2.5.0](TTW-WSG-2.5.0-win64.zip) | TTW-WSG.exe | 18 WSG files from one complete v2.4.0 or v2.3.0 set |
| [v2.4.0](TTW-WSG-2.4.0-win64.zip) | TTW-WSG.exe | 18 WSG files from one complete v2.4.0 or v2.3.0 set |
| [v2.3.0](TTW-WSG-2.3.0-win64.zip) | TTW-WSG.exe | 18 v2.3.0 WSG files |
| [v2.2.0](TTW-WSG-2.2.0-win64.zip) | TTW-WSG.exe | 18 v1.2.1 archives including TTW.tar.zst |
| [v2.1.0](TTW-WSG-2.1.0-win64.zip) | TTW-WSG.exe | 18 v1.2.1 archives including TTW.tar.zst |
| [v2.0.1](TTW-WSG-2.0.1-win64.zip) | TTW-WSG.exe | 18 v1.2.1 archives including TTW.tar.zst |
| [v2.0.0](TTW-WSG-2.0.0-win64.zip) | TTW-WSG.exe | 18 v1.2.1 archives including TTW.tar.zst |
| [v1.2.1](TTW-WSG-1.2.1-win64.zip) | Setup.exe | Matching v1.x TTW.tar.zst, check.tar.zst and parts 00–16 |
| [v1.2.0](TTW-WSG-1.2.0-win64.zip) | Setup.exe | Matching v1.x TTW.tar.zst, check.tar.zst and parts 00–16 |
| [v1.1.1](TTW-WSG-1.1.1-win64.zip) | Setup.exe | Matching v1.x TTW.tar.zst, check.tar.zst and parts 00–16 |
| [v1.1](TTW-WSG-1.1-win64.zip) | Setup.exe | Matching v1.x TTW.tar.zst, check.tar.zst and parts 00–16 |
| [Original](TTW-WSG-original-win64.zip) | Setup.exe | Original check.tar.zst and 17 parts, plus a working TTW 3.4 setup |

## Using the new builds

For v2.6.0 through v2.8.0, select the folder containing `TTW.wsg` and `part00.wsg` through `part16.wsg` from the v2.5.0 set. Put any additional archives for your chosen profile beside the matching executable. Keep the supplied indexes with that version. Use new MO2 and game folders for each installation.

In v2.7.0 and v2.8.0, **Original WSG** installs WSG Extras. **SALVO 2** installs both profiles and selects WSG Extras (Salvo 2). Close MO2 before switching profiles in Setup. For v2.8.0, both choices need the new WSG280.wsg supplement.

These downloads include installer software and documentation only. Supply your own licensed games and private data. Older readmes describe the full offline folders. Keep the original payload sets separate and use fresh destinations when comparing versions.

Check a downloaded ZIP in PowerShell with `Get-FileHash .\TTW-WSG-2.8.0-win64.zip -Algorithm SHA256` and compare it with the matching line in SHA256.txt.
