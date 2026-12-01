# Logitech G13: lokale UI-Analyse und Layout

Stand: 03.11.2026. Referenz: installierte Logitech Gaming Software 9.02 und die
vom Nutzer bereitgestellten Abbildungen von Geräteansicht, Belegung und Befehlseditor.

## Befund

Unter `C:/Program Files/Logitech Gaming Software/Resources/G13/Images` liegen
`G13device.png` (Gehäuse) und `G13keys.png` (transparente Beschriftungs-/Beleuchtungsebene).
Beide sind 600 × 859 Pixel groß. Die Datei im Installationsordner ist jedoch sichtbar
körniger als die von LGS verwendete aktualisierte Gehäusegrafik. Diese liegt in
`C:/Users/mail/AppData/Local/Logitech/Logitech Gaming Software/Images/G13device.png`
(537.334 Byte) und ist jetzt die eingebettete Quelle.

`Resources/G13/Manifest/Device_Manifest.xml` beschreibt die Geräteansichten,
Transformationen, M1–M3-Auswahl, Tastenpolygone und Positionen der Zuweisungsbeschriftungen.
Die Makroansicht verwendet einen Offset von (334, 6). Nach Abzug liegen die
Klickflächen direkt in den Bildkoordinaten. G23/G24 sind die Daumentasten,
G25 ist der Stick-Klick, G26–G29 die Richtungen. Die bestehende Eingabeverarbeitung
verwendet dafür Btn1, Btn2, Stick sowie getrennte Joystick-Richtungen.

Das Manifest nennt eigene Ansichten für Geräteübersicht, Belegung, LCD, Beleuchtung,
Profile unterwegs und Eingabeanalyse. Diese UI-Metadaten sind kein Nachweis, dass
unsere Treiberversion alle entsprechenden Hardwarefunktionen bereits unterstützt.

## Umgesetzte Layout-Änderung

- Auf Nutzerwunsch sind die beiden Originalgrafiken unverändert nach `assets/logitech-g13`
  übernommen und direkt in die EXE eingebettet. LGS ist für die Darstellung nicht mehr nötig.
- Herkunft, Prüfsummen und Rechtezuordnung sind im Asset-Verzeichnis dokumentiert.
- Die weiße Beschriftungsmaske wird vor dem Texture-Upload im sRGB-Farbraum
  zusammengesetzt. Die zuvor getrennten Texturen wurden linear überblendet und
  haben die schwachen Leuchthöfe zu stark aufgehellt. Die Quelldateien bleiben unverändert.
- Die Belegungsfelder sind schmaler und lassen Abstand zwischen benachbarten Tasten.
- Bei einem Dekodierungsfehler bleibt die schematische Ansicht als Rückfalloption erhalten.
- Bearbeitungszoom zeigt die Tasten und den Joystick vergrößert mit klickbaren Belegungen.
- Gesamtansicht zeigt das ganze Gerät samt Vorschau aus dem tatsächlichen LCD-Renderer.
- Tastenformen und Joystick-Richtungen sind anwählbar; Bearbeitung rechts im Fenster.
- Die Anwendung folgt auf Nutzerwunsch dem **Windows-Systemmodus**
  (`SystemUsesLightTheme`), mit dem App-Modus als Rückfall bei fehlendem Wert.
  Auf diesem Rechner ist der Systemmodus dunkel, der separate App-Modus hell.
- Dunkle Flächen und Texte werden aus dem modernen Windows-Farbpaar
  (`UISettings.GetColorValue`) abgeleitet; Auswahl nutzt die Windows-Akzentfarbe.
  Eingabefelder, Gerätehintergrund, Seitenleisten und Editor folgen derselben Palette.
- Im hellen Modus und bei aktivem Kontrastdesign gelten die klassischen nativen
  Win32-Farbpaare. Kontrastdesigns haben Vorrang vor dem Hell-/Dunkelmodus.
- Die native Titelleiste wird ebenfalls über den Fenstermodus umgestellt.
  Änderungen werden im laufenden Betrieb nach spätestens einer Sekunde übernommen.
- Hardwaregrafik und monochrome Displayvorschau behalten ihre Gerätefarben.

## Nächster Funktionsschritt (bewusst noch nicht aktiviert)

Der Befehlseditor erhält die Rolle `default`, `Ebene 1` oder `Ebene 2`.
Eine bereits einer anderen Taste zugeordnete Ebene ist deaktiviert; die belegte Taste
wird angezeigt. Die aktuell zugewiesene Taste kann ihre Rolle behalten oder mit
`default` freigeben. Halten und Umschalten werden getrennt von der Rolle eingestellt.
Die beiden zusätzlichen Ebenen benötigen eigene gespeicherte Belegungen sowie
korrekte Freigabe gehaltener Eingaben beim Wechsel.

Die begonnene Ebenenimplementierung ist außerhalb des gebauten Projekts unter
`../_work/layers` gesichert. Auf Nutzerwunsch hat zunächst das Layout Vorrang.
