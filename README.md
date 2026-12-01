# G13 Control

[English](README.md) · [Deutsch](README.de.md)

G13 Control manages key bindings, the joystick, lighting and LCD of the Logitech G13 Advanced Gameboard. It provides a Windows x64 application and native Linux packages for Debian/Ubuntu and Arch Linux. A macOS version has not been implemented.

<a href="G13-en.png"><img src="G13-en.png" alt="G13 Control – English interface with key bindings" width="660"></a>

## Installation

Packages are published through [GitHub Releases](https://github.com/nevtag/G-13/releases). The local `dist/` build directory is not included in the source repository. If no releases are listed yet, the packages have not been uploaded; use the build instructions below.

| System | Package | Installation |
| --- | --- | --- |
| Windows 10 version 1809 or later, or Windows 11, x64 | [Windows installer](https://github.com/nevtag/G-13/releases) · Version 0.4.4 | Exit any running instance using the G13 system tray icon. Run `Setup.exe` or `g13-driver-v0.4.4-setup.exe`, and optionally enable a desktop shortcut and startup at login. |
| Debian/Ubuntu, amd64 | [Debian package 0.4.4-1](https://github.com/nevtag/G-13/releases) | Run `sudo apt install ./g13-control_0.4.4-1_amd64.deb` in the package directory. |
| Arch Linux, x86_64 | [Arch package 0.4.4-1](https://github.com/nevtag/G-13/releases) | Run `sudo pacman -U ./g13-control-0.4.4-1-x86_64.pkg.tar.zst` in the package directory. |

The Windows installer installs for the current user. Linux packages include udev rules for the G13 and the virtual keyboard. See [Windows setup](docs/windows-setup.md), [Debian/Ubuntu](docs/linux.md) and [Arch Linux](docs/arch-linux.md).

## Language

Select **Deutsch** or **English** under **Settings → Language** (**Einstellungen → Sprache** in German). The selection immediately applies to the interface and built-in LCD views and is saved per user. German is the default. Profile names, key bindings and the separately selectable Linux keyboard layout are not changed.

## Assigning keys

German UI labels are included below for reference. Some linked documentation is also in German.

1. Connect the G13 and launch **G13 Control**. **Test mode (Testmodus)** displays input in the key tester. **Active (Aktiv)** enables keyboard output.
2. Create or select a layout under **Game profiles (Spielprofile)**. **Read G13 (G13 auslesen)** lets you import existing bindings from Logitech profiles.
3. Under **Key bindings (Tastenbelegung)**, click a key or joystick direction. Assign individual keys, combinations such as `LShift + W`, or macros with delays in milliseconds. A macro can run once or repeat while held. Double-click actions and their timing window can be configured separately.
4. Choose **Save bindings (Belegung speichern)**. Multiple G13 keys held simultaneously remain active until each key is released. M1, M2, M3 and MR can also be assigned. See [Key actions](docs/key-actions.md).

## Game profiles and LCD

Under **Game profiles (Spielprofile)**, choose **Link to game (Mit Spiel verknüpfen …)** for the desired layout and select the game's executable. For Steam games, select the actual game EXE; for PUBG, this is `TslGame.exe`. The G13 displays the name assigned to the profile using **Rename**.

On Windows and X11, the foreground game activates its associated layout. Returning to the desktop restores the default layout of the selected M slot. On Wayland, profiles can be selected on the G13 itself.

| Display button | Function |
| --- | --- |
| Left round button | Open the profile list. From the list, advance to the next display page. |
| First and second buttons below the display | Select the previous or next layout. |
| Third button | Lock the layout for the current session. Press again to unlock it and apply the current automatic selection. |
| Fourth button | Return to the previous display. |

Under **Display**, available views include a clock, CPU/RAM usage, temperatures, a countdown, a stopwatch and media information. **Lighting (Beleuchtung)** controls color and brightness. See [LCD views](docs/lcd-applets.md).

## Updates

**Windows:** Install a newer version by running its installer. First exit the application using the G13 system tray icon.

**Linux:** Install a newer version using your distribution's package manager.

There is no built-in application updater.

## Data and source code

The working directory contains `config.toml` and the configured profiles directory. You can change it under **Settings (Einstellungen)**. A fresh Windows installation uses `%LOCALAPPDATA%\G13Control\Data`; Linux defaults to `~/.local/share/g13-control`. Clean installation profiles are stored in `packaging/defaults/`. See [Configuration](docs/configuration.md).

- Build for Windows using Rust GNU, MinGW-w64, Inno Setup and Node.js. `packaging\build-setup.cmd` creates the installer, executable, checksums and build information under `dist/`.
- Build for Debian/Ubuntu with `sh packaging/build-deb.sh`. On Arch Linux, run `makepkg -s` in `packaging/arch`.
- The source code is based on [cavefish-dev/g13-driver](https://github.com/cavefish-dev/g13-driver) and is licensed under [GPL-3.0-or-later](LICENSE). The origin of the embedded Logitech artwork is [documented separately](assets/logitech-g13/README.md).

The repository's configuration and profiles are approved examples from development, including a PUBG association. Adapt local game paths to your system. Installers use the separate default profiles; the portable ZIP includes the example configuration. The optional online profile catalog is still loaded from the original `cavefish-dev/g13-driver` project; it is not an application update source.

See [Publishing](docs/publishing.md) for package publication instructions.
