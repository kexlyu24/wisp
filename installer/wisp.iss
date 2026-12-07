; Wisp lightweight per-user Windows x64 installer (Inno Setup 6.3+).
; Installs to %LOCALAPPDATA%\Wisp\wisp.exe without UAC elevation so Wisp's
; one-click in-app updater can replace wisp.exe in place for all future updates.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef OutputVersion
  #define OutputVersion AppVersion
#endif
#ifndef AppNumericVersion
  #define AppNumericVersion "0.0.0.0"
#endif
#ifndef ExePath
  #define ExePath "..\target\release\wisp.exe"
#endif
#ifndef OutDir
  #define OutDir "..\out"
#endif

[Setup]
AppId=kexlyu24.Wisp
AppName=Wisp
AppVersion={#AppVersion}
AppVerName=Wisp {#AppVersion}
VersionInfoVersion={#AppNumericVersion}
VersionInfoDescription=Wisp Installer
AppPublisher=kexlyu24
AppPublisherURL=https://github.com/kexlyu24/wisp
AppSupportURL=https://github.com/kexlyu24/wisp/issues
AppUpdatesURL=https://github.com/kexlyu24/wisp/releases
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Wisp
DisableDirPage=yes
DefaultGroupName=Wisp
DisableProgramGroupPage=yes
CloseApplications=no
WizardStyle=modern
Compression=lzma2/ultra64
SolidCompression=yes
OutputDir={#OutDir}
OutputBaseFilename=Wisp-{#OutputVersion}-windows-x64-setup
SetupIconFile=..\assets\icons\wisp.ico
UninstallDisplayIcon={app}\wisp.exe
UninstallDisplayName=Wisp

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "autostart"; Description: "Start Wisp when Windows starts"; GroupDescription: "Startup:"
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional shortcuts:"; Flags: unchecked

[Files]
Source: "{#ExePath}"; DestDir: "{app}"; DestName: "wisp.exe"; Flags: ignoreversion
Source: "..\dist\README-TESTER.txt"; DestDir: "{app}"; DestName: "README.txt"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\assets\fonts\Inter-LICENSE.txt"; DestDir: "{app}"; DestName: "Inter-LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Wisp\Wisp"; Filename: "{app}\wisp.exe"
Name: "{userdesktop}\Wisp"; Filename: "{app}\wisp.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Wisp"; ValueData: """{app}\wisp.exe"""; Tasks: autostart

[Run]
Filename: "{app}\wisp.exe"; Description: "Launch Wisp"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\.wisp-updater-*.exe"
Type: files; Name: "{app}\.wisp-new-*.exe"
Type: files; Name: "{app}\wisp-backup-*.exe"
Type: dirifempty; Name: "{app}"

[Code]
const
  WM_CLOSE = $0010;
  WISP_WINDOW_CLASS = 'WispNotch';
  WISP_INSTANCE_MUTEX = 'Local\WispNotchSingleInstance';
  RUN_SUBKEY = 'Software\Microsoft\Windows\CurrentVersion\Run';

function CloseRunningWisp(): Boolean;
var
  I: Integer;
  Wnd: HWND;
begin
  for I := 0 to 30 do
  begin
    Wnd := FindWindowByClassName(WISP_WINDOW_CLASS);
    if (Wnd = 0) and (not CheckForMutexes(WISP_INSTANCE_MUTEX)) then
    begin
      Result := True;
      Exit;
    end;
    if Wnd <> 0 then
      PostMessage(Wnd, WM_CLOSE, 0, 0);
    Sleep(100);
  end;
  Result := (FindWindowByClassName(WISP_WINDOW_CLASS) = 0) and
    (not CheckForMutexes(WISP_INSTANCE_MUTEX));
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if not CloseRunningWisp() then
    Result := 'Wisp is still running. Close any open Wisp dialog or quit Wisp from the tray, then run setup again.';
end;

procedure CleanupAutostartIfOwned();
var
  CurrentCmd: String;
  OwnedExe: String;
begin
  if not RegQueryStringValue(HKEY_CURRENT_USER, RUN_SUBKEY, 'Wisp', CurrentCmd) then
    Exit;
  CurrentCmd := Trim(CurrentCmd);
  if (Length(CurrentCmd) >= 2) and (CurrentCmd[1] = '"') and (CurrentCmd[Length(CurrentCmd)] = '"') then
    CurrentCmd := Trim(Copy(CurrentCmd, 2, Length(CurrentCmd) - 2));
  OwnedExe := ExpandConstant('{app}\wisp.exe');
  if CompareText(CurrentCmd, OwnedExe) = 0 then
    RegDeleteValue(HKEY_CURRENT_USER, RUN_SUBKEY, 'Wisp');
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  DataDir: String;
begin
  if CurUninstallStep = usUninstall then
  begin
    if not CloseRunningWisp() then
    begin
      if not UninstallSilent then
        MsgBox(
          'Wisp is still running. Close any open Wisp dialog or quit Wisp from the tray, then run uninstall again.',
          mbError,
          MB_OK
        );
      Abort;
    end;
  end
  else if CurUninstallStep = usPostUninstall then
  begin
    CleanupAutostartIfOwned();
    DataDir := ExpandConstant('{userappdata}\Wisp');
    if (not UninstallSilent) and DirExists(DataDir) then
    begin
      if MsgBox(
        'Also remove your saved Wisp settings, to-dos, calendar events, shortcuts, and file shelf?',
        mbConfirmation,
        MB_YESNO or MB_DEFBUTTON2
      ) = IDYES then
      begin
        DelTree(DataDir, True, True, True);
      end;
    end;
  end;
end;
