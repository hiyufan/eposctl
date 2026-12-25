; Installer for eposctl (Inno Setup 6.7+; .github/scripts/build-installer.ps1).
;
;   iscc /DAppVersion=0.3.0 installer\eposctl.iss
;
; Expects target\release\eposctl-gui.exe and eposctl.exe; writes dist\eposctl-setup.exe.
; Per-user install, no administrator rights.
;
; When the EPOS audio driver is missing, it offers to download and run the
; official EPOS Gaming Suite installer, which carries the driver. That MSI is
; mirrored unmodified on this project's release "epos-gaming-suite-1.12.2",
; because EPOS no longer offers it; its licence allows free, unmodified
; redistribution. As an alternative it offers Equalizer APO (GPL) from its
; SourceForge release. Both downloads are checked against pinned SHA-256s.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

#define EposVersion "1.12.2"
#define EposFile "EPOS-Gaming-Suite-1.12.2.1185.msi"
#define EposUrl "https://github.com/hiyufan/eposctl/releases/download/epos-gaming-suite-" + EposVersion + "/" + EposFile
#define EposSha256 "b1634892d5a1c008b2d20d259f36a51ec61751955975031ce67e24cc14e2969e"

#define EqApoVersion "1.4.2"
#define EqApoFile "EqualizerAPO-x64-" + EqApoVersion + ".exe"
#define EqApoUrl "https://sourceforge.net/projects/equalizerapo/files/" + EqApoVersion + "/" + EqApoFile + "/download"
#define EqApoSha256 "7403be7427bbe1936a40dded082829b6e217fc4f5990fee5cba501f0ae055afa"

