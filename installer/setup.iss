#define AppName "Perdanga Uninstaller"
#define AppVersion "1.0"
#define AppPublisher "Perdanga Software"
#define AppURL "https://github.com/PerdangaSoftware/Perdanga-Uninstaller"
#define AppExeName "PerdangaUninstaller.exe"

[Setup]
AppId={{8E9A7F32-4C1B-4D8A-9E2F-3B7D5A1C0E48}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}
AppUpdatesURL={#AppURL}
VersionInfoVersion={#AppVersion}.0.0
VersionInfoCompany={#AppPublisher}
VersionInfoDescription={#AppName} Setup
VersionInfoProductName={#AppName}
VersionInfoProductVersion={#AppVersion}.0.0
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
AllowNoIcons=yes
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=PerdangaUninstaller_Setup
SetupIconFile=..\assets\ico\perdanga_uninstaller.ico
UninstallDisplayIcon={app}\{#AppExeName}
WizardImageFile=..\assets\logo\wizard_banner.bmp
WizardSmallImageFile=..\assets\logo\logo_small.bmp
WizardStyle=modern
ShowLanguageDialog=yes
Compression=lzma2/ultra64
SolidCompression=yes
CloseApplications=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[Messages]
english.FinishedHeadingLabel=Perdanga Forever!
russian.FinishedHeadingLabel=Перданга Навсегда!

[CustomMessages]
english.CreateDesktopIcon=Create a &desktop shortcut
russian.CreateDesktopIcon=Создать значок на &рабочем столе
english.LaunchApp=Launch {#AppName}
russian.LaunchApp=Запустить {#AppName}
english.DownloadingDotNet=Downloading .NET 8 Desktop Runtime (x64)...
russian.DownloadingDotNet=Загрузка .NET 8 Desktop Runtime (x64)...
english.InstallingDotNet=Installing .NET 8 Desktop Runtime (x64)...
russian.InstallingDotNet=Установка .NET 8 Desktop Runtime (x64)...
english.DotNetDownloadFailed=Failed to download .NET 8 Desktop Runtime (x64).%n%nCheck your internet connection and try again.
russian.DotNetDownloadFailed=Не удалось скачать .NET 8 Desktop Runtime (x64).%n%nПроверьте подключение к интернету и попробуйте снова.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\release\PerdangaUninstaller.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\release\PerdangaBridge.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\release\StoreAppHelper.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\ico\perdanga_uninstaller.ico"; DestDir: "{app}\assets"; Flags: ignoreversion
Source: "..\assets\logo\perdanga_uninstaller.png"; DestDir: "{app}\assets"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}\Licenses"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\THIRD-PARTY-LICENSES.txt"; DestDir: "{app}\Licenses"; DestName: "LICENSE-APACHE.txt"; Flags: ignoreversion

[Dirs]
Name: "{app}\Cache"; Permissions: users-modify

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExeName}"; IconFilename: "{app}\assets\perdanga_uninstaller.ico"
Name: "{group}\{cm:UninstallProgram,{#AppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; IconFilename: "{app}\assets\perdanga_uninstaller.ico"; Tasks: desktopicon

[Run]
Filename: "{tmp}\windowsdesktop-runtime-8-win-x64.exe"; Parameters: "/install /passive /norestart"; StatusMsg: "{cm:InstallingDotNet}"; Check: NeedsDotNetInstall; Flags: waituntilterminated
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchApp}"; Flags: nowait postinstall skipifsilent shellexec

[UninstallDelete]
Type: files; Name: "{app}\InfoCache.xml"
Type: filesandordirs; Name: "{app}\Cache"
Type: filesandordirs; Name: "{app}\Licenses"
Type: filesandordirs; Name: "{app}\assets"

[Code]
const
  COLOR_BG_DARK    = $1A1614;
  COLOR_SURFACE    = $241E1B;
  COLOR_ACCENT     = $F58925;
  COLOR_SAGE       = $A8998F;
  COLOR_TEXT_WHITE = $F5F2F0;
  COLOR_MUTED      = $6B615A;

var
  FooterLink: TNewStaticText;
  DownloadPage: TDownloadWizardPage;
  DotNetDownloaded: Boolean;

procedure FooterLinkClick(Sender: TObject);
var
  ErrorCode: Integer;
begin
  ShellExec('open', '{#AppURL}', '', '', SW_SHOWNORMAL, ewNoWait, ErrorCode);
end;

procedure StyleControlsDark;
var
  I: Integer;
  Ctrl: TControl;
begin
  for I := 0 to WizardForm.ControlCount - 1 do
  begin
    Ctrl := WizardForm.Controls[I];
    if Ctrl is TNewStaticText then
    begin
      TNewStaticText(Ctrl).Color := COLOR_BG_DARK;
      TNewStaticText(Ctrl).Font.Color := COLOR_TEXT_WHITE;
    end;
  end;

  WizardForm.WelcomeLabel1.Color := COLOR_BG_DARK;
  WizardForm.WelcomeLabel1.Font.Color := COLOR_TEXT_WHITE;
  WizardForm.WelcomeLabel1.Font.Style := [fsBold];
  WizardForm.WelcomeLabel2.Color := COLOR_BG_DARK;
  WizardForm.WelcomeLabel2.Font.Color := COLOR_SAGE;

  WizardForm.FinishedHeadingLabel.Color := COLOR_BG_DARK;
  WizardForm.FinishedHeadingLabel.Font.Color := COLOR_ACCENT;
  WizardForm.FinishedHeadingLabel.Font.Style := [fsBold];
  WizardForm.FinishedLabel.Color := COLOR_BG_DARK;
  WizardForm.FinishedLabel.Font.Color := COLOR_SAGE;

  WizardForm.PageNameLabel.Color := COLOR_SURFACE;
  WizardForm.PageNameLabel.Font.Color := COLOR_TEXT_WHITE;
  WizardForm.PageNameLabel.Font.Style := [fsBold];
  WizardForm.PageDescriptionLabel.Color := COLOR_SURFACE;
  WizardForm.PageDescriptionLabel.Font.Color := COLOR_SAGE;

  WizardForm.SelectDirLabel.Font.Color := COLOR_TEXT_WHITE;
  WizardForm.SelectDirBrowseLabel.Font.Color := COLOR_SAGE;
  WizardForm.DiskSpaceLabel.Font.Color := COLOR_SAGE;
  WizardForm.DirEdit.Color := COLOR_SURFACE;
  WizardForm.DirEdit.Font.Color := COLOR_TEXT_WHITE;

  WizardForm.SelectTasksLabel.Font.Color := COLOR_TEXT_WHITE;
  WizardForm.TasksList.Color := COLOR_BG_DARK;
  WizardForm.TasksList.Font.Color := COLOR_TEXT_WHITE;

  WizardForm.ReadyLabel.Font.Color := COLOR_TEXT_WHITE;
  WizardForm.ReadyMemo.Color := COLOR_SURFACE;
  WizardForm.ReadyMemo.Font.Color := COLOR_TEXT_WHITE;

  WizardForm.StatusLabel.Font.Color := COLOR_TEXT_WHITE;
  WizardForm.FilenameLabel.Font.Color := COLOR_SAGE;

  WizardForm.RunList.Color := COLOR_BG_DARK;
  WizardForm.RunList.Font.Color := COLOR_TEXT_WHITE;
end;

procedure InitializeWizard;
begin
  WizardForm.Color := COLOR_BG_DARK;
  WizardForm.Font.Name := 'Segoe UI';
  WizardForm.Font.Color := COLOR_TEXT_WHITE;

  WizardForm.InnerPage.Color := COLOR_BG_DARK;
  WizardForm.MainPanel.Color := COLOR_SURFACE;
  WizardForm.Bevel.Visible := False;
  WizardForm.Bevel1.Visible := False;
  WizardForm.BeveledLabel.Visible := False;
  WizardForm.WelcomePage.Color := COLOR_BG_DARK;
  WizardForm.FinishedPage.Color := COLOR_BG_DARK;
  WizardForm.SelectDirPage.Color := COLOR_BG_DARK;
  WizardForm.SelectTasksPage.Color := COLOR_BG_DARK;
  WizardForm.ReadyPage.Color := COLOR_BG_DARK;
  WizardForm.InstallingPage.Color := COLOR_BG_DARK;

  StyleControlsDark;

  FooterLink := TNewStaticText.Create(WizardForm);
  FooterLink.Parent := WizardForm;
  FooterLink.Caption := 'Developed by Perdanga Software  •  GitHub';
  FooterLink.Font.Name := 'Segoe UI';
  FooterLink.Font.Size := 8;
  FooterLink.Font.Color := COLOR_MUTED;
  FooterLink.Color := COLOR_BG_DARK;
  FooterLink.Cursor := crHand;
  FooterLink.Left := ScaleX(18);
  FooterLink.Top := WizardForm.NextButton.Top + ScaleY(4);
  FooterLink.OnClick := @FooterLinkClick;

  DownloadPage := CreateDownloadPage(SetupMessage(msgWizardPreparing), CustomMessage('DownloadingDotNet'), nil);
  DownloadPage.ShowBaseNameInsteadOfUrl := True;
  DownloadPage.Surface.Color := COLOR_BG_DARK;
  DownloadPage.Msg1Label.Font.Color := COLOR_TEXT_WHITE;
  DownloadPage.Msg2Label.Font.Color := COLOR_SAGE;
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  StyleControlsDark;
end;

procedure KillRunningProcesses;
var
  ResultCode: Integer;
begin
  Exec('taskkill.exe', '/F /IM PerdangaUninstaller.exe /T', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Exec('taskkill.exe', '/F /IM PerdangaBridge.exe /T', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Exec('taskkill.exe', '/F /IM StoreAppHelper.exe /T', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  KillRunningProcesses;
  Result := '';
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    KillRunningProcesses;
end;

function HasDotNet8Desktop: Boolean;
var
  FindRec: TFindRec;
  SearchPath: String;
begin
  Result := False;
  SearchPath := ExpandConstant('{commonpf64}\dotnet\shared\Microsoft.WindowsDesktop.App\8.*');
  if FindFirst(SearchPath, FindRec) then
  begin
    try
      repeat
        if (FindRec.Attributes and FILE_ATTRIBUTE_DIRECTORY) <> 0 then
        begin
          Result := True;
          Break;
        end;
      until not FindNext(FindRec);
    finally
      FindClose(FindRec);
    end;
  end;
end;

function NeedsDotNetInstall: Boolean;
begin
  Result := (not HasDotNet8Desktop) and DotNetDownloaded;
end;

function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if (CurPageID = wpReady) and (not HasDotNet8Desktop) then
  begin
    DotNetDownloaded := False;
    DownloadPage.Clear;
    DownloadPage.Add('https://aka.ms/dotnet/8.0/windowsdesktop-runtime-win-x64.exe', 'windowsdesktop-runtime-8-win-x64.exe', '');
    DownloadPage.Show;
    try
      try
        DownloadPage.Download;
        DotNetDownloaded := True;
        Result := True;
      except
        if not DownloadPage.AbortedByUser then
          MsgBox(CustomMessage('DotNetDownloadFailed') + #13#10 + GetExceptionMessage, mbCriticalError, MB_OK);
        Result := False;
      end;
    finally
      DownloadPage.Hide;
    end;
  end;
end;
