; The setup for Windows, made with Inno Setup 6: iscc /DVersion=0.5.0 packaging\starvizion.iss
; It installs for one user and asks for no administrator (D114). What the user makes is in %APPDATA%\StarVizion, which
; neither the setup nor uninstalling touches.

#ifndef Version
  #error Name the version: iscc /DVersion=0.5.0
#endif

[Setup]
; WHY: Windows knows StarVizion by this id. With another one, an update would install a second StarVizion.
AppId={{7B6F0C52-3C1E-4D0B-9A53-5E1D9F2C8A47}
AppName=StarVizion
AppVersion={#Version}
AppVerName=StarVizion {#Version}
AppPublisher=SudoKrondor
AppPublisherURL=https://github.com/SudoKrondor/StarVizion
VersionInfoVersion={#Version}
SourceDir=..
OutputDir=dist
OutputBaseFilename=StarVizion-Setup
PrivilegesRequired=lowest
DefaultDirName={autopf}\StarVizion
DisableProgramGroupPage=yes
MinVersion=10.0
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=assets\icon\starvizion.ico
UninstallDisplayIcon={app}\starvizion.exe
WizardStyle=modern
SolidCompression=yes

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: dist\starvizion.exe; DestDir: {app}; Flags: ignoreversion
Source: dist\THIRD-PARTY-LICENCES.txt; DestDir: {app}; Flags: ignoreversion
Source: LICENSE; DestDir: {app}; DestName: LICENSE.txt; Flags: ignoreversion

[Icons]
Name: {autoprograms}\StarVizion; Filename: {app}\starvizion.exe
Name: {autodesktop}\StarVizion; Filename: {app}\starvizion.exe; Tasks: desktopicon

[Run]
Filename: {app}\starvizion.exe; Description: "{cm:LaunchProgram,StarVizion}"; Flags: nowait postinstall skipifsilent
