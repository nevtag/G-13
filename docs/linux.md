# G13 Control unter Linux

Version 0.4.4: native Linux-Anwendung mit der bestehenden egui-Oberfläche.
Das Paket ist für Debian/Ubuntu auf **amd64** bestimmt (kein ARM/Raspberry Pi).
Vorgesehen für Debian 12 oder neuer bzw. Ubuntu 22.04 oder neuer mit grafischer
Benutzersitzung. Der Cross-Build verwendet die glibc-2.31-Basis.
Kompilierung und Paketstruktur wurden geprüft; Installation, Oberfläche und G13
wurden hier **nicht unter Linux ausgeführt**. Der Benutzer übernimmt diese Tests.

## Installation

Im Ordner mit dem Paket:

```sh
sudo apt install ./g13-control_0.4.4-1_amd64.deb
```

`apt` installiert auch die benötigten Bibliotheken. Mit `dpkg` geht es ebenfalls:

```sh
sudo dpkg -i g13-control_0.4.4-1_amd64.deb
sudo apt --fix-broken install
```

Danach ab- und wieder anmelden und die G13 neu anschließen. Im Anwendungsmenü
**G13 Control** starten oder `g13-driver` im Terminal ausführen. Das Programm
als normalen Benutzer starten, nicht mit sudo. Im Programm **Aktiv** auswählen,
damit die Tastenbelegungen ausgegeben werden; neue Profile starten im Testmodus.

Das Paket installiert Regeln für die USB-G13 (046d:c21c) und `/dev/uinput`.
Zugriff erhält die aktive lokale Benutzersitzung über udev/logind (`uaccess`).
Es werden keine allgemeinen Leserechte für andere Tastaturen und keine
weltweit beschreibbaren Gerätenodes eingerichtet. `uinput` wird geladen und
für spätere Systemstarts vorgemerkt. Der vorhandene Kernel-HID-Treiber wird
beim Öffnen der G13 über libusb vorübergehend abgetrennt und anschließend
wieder freigegeben. Es ist kein Logitech-/WinUSB-/Zadig-Treiber erforderlich.

## Profile und Einstellungen

- Daten: `$XDG_DATA_HOME/g13-control`, normalerweise `~/.local/share/g13-control`.
- Sprache: **Einstellungen → Sprache / Settings → Language**, Deutsch oder English. Die Auswahl wirkt sofort und bleibt nach Neustart erhalten.
- Arbeitsverzeichnis, Sprache und Tastaturlayout: `$XDG_CONFIG_HOME/g13-control/settings.toml`,
  normalerweise `~/.config/g13-control/settings.toml`.
- Autostart: in **Einstellungen → Bei der Anmeldung automatisch starten**.
  Die Anwendung legt dafür eine persönliche Autostart-Desktopdatei an.
- Unter Linux bleibt das minimierte Fenster in der Taskleiste. Schließen beendet
  die Anwendung. Ein Windows-Tray-Menü ist in dieser Linux-Ausgabe nicht enthalten.
- Updates erfolgen über ein neues `.deb`; vorhandene Profile bleiben erhalten,
  auch beim Entfernen des Pakets. Autostart vor dem Entfernen in den Einstellungen
  ausschalten, falls er aktiviert wurde.

### Windows-Belegungen übernehmen

Den gesamten vorhandenen Datenordner mit `config.toml` und `profiles/` von Windows
in einen beschreibbaren Linux-Ordner kopieren. In dessen `config.toml` muss
`profiles_dir = "profiles"` stehen, falls bisher ein Windows-Laufwerkspfad verwendet
wurde. In G13 Control unter **Einstellungen → Arbeitsverzeichnis** diesen Ordner
auswählen, speichern und das Programm neu starten. TOML-Profile, Makros und
Doppelklick-Einstellungen werden ohne erneutes Eingeben übernommen.

