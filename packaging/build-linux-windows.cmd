@echo off
setlocal
pushd "%~dp0.."
if errorlevel 1 exit /b 1
rem Add portable cargo-zigbuild.exe and Zig 0.14.1 to PATH before calling this.
set "PATH=%USERPROFILE%\.cargo\bin;C:\msys64\mingw64\bin;%ProgramFiles%\Git\cmd;%PATH%"
set LIBUSB_NO_PKG_CONFIG=1
set LIBUDEV_NO_PKG_CONFIG=1
cargo zigbuild --release --locked --target x86_64-unknown-linux-gnu.2.31
if errorlevel 1 goto failed
node packaging\linux\build-deb-cli.mjs
set result=%errorlevel%
popd
exit /b %result%

:failed
popd
exit /b 1
