# G13 Control

[English](README.md) · [Deutsch](README.de.md)

G13 Control verwaltet Tastenbelegungen, Joystick, Beleuchtung und LCD des Logitech G13 Advanced Gameboard. Es gibt eine Windows-Anwendung für x64 und native Linux-Pakete für Debian/Ubuntu und Arch Linux. Eine macOS-Version ist bisher nicht implementiert.

<a href="G13-de.png"><img src="G13-de.png" alt="G13 Control – deutsche Oberfläche mit Tastenbelegung" width="660"></a>

## Installation

Die fertigen Pakete werden unter [GitHub Releases](https://github.com/nevtag/G-13/releases) veröffentlicht. Der lokale Build-Ordner `dist/` gehört nicht zum Quellcode-Repository.

| System | Paket | Installation |
| --- | --- | --- |
| Windows 10 ab Version 1809 oder Windows 11, x64 | [Windows-Installer](https://github.com/nevtag/G-13/releases) · Version 0.4.4 | Eine laufende Instanz über das G13-Symbol im Infobereich beenden. `G-13-control-0.4.4-setup.exe` starten und bei Bedarf Desktop-Verknüpfung und Autostart auswählen. |
| Debian/Ubuntu, amd64 | [Debian-Paket 0.4.4-1](https://github.com/nevtag/G-13/releases) | Im Paketordner `sudo apt install ./g13-control_0.4.4-1_amd64.deb` ausführen. |
| Arch Linux, x86_64 | [Arch-Paket 0.4.4-1](https://github.com/nevtag/G-13/releases) | Im Paketordner `sudo pacman -U ./g13-control-0.4.4-1-x86_64.pkg.tar.zst` ausführen. |

Das Windows-Setup installiert für den angemeldeten Benutzer. Die Linux-Pakete enthalten die udev-Regeln für das G13 und die virtuelle Tastatur. [Windows-Setup](docs/windows-setup.md) · [Debian/Ubuntu](docs/linux.md) · [Arch Linux](docs/arch-linux.md)

## Sprache

Unter **Einstellungen → Sprache** zwischen **Deutsch** und **English** wählen. Die Auswahl gilt sofort für die Oberfläche und die eingebauten LCD-Anzeigen und wird pro Benutzer gespeichert. Standard ist Deutsch. Profilnamen, Tastenbelegungen und das separat wählbare Linux-Tastaturlayout werden dadurch nicht verändert. Unter Englisch heißt die Auswahl **Settings → Language**.

## Tasten belegen

1. G13 anschließen und **G13 Control** starten. Im **Testmodus** zeigt der Tastentest die Eingaben. **Aktiv** schaltet die Tastenausgabe ein.
2. Unter **Spielprofile** eine Belegung anlegen oder auswählen. Unter **G13 auslesen** lassen sich vorhandene Belegungen aus Logitech-Profilen übernehmen.
3. Unter **Tastenbelegung** eine Taste oder Joystick-Richtung anklicken. Einzelne Tasten, Kombinationen wie `LShift + W` und Makros mit Pausen in Millisekunden lassen sich zuweisen. Ein Makro kann einmal oder als Schleife während des Haltens laufen. Für einen Doppelklick lassen sich Aktion und Zeitfenster separat festlegen.
4. **Belegung speichern** wählen. Mehrere gleichzeitig gehaltene G13-Tasten bleiben bis zum jeweiligen Loslassen aktiv. Auch M1, M2, M3 und MR lassen sich belegen. [Tastenaktionen](docs/key-actions.md)

## Spielprofile und LCD

Unter **Spielprofile** bei der gewünschten Belegung **Mit Spiel verknüpfen …** wählen und die ausführbare Datei des Spiels öffnen. Für Steam-Spiele wählst Du die EXE des eigentlichen Spiels. Bei PUBG heißt sie `TslGame.exe`. Auf dem G13 erscheint der im Profil mit **Umbenennen / Rename** vergebene Name.

Unter Windows und X11 aktiviert das Vordergrundspiel seine Belegung. Beim Wechsel auf den Desktop gilt wieder die Standardbelegung des gewählten M-Platzes. Unter Wayland ist die Auswahl am G13 möglich.

| Displaytaste | Funktion |
| --- | --- |
| Linke runde Taste | Profilliste öffnen. Aus der Liste zur nächsten Anzeigeseite blättern. |
| Erste und zweite Taste unter dem Display | Vorherige oder nächste Belegung auswählen. |
| Dritte Taste | Belegung für diese Sitzung verriegeln. Erneutes Drücken öffnet das Schloss und übernimmt die aktuelle automatische Auswahl. |
| Vierte Taste | Zur vorherigen Anzeige zurückkehren. |

Unter **Display** stehen unter anderem Uhr, CPU-/RAM-Auslastung, Temperaturen, Countdown, Stoppuhr und Medienanzeige zur Wahl. Unter **Beleuchtung** lassen sich Farbe und Helligkeit einstellen. [LCD-Anzeigen](docs/lcd-applets.md)

## Updates

**Windows.** Eine neuere Version durch Ausführen des jeweiligen `G-13-control-<Version>-setup.exe` installieren. Die laufende Anwendung vorher über das G13-Symbol im Infobereich beenden.

**Linux.** Eine neuere Version mit dem Paketmanager der Distribution installieren.

## Daten und Quellcode

Das Arbeitsverzeichnis enthält `config.toml` und den eingestellten Profilordner. Es lässt sich unter **Einstellungen** ändern. Bei einer frischen Windows-Installation liegt es unter `%LOCALAPPDATA%\G13Control\Data`, unter Linux standardmäßig unter `~/.local/share/g13-control`. Saubere Installationsprofile liegen im Projekt unter `packaging/defaults/`. [Konfiguration](docs/configuration.md)

- Windows mit Rust GNU, MinGW-w64, Inno Setup und Node.js bauen. `packaging\build-setup.cmd` erstellt Setup, Programmdatei, Prüfsummen und Buildinformationen unter `dist/`.
- Debian/Ubuntu mit `sh packaging/build-deb.sh` bauen. Unter Arch in `packaging/arch` den Befehl `makepkg -s` ausführen.
- Der Programmcode basiert auf [cavefish-dev/g13-driver](https://github.com/cavefish-dev/g13-driver) und steht unter [GPL-3.0-or-later](LICENSE). Die Herkunft der eingebetteten Logitech-Grafiken ist [gesondert dokumentiert](assets/logitech-g13/README.md).

Die Konfiguration und Profile im Repository sind freigegebene Beispiele aus der Entwicklung, einschließlich einer PUBG-Zuordnung. Lokale Spielpfade müssen angepasst werden. Installationspakete verwenden die getrennten Standardprofile; das portable ZIP enthält die Beispielkonfiguration. Der optionale Online-Profilkatalog wird weiterhin vom Basisprojekt `cavefish-dev/g13-driver` geladen; dies ist keine Updatequelle für die Anwendung.

Hinweise zur Veröffentlichung der Pakete stehen in [Publishing](docs/publishing.md).