Alternativ lassen sich Logitech-XML-Profile in `logitech-profiles/` unter dem
gewählten Arbeitsverzeichnis ablegen und über **G13 auslesen** importieren.
Linux hat keinen eigenen lokalen Logitech-Gaming-Software-Profilordner.

## Funktionen und Unterschiede

- Tasten, Joystick, programmierbare M-Tasten, Profile, Makros, Doppelklick,
  gehaltene Tastenkombinationen, RGB-Beleuchtung und LCD verwenden denselben
  Programmcode wie Windows. Die Linux-Tastenausgabe erfolgt über eine virtuelle
  uinput-Tastatur und benötigt keine X11-Injection-API.
- Unter **Einstellungen** das Tastaturlayout **Deutsch (QWERTZ)** oder **US (QWERTY)**
  passend zur Linux-Sitzung wählen und neu starten. Die erste Vorgabe richtet sich
  nach der Systemsprache. Dadurch werden insbesondere Y/Z korrekt zugeordnet.
  Weitere Layouts sind noch nicht als Auswahl implementiert.
- Die Tastenkombinationsaufnahme über die Linux-Oberfläche setzt Modifier zunächst
  auf die linke Seite. Über **Links/Rechts** lässt sich beispielsweise RShift oder
  RStrg wählen; die Texteingabe `rshift+w` ist ebenfalls möglich. Die Ausgabe
  unterscheidet linke und rechte Modifier vollständig.
- Uhr und CPU/RAM lesen Linux-Systemdaten. Temperaturen stammen aus `/sys/class/hwmon`;
  welche Sensoren verfügbar sind, bestimmt der jeweilige Linux-Treiber. Die ersten
  vier Werte erscheinen auf dem LCD; CPU/GPU-Sensoren werden bevorzugt.
- Medieninformationen verwenden MPRIS über `playerctl` (vom Paket empfohlen).
  Falls es fehlt: `sudo apt install playerctl`.
- **Display-Taste** schaltet zwischen CPU/RAM und Temperaturseite um.
- Es gibt keinen automatischen Windows-EXE-Updater in der Linux-Version.

## Paket selbst bauen

Rust stable installieren, dann unter Debian/Ubuntu:

```sh
sudo apt install build-essential pkg-config libusb-1.0-0-dev libudev-dev \
  libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxi-dev libxrandr-dev \
  libegl1-mesa-dev libgl1-mesa-dev python3 dpkg-dev
sh packaging/build-deb.sh
```

Das Skript baut mit Cargo und erzeugt das Paket mit `dpkg-deb`. Es installiert oder
startet die Anwendung nicht. Auf Windows lässt sich alternativ mit
`cargo-zigbuild 0.24.1`, `Zig 0.14.1`, dem Rust-Target
`x86_64-unknown-linux-gnu` und Node.js bauen:

```bat
rustup target add x86_64-unknown-linux-gnu
packaging\build-linux-windows.cmd
```

`cargo-zigbuild.exe`, `zig.exe` und `node.exe` müssen im PATH liegen. Das unabhängige
Node-Paketskript schreibt das Debian-2.0-Format mit root-Eigentümer, passenden
Dateirechten und SHA256-Prüfsumme. Beide Paketwege verwenden dieselbe Dateiliste
in `packaging/linux/files.json`. Persönliche Profile werden nie ins Installationspaket
aufgenommen; es enthält nur saubere Standardprofile.

Technische Grundlagen: [Linux uinput](https://docs.kernel.org/input/uinput.html),
[evdev](https://docs.rs/evdev/0.13.2/evdev/uinput/struct.VirtualDevice.html),
[udev](https://www.freedesktop.org/software/systemd/man/latest/udev.html),
[Linux hwmon](https://docs.kernel.org/hwmon/sysfs-interface.html),
[Debian-Pakete](https://www.debian.org/doc/debian-policy/ch-binary.html),
[cargo-zigbuild](https://github.com/rust-cross/cargo-zigbuild).
