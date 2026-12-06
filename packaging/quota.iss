; Inno Setup script for the Quota Windows installer.
; Build: scripts\build-installer.ps1 (runs cargo build --release, then ISCC).
; Per-user install: no admin prompt, files go to %LOCALAPPDATA%\Programs\Quota.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef BinDir
  #define BinDir "..\target\release"
#endif

[Setup]
AppId={{6C1F0B6E-3E0A-4E39-9D8B-0A51C0F7A2D4}
AppName=Quota
AppVersion={#AppVersion}
AppPublisher=Quota
AppPublisherURL=https://github.com/Abiram08/quota
DefaultDirName={localappdata}\Programs\Quota
DisableProgramGroupPage=yes
DisableDirPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir=..\target\installer
OutputBaseFilename=quota-setup-x64
SetupIconFile=quota.ico
UninstallDisplayIcon={app}\quota.ico
UninstallDisplayName=Quota
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=force
RestartApplications=no

[Tasks]
Name: desktopicon; Description: "Create a desktop icon"

[Files]
Source: "{#BinDir}\quota-tray.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "quota.ico"; DestDir: "{app}"
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"

[InstallDelete]
; The command-line tool earlier versions installed.
Type: files; Name: "{app}\quota.exe"

[Icons]
Name: "{autoprograms}\Quota"; Filename: "{app}\quota-tray.exe"; Parameters: "--open"; IconFilename: "{app}\quota.ico"
Name: "{autodesktop}\Quota"; Filename: "{app}\quota-tray.exe"; Parameters: "--open"; IconFilename: "{app}\quota.ico"; Tasks: desktopicon

[Registry]
; "Start with Windows" writes this value from the app. Remove it on uninstall.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "quota"; ValueType: none; Flags: uninsdeletevalue

[Run]
Filename: "{app}\quota-tray.exe"; Parameters: "--open"; Description: "Open Quota"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/IM quota-tray.exe /F"; Flags: runhidden; RunOnceId: "StopQuota"
