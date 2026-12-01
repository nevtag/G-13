# Windows Setup

Build locally with `packaging\build-setup.cmd`. The build uses the GNU Rust
toolchain and Inno Setup 6.6+ or 7. Set `G13_ISCC` to the full path to `ISCC.exe`
if the compiler is not found in the script's standard locations. The current
local compiler is Inno Setup 7.1.1 x64. Output is `dist/G-13-control-<version>-setup.exe`.

The build script also uses Node.js to copy the Windows executable to
`dist/windows/g13-driver.exe` and write `dist/G-13-control-<version>-setup.exe.sha256` and
`dist/build-info.json`. These files record the version and hashes of the release artifacts.

The German wizard follows Windows light/dark settings and installs the current
user's application under `%LOCALAPPDATA%\Programs\g13-driver` by default.
The Desktop shortcut is optional; the Start-menu shortcut is always installed.
Both start the EXE directly and use the G13 device icon.

The wizard explicitly offers **G13 Control bei der Windows-Anmeldung automatisch
starten**. Its initial state follows the existing application Run entry, or is
off for a new installation. Setup writes the same `g13-driver` value under
`HKCU\Software\Microsoft\Windows\CurrentVersion\Run` as the application's own
autostart setting, pointing to the installed EXE with `--minimized`. Clearing the
checkbox removes that entry. Uninstall removes it only if it still points to
the EXE being uninstalled.

Setup preserves the working directory stored in `HKCU\Software\G13Control`.
New installations receive `packaging/defaults` under
`%LOCALAPPDATA%\G13Control\Data`. Existing config/profile data is neither copied
over nor reset. The data and its directory setting remain after uninstall.
Defaults are bundled separately from the developer's live profiles.

Install newer releases by running Setup. Version 0.4.4 removes the in-app
updater and clears its former UpdateDirectory registry value during installation.

Close G13 Control through its tray menu before installation or uninstall; the
installer checks the application's single-instance mutex. The generated setup
and EXE are currently unsigned. No device drivers are installed by Setup.

The existing release workflow may also invoke `ISCC /DAppVersion=<version>
packaging/g13-driver.iss` directly; that keeps its versioned installer filename
in the repository root.

## Sprache

Unter **Einstellungen → Sprache / Settings → Language** Deutsch oder English wählen. Die Auswahl gilt sofort und wird im Benutzerkonto unter `HKCU\Software\G13Control`, Wert `Language` (`de` / `en`), gespeichert. Ohne gespeicherte Auswahl startet die Oberfläche auf Deutsch.
