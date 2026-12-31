@echo off
setlocal
pushd "%~dp0" || exit /b 1
rustc.exe --edition 2021 -C target-feature=+crt-static -C opt-level=1 monitor.rs -o wsg-progress.exe
set "result=%errorlevel%"
popd
exit /b %result%
