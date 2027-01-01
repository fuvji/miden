; Miden Windows Setup (Inno Setup 6).
; Setup unpacks Miden.exe and Uninstall Miden.exe to a temporary folder and runs
; `Miden.exe --install --no-launch --quiet`, the same installer that
; `Miden.exe --install` uses. Miden installs itself for this user in
; %LOCALAPPDATA%\Programs\Miden, creates the Desktop and Start Menu shortcuts
; (Miden, Uninstall Miden), registers Apps & Features, the Roblox link handlers
; and the Miden Keep task, and prepares Roblox. Miden keeps its own uninstaller
; (Uninstall Miden.exe), silent auto-update and portable zip, so Setup makes no
; second uninstaller entry.
; Build locally: ISCC.exe installer\miden.iss
; CI build:      ISCC.exe /DMyBinDir=..\target\x86_64-pc-windows-gnu\release installer\miden.iss

#define MyAppName "Miden"
#ifndef MyAppVersion
  #define MyAppVersion "1.17.10"
#endif
#define MyAppPublisher "fuvji"
#define MyAppURL "https://fuvji.github.io/miden/"
#ifndef MyBinDir
  #define MyBinDir "..\target\release"
#endif

[Setup]
AppId={{8E4C6F2A-3B1D-4A7E-9C5F-2D8B1A6E4C90}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}
AppComments=Roblox optimized. Nothing else.
DefaultDirName={localappdata}\Programs\Miden
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableWelcomePage=no
; Miden itself needs admin (Roblox folders, machine link handler, Keep task)
; and installs for this user in %LOCALAPPDATA%; this warning is expected.
UsedUserAreasWarning=no
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=Miden-Setup
SetupIconFile=..\assets\miden.ico
Uninstallable=no
CreateUninstallRegKey=no
CloseApplications=no
RestartApplications=no
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
VersionInfoVersion={#MyAppVersion}.0
VersionInfoProductName={#MyAppName}
VersionInfoCompany={#MyAppPublisher}
VersionInfoDescription=Miden Setup - Roblox optimized. Nothing else.

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Files]
; Extracted to {tmp} by PrepareToInstall and run from there.
Source: "{#MyBinDir}\Miden.exe"; Flags: dontcopy
Source: "{#MyBinDir}\uninstall-miden.exe"; Flags: dontcopy

[Run]
Filename: "{app}\Miden.exe"; WorkingDir: "{app}"; Description: "Launch Miden"; Flags: nowait postinstall skipifsilent

[Code]
// Run Miden's own installer before file installation. A non-empty Result
// aborts Setup with a non-zero exit code and never reaches the Finish page.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ResultCode: Integer;
  Installer: String;
begin
  Result := '';
  ExtractTemporaryFile('Miden.exe');
  ExtractTemporaryFile('uninstall-miden.exe');
  Installer := ExpandConstant('{tmp}\Miden.exe');
  if not Exec(Installer, '--install --no-launch --quiet', '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
    Result := 'Miden Setup could not start the Miden installer.'
  else if ResultCode <> 0 then
    Result := Format('Miden Setup could not finish installing Miden (exit code %d).', [ResultCode]);
end;
