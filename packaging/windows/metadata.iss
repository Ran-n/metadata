; ------------------------------------------------------------------------------
;+ Authors: 	Ran# <ran.hash@proton.me>
;+ Created: 	2026/11/29 20:09:11.916496
;+ Revised: 	2026/11/29 20:09:33.778214
; ------------------------------------------------------------------------------

; The Windows installer: installs metadata for the current user only (no administrator), into
; %LOCALAPPDATA%\Programs\metadata, so the built-in updater can replace the program later. It installs the same
; program as the portable download, renamed to metadata.exe.
;
; Built by build-installer.ps1, which passes:
;   /DAppVersion=X.Y.Z      the version in Cargo.toml
;   /DTarget=windows-x86_64 or windows-aarch64
;   /DSourceExe=<path>      the release build of metadata.exe
;   /DOutputName=<name>     the installer's file name without .exe (metadata-sign asset-name <target> setup)
;   /DOutputFolder=<path>

#ifndef AppVersion
  #error Pass /DAppVersion=X.Y.Z (build-installer.ps1 does)
#endif
#ifndef Target
  #error Pass /DTarget=windows-x86_64 or /DTarget=windows-aarch64
#endif
#ifndef SourceExe
  #error Pass /DSourceExe=<the release build of metadata.exe>
#endif
#ifndef OutputName
  #error Pass /DOutputName=<the installer's file name without .exe>
#endif
#ifndef OutputFolder
  #define OutputFolder "..\..\dist"
#endif

#if Target == "windows-x86_64"
  #define Architectures "x64compatible"
#elif Target == "windows-aarch64"
  #define Architectures "arm64"
#else
  #error Target must be windows-x86_64 or windows-aarch64
#endif

[Setup]
; The application id never changes, so a newer installer upgrades an older installation in place. The same id is
; WINDOWS_APP_ID in src/model/update/target.rs, which the updater uses to correct the installed version.
AppId={{732AAAB3-82D6-4558-BAF6-A447CD454CD0}
AppName=metadata
AppVersion={#AppVersion}
AppPublisher=Breren
AppPublisherURL=https://breren.com
AppSupportURL=https://github.com/Ran-n/metadata/issues
AppUpdatesURL=https://github.com/Ran-n/metadata/releases
AppCopyright=Ran#, under the PayBack License (PBL) v2.0
; Listed under its plain name: "metadata X.Y.Z" would go stale after an in-app update.
UninstallDisplayName=metadata
UninstallDisplayIcon={app}\metadata.exe
PrivilegesRequired=lowest
DefaultDirName={userpf}\metadata
DisableProgramGroupPage=yes
DisableDirPage=auto
ArchitecturesAllowed={#Architectures}
ArchitecturesInstallIn64BitMode={#Architectures}
MinVersion=10.0.17763
CloseApplications=yes
RestartApplications=no
ChangesEnvironment=yes
LicenseFile=..\..\LICENSE
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
OutputDir={#OutputFolder}
OutputBaseFilename={#OutputName}

[Tasks]
Name: "addtopath"; Description: "Add metadata to PATH, so any terminal can run it"
Name: "desktopicon"; Description: "Create a desktop shortcut to metadata's settings"; Flags: unchecked

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "metadata.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\metadata"; Filename: "{app}\metadata.exe"; Parameters: "--config edit tui"; \
  Comment: "metadata's settings: the author new headers name, and updates"
Name: "{autodesktop}\metadata"; Filename: "{app}\metadata.exe"; Parameters: "--config edit tui"; \
  Comment: "metadata's settings: the author new headers name, and updates"; Tasks: desktopicon

[Run]
Filename: "{app}\metadata.exe"; Parameters: "--config edit tui"; Description: "Open metadata's settings"; \
  Flags: postinstall nowait skipifsilent unchecked

[UninstallDelete]
; The folder holds only the program and what its updater leaves beside it; the settings live elsewhere and stay.
Type: filesandordirs; Name: "{app}"

[Code]
const
  EnvironmentKey = 'Environment';

{ Whether Path (a ;-separated list) already names Folder, ignoring case and a trailing backslash. }
function PathHas(Path, Folder: string): Boolean;
begin
  Result := Pos(';' + Lowercase(RemoveBackslashUnlessRoot(Folder)) + ';',
    ';' + Lowercase(Path) + ';') > 0;
end;

procedure AddToPath(Folder: string);
var
  Path: string;
begin
  if not RegQueryStringValue(HKCU, EnvironmentKey, 'Path', Path) then
    Path := '';
  if PathHas(Path, Folder) then
    exit;
  if (Path <> '') and (Copy(Path, Length(Path), 1) <> ';') then
    Path := Path + ';';
  if not RegWriteExpandStringValue(HKCU, EnvironmentKey, 'Path', Path + RemoveBackslashUnlessRoot(Folder)) then
    RaiseException('Could not add ' + Folder + ' to PATH');
end;

procedure RemoveFromPath(Folder: string);
var
  Path, Entry, Kept: string;
  Split: Integer;
begin
  if not RegQueryStringValue(HKCU, EnvironmentKey, 'Path', Path) then
    exit;
  Kept := '';
  while Path <> '' do
  begin
    Split := Pos(';', Path);
    if Split = 0 then
    begin
      Entry := Path;
      Path := '';
    end
    else
    begin
      Entry := Copy(Path, 1, Split - 1);
      Delete(Path, 1, Split);
    end;
    if (Entry <> '') and
      (Lowercase(RemoveBackslashUnlessRoot(Entry)) <> Lowercase(RemoveBackslashUnlessRoot(Folder))) then
    begin
      if Kept <> '' then
        Kept := Kept + ';';
      Kept := Kept + Entry;
    end;
  end;
  if not RegWriteExpandStringValue(HKCU, EnvironmentKey, 'Path', Kept) then
    SuppressibleMsgBox('Could not remove ' + Folder + ' from PATH: remove it by hand under ' +
      '"Edit environment variables for your account".', mbError, MB_OK, IDOK);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('addtopath') then
    AddToPath(ExpandConstant('{app}'));
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    RemoveFromPath(ExpandConstant('{app}'));
end;
