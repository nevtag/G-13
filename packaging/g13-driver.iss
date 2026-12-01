; G13 Control per-user installer. Compile with Inno Setup 6.6+ or 7:
;   ISCC.exe /DAppVersion=<version> packaging\g13-driver.iss
#ifndef AppVersion
  #error AppVersion must match version.txt (use packaging\build-setup.cmd)
#endif

#ifndef AppBinary
  #define AppBinary "..\target\release\g13-driver.exe"
#endif

[Setup]
AppId={{7C4B2E90-4E1A-4C2E-9E7A-9F1D3B0A6C13}
AppName=G13 Control
AppVersion={#AppVersion}
AppVerName=G13 Control {#AppVersion}
AppPublisher=G13 Control
DefaultDirName={localappdata}\Programs\g13-driver
DisableProgramGroupPage=yes
DisableDirPage=no
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir=..
OutputBaseFilename=G-13-control-{#AppVersion}-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern dynamic
SetupIconFile=..\assets\icons\g13-device.ico
UninstallDisplayIcon={app}\g13-device.ico
AppMutex=Local\g13-driver-singleton
CloseApplications=no
RestartApplications=no

[Languages]
Name: "german"; MessagesFile: "compiler:Languages\German.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Messages]
german.SetupAppRunningError=G13 Control läuft noch.%n%nBitte im Infobereich der Taskleiste auf das G13-Symbol klicken und "Beenden" wählen. Anschließend kann die Installation fortgesetzt werden.
german.UninstallAppRunningError=G13 Control läuft noch.%n%nBitte das Programm über das G13-Symbol im Infobereich mit "Beenden" schließen.

english.SetupAppRunningError=G13 Control is running.%n%nChoose Quit from the G13 system tray menu, then continue the installation.
english.UninstallAppRunningError=G13 Control is running.%n%nChoose Quit from the G13 system tray menu.

[CustomMessages]
german.DesktopShortcut=Desktop-Verknüpfung erstellen
english.DesktopShortcut=Create a desktop shortcut
german.Shortcuts=Verknüpfungen:
english.Shortcuts=Shortcuts:
german.Autostart=G13 Control bei der Windows-Anmeldung automatisch starten
english.Autostart=Start G13 Control automatically at Windows login
german.AutostartGroup=Automatischer Start:
english.AutostartGroup=Automatic startup:
german.Launch=G13 Control jetzt starten
english.Launch=Launch G13 Control now
german.DataDirectory=Arbeitsverzeichnis:
english.DataDirectory=Data directory:
german.KeepProfiles=Vorhandene Konfiguration und Profile bleiben erhalten.
english.KeepProfiles=Existing configuration and profiles are preserved.

[Tasks]
Name: "desktopicon"; Description: "{cm:DesktopShortcut}"; GroupDescription: "{cm:Shortcuts}"
Name: "autostart"; Description: "{cm:Autostart}"; GroupDescription: "{cm:AutostartGroup}"; Flags: unchecked

[Files]
Source: "{#AppBinary}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\icons\g13-device.ico"; DestDir: "{app}"; Flags: ignoreversion
; Seed only a new data directory. Never package or overwrite personal profiles.
Source: "defaults\config.toml"; DestDir: "{code:GetDataDirectory}"; Flags: onlyifdoesntexist uninsneveruninstall; Check: NeedsDefaultData
Source: "defaults\profiles\*.toml"; DestDir: "{code:GetDataDirectory}\profiles"; Flags: onlyifdoesntexist uninsneveruninstall; Check: NeedsDefaultData
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "README.txt"; DestDir: "{app}"; Flags: ignoreversion

[Registry]
; Preserve the selected data directory across updates and uninstall/reinstall.
Root: HKCU; Subkey: "Software\G13Control"; ValueType: string; ValueName: "WorkingDirectory"; ValueData: "{code:GetDataDirectory}"
; Use the same per-user Run value as the application's Settings checkbox.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "g13-driver"; ValueData: """{app}\g13-driver.exe"" --minimized"; Tasks: autostart
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "g13-driver"; Flags: deletevalue; Tasks: not autostart; Check: HasAutostart

Root: HKCU; Subkey: "Software\G13Control"; ValueName: "UpdateDirectory"; ValueType: none; Flags: deletevalue

[Icons]
Name: "{autoprograms}\G13 Control"; Filename: "{app}\g13-driver.exe"; IconFilename: "{app}\g13-device.ico"
Name: "{autodesktop}\G13 Control"; Filename: "{app}\g13-driver.exe"; IconFilename: "{app}\g13-device.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\g13-driver.exe"; Description: "{cm:Launch}"; Flags: nowait postinstall skipifsilent

[Code]
const
  SettingsKey = 'Software\G13Control';
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';

var
  DataDirectory: String;
  SeedDefaultData: Boolean;
  AutostartInitialized: Boolean;

function HasAutostart: Boolean;
var
  Command: String;
begin
  Result := RegQueryStringValue(HKCU, RunKey, 'g13-driver', Command) and
    (Trim(Command) <> '');
end;

procedure InitializeAutostartSelection;
var
  CommandLine: String;
begin
  if AutostartInitialized then Exit;
  CommandLine := Uppercase(GetCmdTail);
  { Explicit unattended task selections take priority over the existing setting. }
  if (Pos('/TASKS=', CommandLine) = 0) and
     (Pos('/MERGETASKS=', CommandLine) = 0) then begin
    if HasAutostart then
      WizardSelectTasks('autostart')
    else
      WizardSelectTasks('!autostart');
  end;
  AutostartInitialized := True;
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpSelectTasks then InitializeAutostartSelection;
end;

function DetermineDataDirectory: String;
begin
  if RegQueryStringValue(HKCU, SettingsKey, 'WorkingDirectory', Result) and
     (Trim(Result) <> '') then Exit;
  { Keep older installations using data beside the EXE working as before. }
  if FileExists(ExpandConstant('{app}\config.toml')) then
    Result := ExpandConstant('{app}')
  else
    Result := ExpandConstant('{localappdata}\G13Control\Data');
end;

function GetDataDirectory(Param: String): String;
begin
  if DataDirectory <> '' then
    Result := DataDirectory
  else
    Result := DetermineDataDirectory;
end;

function NeedsDefaultData: Boolean;
begin
  Result := SeedDefaultData;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  SavedDirectory: String;
  HasSavedDirectory: Boolean;
begin
  InitializeAutostartSelection;
  DataDirectory := DetermineDataDirectory;
  HasSavedDirectory := RegQueryStringValue(HKCU, SettingsKey,
    'WorkingDirectory', SavedDirectory) and (Trim(SavedDirectory) <> '');
  { A missing saved data folder is not a reason to reset it to factory defaults. }
  SeedDefaultData := not HasSavedDirectory and
    not FileExists(AddBackslash(DataDirectory) + 'config.toml');
  Result := '';
end;

function UpdateReadyMemo(Space, NewLine, MemoUserInfoInfo, MemoDirInfo,
  MemoTypeInfo, MemoComponentsInfo, MemoGroupInfo, MemoTasksInfo: String): String;
begin
  Result := MemoDirInfo + NewLine + NewLine + CustomMessage('DataDirectory') + NewLine +
    Space + DetermineDataDirectory + NewLine +
    Space + CustomMessage('KeepProfiles') +
    NewLine + NewLine + MemoTasksInfo;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  CurrentCommand, InstalledCommand: String;
begin
  if CurUninstallStep = usUninstall then begin
    InstalledCommand := '"' + ExpandConstant('{app}\g13-driver.exe') + '" --minimized';
    if RegQueryStringValue(HKCU, RunKey, 'g13-driver', CurrentCommand) and
       (CompareText(CurrentCommand, InstalledCommand) = 0) then
      RegDeleteValue(HKCU, RunKey, 'g13-driver');
  end;
end;
