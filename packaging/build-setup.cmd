@echo off
setlocal
pushd "%~dp0.."
if errorlevel 1 exit /b 1
if not defined CARGO_TARGET_DIR set "CARGO_TARGET_DIR=%CD%\target"
set "PATH=%USERPROFILE%\.cargo\bin;C:\msys64\mingw64\bin;%ProgramFiles%\Git\cmd;%PATH%"

if defined G13_ISCC goto compiler_found
if exist "%LOCALAPPDATA%\Programs\InnoSetup7\ISCC.exe" set "G13_ISCC=%LOCALAPPDATA%\Programs\InnoSetup7\ISCC.exe"
if defined G13_ISCC goto compiler_found
if exist "%ProgramFiles%\Inno Setup 7\ISCC.exe" set "G13_ISCC=%ProgramFiles%\Inno Setup 7\ISCC.exe"
if defined G13_ISCC goto compiler_found
if exist "%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe" set "G13_ISCC=%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe"
if defined G13_ISCC goto compiler_found
echo Inno Setup fehlt. G13_ISCC auf den Pfad zu ISCC.exe setzen.
exit /b 1

:compiler_found
if not exist "%G13_ISCC%" exit /b 1
set /p G13_VERSION=<version.txt
if not defined G13_VERSION exit /b 1
cargo build --release --locked
if errorlevel 1 goto failed
"%G13_ISCC%" /Qp "/DAppVersion=%G13_VERSION%" "/DAppBinary=%CARGO_TARGET_DIR%\release\g13-driver.exe" "/O%CD%\dist" packaging\g13-driver.iss
if errorlevel 1 exit /b %errorlevel%
node packaging\windows-release.mjs
if errorlevel 1 exit /b %errorlevel%
echo Setup erstellt: %CD%\dist\G-13-control-%G13_VERSION%-setup.exe
popd
exit /b 0

:failed
popd
exit /b 1
