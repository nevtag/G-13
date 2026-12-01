# G13 Control – Slint-Vorschau

Separate Windows-Oberfläche zum Vergleichen mit der bisherigen Anwendung.
Verwendet die Originalbilder und Menüsymbole aus Logitech Gaming Software sowie
die Windows-Systemfarben und Akzentfarbe. Die Menüleiste zeigt große Symbole;
die Bezeichnungen erscheinen beim Darüberfahren als Tooltip.

## Starten

Im übergeordneten Ordner `FWguard`:

- `build-g13-slint.cmd` erstellt die Anwendung mit dem installierten GNU-Rust-Toolchain.
- `start-g13-slint.cmd` öffnet die Vorschau.
- `test-g13-slint.cmd --quiet` prüft die wiederverwendete Logik und den Entwurfseditor.

## Umfang

Die Vorschau lädt `g13-driver/config.toml` und die dort eingetragenen drei
Belegungssätze. Tasten und Beschriftungen sind anklickbar; Name, Tastenkombination
und Wiederholung können bearbeitet werden. „Entwurf speichern“ schreibt den
ausgewählten Satz nach `slint-ui/drafts/m1.toml`, `m2.toml` oder `m3.toml`.
Beim Start werden die aktiven Profile geladen, nicht diese Entwürfe.

Display-Applets zeigen echte Uhrzeit und Systemwerte in einer lokalen
LCD-Vorschau. Beleuchtungsfarbe und Helligkeit ändern das Gerätebild.
USB-Erkennung liest nur die Anwesenheit der G13. Die Vorschau beansprucht keine
USB-Schnittstelle, sendet keine Tastaturereignisse und schreibt weder Beleuchtung
noch LCD-Bilder auf das Gerät. Die bestehende Anwendung übernimmt weiterhin die
Geräteansteuerung.

## Visuelle Prüfung

`start-g13-slint.cmd --gallery <absoluter Ordner>` rendert die fünf Ansichten
als PNGs mit Slints eigenem Renderer und kehrt zur Tastenbelegung zurück.
`--snapshot <absolute PNG-Datei>` rendert nur die Startansicht.
Diese Funktionen nehmen keine anderen Fenster auf.