[Setup]
AppId={{188726F5-7065-4FBB-9FD3-AD931666C7FC}
AppName=eposctl
AppVersion={#AppVersion}
AppVerName=eposctl {#AppVersion}
AppPublisher=eposctl contributors
AppPublisherURL=https://github.com/hiyufan/eposctl
AppSupportURL=https://github.com/hiyufan/eposctl/issues
AppUpdatesURL=https://github.com/hiyufan/eposctl/releases
VersionInfoVersion={#AppVersion}
DefaultDirName={autopf}\eposctl
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir=..\dist
OutputBaseFilename=eposctl-setup
SetupIconFile=..\assets\eposctl.ico
UninstallDisplayIcon={app}\eposctl-gui.exe
UninstallDisplayName=eposctl
Compression=lzma2/max
SolidCompression=yes
; Follows the light or dark setting of Windows.
WizardStyle=modern dynamic
; Drawn by assets\make_icon.py.
WizardImageFile=images\side.png
WizardImageFileDynamicDark=images\side-dark.png
WizardSmallImageFile=images\logo.png
WizardSmallImageFileDynamicDark=images\logo.png
ShowLanguageDialog=auto
CloseApplications=force
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
; ChineseSimplified.isl: from Inno Setup's repository (tag is-6_7_1, Files\Languages\Unofficial).
Name: "chinesesimplified"; MessagesFile: "compiler:Default.isl,ChineseSimplified.isl"

[CustomMessages]
english.AutoStart=Start eposctl with Windows (in the tray)
english.DriverGroup=EPOS audio driver (for EQ, surround, reverb and noise gate):
english.EposTask=Install the official EPOS driver (recommended; about 19 MB, needs administrator rights)
english.EqApoTask=Install Equalizer APO instead (open source; about 12 MB, EQ only)
english.NoDriverTitle=One more thing: the audio driver
english.NoDriverText=The headset's EQ, surround, reverb and noise gate run in the EPOS audio driver, which this PC does not have yet.%n%nThe driver only comes with the EPOS Gaming Suite, and EPOS no longer offers that for download. On the next page, setup can fetch the original installer, signed by EPOS and unmodified, and run it for you.%n%nKeep the Gaming Suite installed afterwards: removing it removes the driver. Its app and service can be switched off in eposctl.%n%nBattery, sidetone and microphone noise reduction work without the driver.
english.Downloading=Downloading...
english.DownloadFailed=%1 could not be downloaded:%n%2
english.RunFailed=%1 was not installed (code %2).
english.DriverRunning=Installing: %1. Follow the steps in its own window...
english.DriverDone=%1 is installed.
english.DriverRestart=%1 is installed. Restart the computer to start using it.
english.DriverCancelled=%1 was not installed, because its setup was cancelled.
english.DriverLater=eposctl itself is ready. To try again, just run this setup again.
english.DriverName=The EPOS audio driver
english.DeleteSettings=Also delete your eposctl settings and saved presets?%n%nChoose No to keep them for a later installation.

chinesesimplified.AutoStart=开机时启动 eposctl（在托盘运行）
chinesesimplified.DriverGroup=EPOS 音效驱动（均衡器、环绕声、混响和噪声门需要它）：
chinesesimplified.EposTask=安装 EPOS 官方驱动（推荐，约 19 MB，需要管理员权限）
chinesesimplified.EqApoTask=改装 Equalizer APO（开源，约 12 MB，只提供均衡器）
chinesesimplified.NoDriverTitle=还差一个音效驱动
chinesesimplified.NoDriverText=耳机的均衡器、环绕声、混响和噪声门由 EPOS 音效驱动处理，这台电脑上还没有。%n%n驱动只随 EPOS Gaming Suite 一起提供，而 EPOS 已经不再提供下载。在下一页，安装程序可以帮你下载官方原版安装包（EPOS 签名，未经修改）并运行。%n%n装好后请保留 Gaming Suite，卸载它会把驱动一起删掉。它的软件和后台服务可以在 eposctl 里停用。%n%n没有驱动时，仍然可以查看电量、调节侧音和麦克风降噪。
chinesesimplified.Downloading=正在下载……
chinesesimplified.DownloadFailed=%1下载失败：%n%2
chinesesimplified.RunFailed=%1没有装好（代码 %2）。
chinesesimplified.DriverRunning=正在安装：%1，请在它自己的窗口里操作……
chinesesimplified.DriverDone=%1已经装好。
chinesesimplified.DriverRestart=%1已经装好，重启电脑后生效。
chinesesimplified.DriverCancelled=%1没有安装，因为它的安装过程被取消了。
chinesesimplified.DriverLater=eposctl 本身已经可以使用。想再试一次，重新运行本安装程序即可。
chinesesimplified.DriverName=EPOS 音效驱动
chinesesimplified.DeleteSettings=要同时删除 eposctl 的设置和已保存的预设吗？%n%n选“否”会保留它们，以后重新安装时还能用。

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked
Name: "autostart"; Description: "{cm:AutoStart}"; Check: IsFirstInstall
Name: "eposdriver"; Description: "{cm:EposTask}"; GroupDescription: "{cm:DriverGroup}"; Check: NeedsDriver
Name: "eqapo"; Description: "{cm:EqApoTask}"; GroupDescription: "{cm:DriverGroup}"; Check: OfferEqApo; Flags: unchecked

[Files]
Source: "..\target\release\eposctl-gui.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\eposctl.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.zh-CN.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\eposctl"; Filename: "{app}\eposctl-gui.exe"
Name: "{autodesktop}\eposctl"; Filename: "{app}\eposctl-gui.exe"; Tasks: desktopicon

[Registry]
; Keep Windows' approval state and use the same Run value as the app's setting.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "eposctl"; ValueData: """{app}\eposctl-gui.exe"" --minimized"; Check: WriteAutoStart
; The app registers its notifications here.
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\eposctl.gui"; Flags: dontcreatekey uninsdeletekey

[Run]
Filename: "{app}\eposctl-gui.exe"; Description: "{cm:LaunchProgram,eposctl}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; The app usually sits in the tray, where it would keep its own file in use.
Filename: "{app}\eposctl-gui.exe"; Parameters: "--quit"; RunOnceId: "QuitApp"

[Code]
var
  DownloadPage: TDownloadWizardPage;
  EposDownloaded, EqApoDownloaded, RestartNeeded: Boolean;
  { What became of the drivers, for the last page. }
  DriverReport: String;
  DriverMissed: Boolean;

function IsFirstInstall: Boolean;
begin
  Result := WizardForm.PrevAppDir = '';
end;

function WriteAutoStart: Boolean;
begin
  if IsFirstInstall then
    Result := WizardIsTaskSelected('autostart')
  else
    { The app can change the startup setting after an earlier install. }
    Result := RegValueExists(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'eposctl');
end;

function NeedsDriver: Boolean;
begin
  Result := not FileExists(ExpandConstant('{sys}\EAPO.dll'));
end;

function EqApoInstalled: Boolean;
begin
  Result := RegValueExists(HKLM64, 'SOFTWARE\EqualizerAPO', 'ConfigPath');
end;

{ Offer Equalizer APO only where the EPOS driver is missing and it is not there yet. }
function OfferEqApo: Boolean;
begin
  Result := NeedsDriver and (not EqApoInstalled);
end;

procedure InitializeWizard;
var
  Info: TOutputMsgWizardPage;
begin
  if NeedsDriver then
    Info := CreateOutputMsgPage(wpWelcome, CustomMessage('NoDriverTitle'), '', CustomMessage('NoDriverText'));
  DownloadPage := CreateDownloadPage(SetupMessage(msgWizardPreparing), CustomMessage('Downloading'), nil);
end;

procedure Report(Text: String; Missed: Boolean);
begin
  Log('Driver: ' + Text);
  if DriverReport <> '' then
    DriverReport := DriverReport + #13#10#13#10;
  DriverReport := DriverReport + Text;
  DriverMissed := DriverMissed or Missed;
end;

{ Download one file into the temp folder. When that fails, eposctl itself still
  installs and the last page says what is missing. }
function Fetch(Name, Url, FileName, Sha256: String): Boolean;
begin
  Result := False;
  DownloadPage.Clear;
  DownloadPage.Add(Url, FileName, Sha256);
  DownloadPage.Show;
  try
    try
      DownloadPage.Download;
      Result := True;
    except
      Report(FmtMessage(CustomMessage('DownloadFailed'), [Name, GetExceptionMessage]), True);
    end;
  finally
    DownloadPage.Hide;
  end;
end;

function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if CurPageID = wpReady then
  begin
    DriverReport := '';
    DriverMissed := False;
    if WizardIsTaskSelected('eposdriver') then
      EposDownloaded := Fetch(CustomMessage('DriverName'), '{#EposUrl}', '{#EposFile}', '{#EposSha256}');
    if WizardIsTaskSelected('eqapo') then
      EqApoDownloaded := Fetch('Equalizer APO', '{#EqApoUrl}', '{#EqApoFile}', '{#EqApoSha256}');
  end;
end;

{ Exit codes: Windows Installer's, and 1 for a cancelled Equalizer APO setup. }
function WasCancelled(Code: Integer): Boolean;
begin
  Result := (Code = 1) or (Code = 1602) or (Code = 1223);
end;

{ Run a driver's setup, wait for it, and note how it went.
  ShellExec, not Exec: both setups ask for administrator rights. }
function RunSetup(Name, FileName, Params: String): Boolean;
var
  Code: Integer;
begin
  WizardForm.StatusLabel.Caption := FmtMessage(CustomMessage('DriverRunning'), [Name]);
  Result := ShellExec('', FileName, Params, '', SW_SHOW, ewWaitUntilTerminated, Code)
    and ((Code = 0) or (Code = 3010) or (Code = 1641));
  if Result and (Code <> 0) then
    RestartNeeded := True;
  if WasCancelled(Code) then
    Report(FmtMessage(CustomMessage('DriverCancelled'), [Name]), True)
  else if not Result then
    Report(FmtMessage(CustomMessage('RunFailed'), [Name, IntToStr(Code)]), True)
  else if Code <> 0 then
    Report(FmtMessage(CustomMessage('DriverRestart'), [Name]), False)
  else
    Report(FmtMessage(CustomMessage('DriverDone'), [Name]), False);
end;

{ Before the files, because Setup asks NeedRestart right after copying them. }
procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssInstall then
  begin
    if EposDownloaded then
      RunSetup(CustomMessage('DriverName'), 'msiexec.exe', '/i "' + ExpandConstant('{tmp}\{#EposFile}') + '" /norestart');
    if EqApoDownloaded then
      RunSetup('Equalizer APO', ExpandConstant('{tmp}\{#EqApoFile}'), '');
  end;
end;

{ Offers to restart on the last page. Never restarts by itself in a silent install. }
function NeedRestart: Boolean;
begin
  Result := RestartNeeded and (not WizardSilent);
end;

{ Tell on the last page how the driver went, and move what follows down. }
procedure CurPageChanged(CurPageID: Integer);
var
  Text: String;
  Grown: Integer;
begin
  if (CurPageID <> wpFinished) or (DriverReport = '') then
    Exit;
  Text := DriverReport;
  if DriverMissed then
    Text := Text + #13#10#13#10 + CustomMessage('DriverLater');
  Grown := WizardForm.FinishedLabel.Height;
  WizardForm.FinishedLabel.Caption := Text;
  WizardForm.FinishedLabel.AdjustHeight;
  Grown := WizardForm.FinishedLabel.Height - Grown;
  WizardForm.RunList.Hide;
  WizardForm.RunList.Top := WizardForm.RunList.Top + Grown;
  WizardForm.YesRadio.Top := WizardForm.YesRadio.Top + Grown;
  WizardForm.NoRadio.Top := WizardForm.NoRadio.Top + Grown;
  if not RestartNeeded then
    WizardForm.RunList.Show;
end;

{ Also remove the autostart value when the app set it itself, and ask about the
  settings. A silent uninstall keeps them. }
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Settings: String;
begin
  if CurUninstallStep <> usPostUninstall then
    Exit;
  RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'eposctl');
  Settings := ExpandConstant('{userappdata}\eposctl');
  if DirExists(Settings) and (not UninstallSilent) then
    if MsgBox(CustomMessage('DeleteSettings'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      DelTree(Settings, True, True, True);
end;
