#ifndef MyAppVersion
  #define MyAppVersion "0.1.0"
#endif

[Setup]
AppId={{8E2D73F5-9D5E-4F2B-8D6E-2E74E2B68C11}
AppName=Standby
AppVersion={#MyAppVersion}
AppPublisher=Standby
DefaultDirName={localappdata}\Programs\Standby
DefaultGroupName=Standby
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\..\dist
OutputBaseFilename=Standby-{#MyAppVersion}-windows-x64-setup
SetupIconFile=standby.ico
UninstallDisplayIcon={app}\standby.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional icons:"; Flags: unchecked
Name: "autostart"; Description: "Launch Standby automatically when Windows starts"; GroupDescription: "Startup:"; Flags: unchecked

[Files]
Source: "..\..\target\release\standby.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Standby"; Filename: "{app}\standby.exe"
Name: "{autodesktop}\Standby"; Filename: "{app}\standby.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Standby"; ValueData: """{app}\standby.exe"""; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\standby.exe"; Description: "Launch Standby now"; Flags: nowait postinstall skipifsilent
