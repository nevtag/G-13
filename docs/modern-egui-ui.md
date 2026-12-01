# Modernisierte egui-Oberfläche

Die funktionierende Anwendung verwendet weiterhin egui/eframe 0.31. Die
Slint-Variante ist eine separate Gestaltungsvorschau.

- Große originale Logitech-Menüsymbole mit Tooltip und Auswahlmarkierung.
- Segoe UI aus der vorhandenen Windows-Installation, mit egui-Fallback.
- Windows-Systemmodus, Akzentfarbe und Kontrastmodus über das bestehende Theme.
- Getrennte Flächen für Geräteansicht und Editor, größere Eingabefelder und
  hervorgehobener Speichern-Button.
- Die Profilauswahl erfolgt über „Spielprofile“. M1/M2/M3 erscheinen nicht als
  zusätzliche Auswahl oberhalb der Tastenansicht.
- „Testmodus“ bezeichnet den bisherigen Dry-run: keine Tastaturausgabe an
  andere Programme. „Aktiv“ schaltet die bestehenden Belegungen frei.

Start direkt über `target/release/g13-driver.exe` oder die Desktop-Verknüpfung.
Das Arbeitsverzeichnis ist unter **Einstellungen** dauerhaft gespeichert und
unabhängig vom Startordner. `start-g13.cmd` wird nicht mehr benötigt.

Für eine Layoutaufnahme unterstützt die Anwendung optional
`--ui-snapshot <PNG-Datei>`. Nach etwa zwei Sekunden speichert egui ausschließlich
sein eigenes gerendertes Fenster und lässt die Anwendung geöffnet. Die Option
ändert weder Profile noch Betriebsmodus. Beispiel aus dem Projektordner:

```text
target\release\g13-driver.exe --ui-snapshot target\ui\egui-modern.png
```
