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
; WHY: after an update (D114) StarVizion starts again by itself. The line above does nothing then, as the setup is silent.
Filename: {app}\starvizion.exe; Parameters: "{code:DataFolder}"; Flags: nowait; Check: IsUpdate

[Code]
{ StarVizion starts this setup to update itself, with /SILENT, /WAITFOR= and its process number, and /DATAFOLDER= if it
  was started with a data folder of its own (crates/updates/src/installed.rs). }

const
  SYNCHRONIZE = $00100000;
  WAIT_TIMEOUT = 258;
  LONGEST_WAIT = 60000;

function OpenProcess(Access: DWORD; Inherit: BOOL; Process: DWORD): THandle;
  external 'OpenProcess@kernel32.dll stdcall';
function WaitForSingleObject(Handle: THandle; Milliseconds: DWORD): DWORD;
  external 'WaitForSingleObject@kernel32.dll stdcall';
function CloseHandle(Handle: THandle): BOOL;
  external 'CloseHandle@kernel32.dll stdcall';

function IsUpdate: Boolean;
begin
  Result := ExpandConstant('{param:WAITFOR}') <> '';
end;

function DataFolder(Param: String): String;
begin
  Result := ExpandConstant('{param:DATAFOLDER}');
  if Result <> '' then
    Result := '--data-folder "' + Result + '"';
end;

{ Waits until the StarVizion that started this has saved everything and ended, as its file cannot be replaced before. }
function InitializeSetup: Boolean;
var
  Running: THandle;
begin
  Result := True;
  if not IsUpdate then
    exit;
  Running := OpenProcess(SYNCHRONIZE, False, StrToIntDef(ExpandConstant('{param:WAITFOR}'), 0));
  { It has ended already. }
  if Running = 0 then
    exit;
  Result := WaitForSingleObject(Running, LONGEST_WAIT) <> WAIT_TIMEOUT;
  CloseHandle(Running);
  if not Result then
    MsgBox('StarVizion is still running, so it was not updated. Close it and try again.', mbError, MB_OK);
end;
