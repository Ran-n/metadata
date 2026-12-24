; ------------------------------------------------------------------------------
;+ Authors: 	Ran# <ran.hash@proton.me>
;+ Created: 	2026/11/29 20:09:11.916496
;+ Revised: 	2026/12/24 19:29:54.308888
; ------------------------------------------------------------------------------

; The Windows installer: installs metadata for all users, into Program Files, with administrator rights. The dialog,
; or /CURRENTUSER, installs for this user alone instead, into %LOCALAPPDATA%\Programs\metadata. An update keeps the
; mode and folder a copy has. It installs the same program as the portable download, renamed to metadata.exe.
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
; For all users, and the dialog says so first. "dialog" has to stay: without it Setup ignores UsePreviousPrivileges,
; which keeps an existing installation in its own mode and folder, and a newer setup run over a copy for one user would
; add a second copy, for all users.
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=dialog
UsePreviousPrivileges=yes
DefaultDirName={autopf}\metadata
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
; What the updater leaves beside the program, by name (platform/install.rs): the folder may have been chosen by hand
; and hold other files. An administrator's update leaves the old program there until Windows restarts.
Type: files; Name: "{app}\.metadata.*"

[Code]
{ PATH is this user's, or the computer's when metadata is installed for all users. The computer's holds what every
  program and Windows itself needs, so it is never written after a read that failed, and only metadata's own entry
  is ever added or taken away: every other character, and the value's type, stay as they were. }

const
  PlainTextOnly = $10000002; { RRF_RT_REG_SZ or RRF_NOEXPAND }

{ With no buffers it only answers whether the value is there and of the type asked for (0: it is). }
function RegGetValue(Root: Cardinal; Key, Name: string; Flags: Cardinal; Kind, Data, Size: Cardinal): Integer;
  external 'RegGetValueW@advapi32.dll stdcall';

function EnvironmentRoot: Integer;
begin
  if IsAdminInstallMode then
    Result := HKLM
  else
    Result := HKCU;
end;

function EnvironmentKey: string;
begin
  if IsAdminInstallMode then
    Result := 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment'
  else
    Result := 'Environment';
end;

{ Reads PATH; a user may have none, which is empty, but the computer always has one. }
function ReadPath(var Path: string): Boolean;
begin
  Path := '';
  Result := RegQueryStringValue(EnvironmentRoot, EnvironmentKey, 'Path', Path);
  if not Result and not IsAdminInstallMode then
    Result := RegKeyExists(HKCU, EnvironmentKey) and not RegValueExists(HKCU, EnvironmentKey, 'Path');
end;

{ Writes PATH as the type it has. }
function WritePath(Path: string): Boolean;
var
  Root: Cardinal;
begin
  if IsAdminInstallMode then
    Root := $80000002
  else
    Root := $80000001;
  if RegGetValue(Root, EnvironmentKey, 'Path', PlainTextOnly, 0, 0, 0) = 0 then
    Result := RegWriteStringValue(EnvironmentRoot, EnvironmentKey, 'Path', Path)
  else
    Result := RegWriteExpandStringValue(EnvironmentRoot, EnvironmentKey, 'Path', Path);
end;

{ Path without its entries for Folder, ignoring case and a trailing backslash; Found says whether it had any. }
function PathWithout(Path, Folder: string; var Found: Boolean): string;
var
  Entry: string;
  Split: Integer;
  IsFirst, IsLast: Boolean;
begin
  Result := '';
  Found := False;
  IsFirst := True;
  repeat
    Split := Pos(';', Path);
    IsLast := Split = 0;
    if IsLast then
      Entry := Path
    else
    begin
      Entry := Copy(Path, 1, Split - 1);
      Delete(Path, 1, Split);
    end;
    if CompareText(RemoveBackslashUnlessRoot(Entry), RemoveBackslashUnlessRoot(Folder)) = 0 then
      Found := True
    else
    begin
      if not IsFirst then
        Result := Result + ';';
      Result := Result + Entry;
      IsFirst := False;
    end;
  until IsLast;
end;

procedure AddToPath(Folder: string);
var
  Path, Entry: string;
  Found: Boolean;
begin
  if not ReadPath(Path) then
    RaiseException('Could not read PATH, so ' + Folder + ' was not added to it');
  PathWithout(Path, Folder, Found);
  if Found then
    exit;
  Entry := RemoveBackslashUnlessRoot(Folder);
  { a PATH that ends in a semicolon gets one after the entry too, so taking the entry away gives it back as it was }
  if (Path <> '') and (Copy(Path, Length(Path), 1) = ';') then
    Entry := Entry + ';'
  else if Path <> '' then
    Entry := ';' + Entry;
  if not WritePath(Path + Entry) then
    RaiseException('Could not add ' + Folder + ' to PATH');
end;

procedure RemoveFromPath(Folder: string);
var
  Path, Kept: string;
  Found, Done: Boolean;
begin
  Done := ReadPath(Path);
  if Done then
  begin
    Kept := PathWithout(Path, Folder, Found);
    if Found then
      Done := WritePath(Kept);
  end;
  if not Done then
    SuppressibleMsgBox('Could not remove ' + Folder + ' from PATH: remove it by hand under ' +
      '"Edit the system environment variables".', mbError, MB_OK, IDOK);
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
