# G13 Control unter Arch Linux

Das Paket `g13-control-0.4.4-1-x86_64.pkg.tar.zst` enthält G13 Control für eine
grafische X11- oder Wayland-Sitzung unter Arch Linux auf x86_64. Es verwendet
dieselbe Programmdatei wie Debian-Paket 0.4.4-1 auf dem NAS. Archiv, Dateirechte
und Architektur wurden geprüft. Der Praxistest unter Arch steht aus.

Im Ordner mit dem Paket ausführen:

```sh
sha256sum -c g13-control-0.4.4-1-x86_64.pkg.tar.zst.sha256
sudo pacman -U ./g13-control-0.4.4-1-x86_64.pkg.tar.zst
```

Das Paket ist lokal gebaut und unsigniert. Nach der Installation **G13 Control**
aus dem Anwendungsmenü starten. Falls der Gerätezugriff fehlt, ab- und wieder
anmelden und die G13 neu anschließen. Die USB- und uinput-Regeln sind im Paket
enthalten. Für Tastenausgabe im Programm **Aktiv** auswählen.

Autostart lässt sich in den Einstellungen einschalten. Für die Medienanzeige
ist `playerctl` verfügbar. Für Dateiauswahldialoge gegebenenfalls ein zur
Desktopumgebung passendes XDG-Desktopportal installieren. Informationen zu
Datenordnern und zur Übernahme von Profilen stehen in der [Linux-Anleitung](linux.md).

## Paket aus Quellcode neu bauen

`base-devel` installieren und aus einem beschreibbaren Projektordner unter
Arch als normaler Benutzer ausführen:

```sh
cd packaging/arch
makepkg -s
```

`makepkg` liest das lokale `PKGBUILD` und schreibt das Paket mit der in der
Arch-Installation konfigurierten Komprimierung. Der Build braucht die
freigegebene Projektstruktur mit `Cargo.toml`, `src/`, `assets/` und `packaging/`.
Für ein Update die Anwendung schließen und das neue Paket mit `pacman -U`
installieren. Die persönlichen Profile liegen im Benutzerordner.

Offizielle Referenzen: [PKGBUILD](https://man.archlinux.org/man/PKGBUILD.5.en),
[makepkg](https://man.archlinux.org/man/makepkg.8.en),
[pacman](https://man.archlinux.org/man/pacman.8.en).
