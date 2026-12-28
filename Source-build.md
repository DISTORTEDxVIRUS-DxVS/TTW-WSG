# TTW WSG 2.8.0

Extract the entire ZIP to a writable folder. Double-click Build.cmd to test and build TTW-WSG.exe next to Index. Ensure Cargo is on PATH. For a manual build use the following instructions. Use Windows x64, Rust stable MSVC, Visual Studio C++ build tools and Windows SDK with rc.exe. Open PowerShell in an x64 Developer Shell at the extracted project root. Cargo needs internet for missing dependencies on the first build. The installer runs offline.

~~~powershell
$env:RUSTFLAGS='-C target-feature=+crt-static'
cargo test --locked --release --target x86_64-pc-windows-msvc
cargo build --locked --release --target x86_64-pc-windows-msvc
Copy-Item target\x86_64-pc-windows-msvc\release\ttw-wsg.exe .\TTW-WSG.exe
~~~

Leave Index beside TTW-WSG.exe. See Readme.txt for deployment. No game archives, user saves, Cargo cache or compiler binaries are in this ZIP.

The optional repacker uses the exact original 2.3.0 archive set. Run from the project root with empty raw and alt folders and ample disk space (allow 180 GiB). Change the example path below.

~~~powershell
cargo test --locked --release --manifest-path pack\Cargo.toml
cargo build --locked --release --manifest-path pack\Cargo.toml
New-Item -Type Directory raw,alt
$original='D:\Archives\TTW WSG v2.3.0'
.\pack\target\release\wsg-pack.exe scan $original
.\pack\target\release\wsg-pack.exe pack $original
~~~

Check each exit code before continuing. To adopt regenerated packages, adjust $old in maps.ps1 to the original folder, run .\maps.ps1 -Optimized in PowerShell 7 and rebuild the installer. Keep the regenerated Index and matching alt\*.wsg together with that build. No regeneration is needed to use the supplied release.



## SALVO 2

The source includes matching indexes and hashes. Keep WSG280.wsg beside Setup. Dual-profile installs also require SALVO280.wsg and the original SALVO2.wsg from v2.7.0. See [the packaging and validation notes](docs/Development-280.md).
