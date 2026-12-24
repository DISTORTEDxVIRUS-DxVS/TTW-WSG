@echo off
setlocal
pushd "%~dp0" || exit /b 1
if not exist "Cargo.toml" goto fail
where cargo.exe || goto fail
if /i "%VSCMD_ARG_TGT_ARCH%"=="x64" goto ready
set "finder=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not exist "%finder%" goto fail
for /f "usebackq tokens=*" %%i in (`"%finder%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "vs=%%i"
if not defined vs goto fail
call "%vs%\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 || goto fail
:ready
where rc.exe || goto fail
set "RUSTFLAGS=-C target-feature=+crt-static"
set "CARGO_TARGET_DIR=%CD%\target"
cargo test --locked --release --target x86_64-pc-windows-msvc || goto fail
cargo build --locked --release --target x86_64-pc-windows-msvc || goto fail
copy /y "target\x86_64-pc-windows-msvc\release\ttw-wsg.exe" "TTW-WSG.exe" || goto fail
echo Built "%CD%\TTW-WSG.exe". Keep Index beside it.
popd
if "%~1"=="" pause
exit /b 0
:fail
echo Build failed. Check Rust MSVC, Visual Studio C++ tools, Windows SDK and the errors above.
popd
if "%~1"=="" pause
exit /b 1
