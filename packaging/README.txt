G13 Control – Logitech G13

Installation:
  G-13-control-<Version>-setup.exe installiert das Programm fuer den aktuellen Windows-Benutzer.
  Der vorgeschlagene Programmordner ist:
  %LOCALAPPDATA%\Programs\g13-driver

  Im Setup kannst Du auswaehlen:
  - Desktop-Verknuepfung erstellen
  - G13 Control bei der Windows-Anmeldung automatisch starten

  Autostart ist bei einer Neuinstallation ausgeschaltet. Bei vorhandener
  Konfiguration wird die bisherige Autostart-Einstellung vorausgewaehlt.
  Der automatische Start erfolgt im Infobereich der Taskleiste.
  Die Einstellung kann spaeter in der Anwendung geaendert werden.

Konfiguration und Profile:
  Dein gespeichertes Arbeitsverzeichnis bleibt erhalten. Vorhandene Profile
  werden nicht ueberschrieben. Eine Neuinstallation ohne vorhandene Daten
  legt Standardprofile unter %LOCALAPPDATA%\G13Control\Data an.
  Diesen Ordner kannst Du unter Einstellungen -> Arbeitsverzeichnis aendern.
  Die EXE startet direkt; eine CMD-Datei ist nicht erforderlich.
  Bei der Deinstallation bleiben persoenliche Daten und der gespeicherte
  Datenordner erhalten. Der Autostart der deinstallierten EXE wird entfernt.

Erster Start:
  G13 anschliessen und G13 Control ueber Startmenue, Desktop oder EXE starten.
  Bei einer Neuinstallation beginnt das Programm im Testmodus. Vorhandene
  Einstellungen fuer Aktiv/Testmodus bleiben unveraendert.
  Schliessen oder Minimieren blendet das Fenster in den Infobereich aus.
  Zum vollstaendigen Beenden dort im G13-Menue "Beenden" waehlen.
  Vor Installation oder Deinstallation die laufende G13-Anwendung beenden.

  Setup installiert keine Geraetetreiber. Auf dem Entwicklungsrechner wird
  der vorhandene Windows-HID-Treiber verwendet.
  Temperaturanzeigen verwenden die freigegebenen Sensorwerte von HWiNFO.

Lizenz: GPL-3.0-or-later (siehe LICENSE).
Basisprojekt: https://github.com/cavefish-dev/g13-driver
Das lokale Setup und die Anwendung sind derzeit nicht digital signiert.
