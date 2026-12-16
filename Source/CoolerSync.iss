; SPDX-License-Identifier: MPL-2.0
#define Product "CoolerSync"
#define Preview "CoolerSync Preview"
#define Version "1.0.0-beta.1"
#define Bin "CoolerSync.exe"
#define Launcher "CoolerSync.Startup.exe"
#define BinHash GetSHA256OfFile(SourcePath + "app\" + Bin)
[Setup]
AppId={{F377B481-945D-4FBD-8C9E-3BFDC8399B9D}
AppName={#Product}
AppVersion={#Version}
AppVerName=CoolerSync {#Version}
AppPublisher=Wisemind Projects
AppPublisherURL=https://github.com/Wisemind-Projects/coolersync
VersionInfoDescription=CoolerSync Setup
VersionInfoProductName=CoolerSync
VersionInfoVersion=1.0.0.1
VersionInfoProductVersion=1.0.0.1
MinVersion=10.0
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
DefaultGroupName={#Product}
DisableProgramGroupPage=yes
DisableDirPage=yes
UsePreviousAppDir=no
UsePreviousGroup=no
UsePreviousTasks=yes
UsePreviousLanguage=no
ShowLanguageDialog=no
LanguageDetectionMethod=none
DisableWelcomePage=no
DisableReadyPage=no
CloseApplications=no
RestartApplications=no
RestartIfNeededByRun=no
AllowCancelDuringInstall=no
UninstallDisplayIcon={app}\{#Bin}
UninstallDisplayName={#Product}
SetupIconFile=app\assets\CoolerSync-Icon.ico
WizardStyle=modern dark
WizardImageFile=Sidebar.bmp
WizardSmallImageFile=Header.png
WizardImageStretch=yes
WizardSizePercent=115,115
Compression=lzma2/max
SolidCompression=yes
SetupLogging=no
OutputDir=build
#ifdef Smoke
PrivilegesRequired=lowest
DefaultDirName={src}\Sandbox
OutputBaseFilename=Test-CoolerSync
Uninstallable=yes
CreateUninstallRegKey=no
#else
PrivilegesRequired=admin
DefaultDirName={code:InstallFolder}
AppMutex={code:InstalledAppMutex}
OutputBaseFilename=CoolerSync-Setup-{#Version}
#endif

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ptBR"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Messages]
en.WelcomeLabel1=Install CoolerSync
ptBR.WelcomeLabel1=Instalar o CoolerSync
en.WelcomeLabel2=Monitor your PC and send readings to a Husky water cooler with an AA88:8666 USB display.%n%nCoolerSync is an independent, unofficial project. Neither Husky nor KaBuM! sponsors, approves or operates it. All trademarks belong to their respective owners.%n%nCoolerSync detects sensors automatically. Setup can download and install the optional PawnIO driver if it is missing.%n%nIf you just removed an older cooler app, restart Windows before sending readings.
ptBR.WelcomeLabel2=Monitore o PC e envie leituras ao visor USB AA88:8666 de um water cooler Husky.%n%nO CoolerSync é um projeto independente e não oficial, sem vínculo, patrocínio ou aprovação da Husky ou do KaBuM! Todas as marcas pertencem aos seus titulares.%n%nO CoolerSync detecta sensores automaticamente. O instalador pode baixar e instalar o driver opcional PawnIO se ele estiver ausente.%n%nSe acabou de remover um app antigo do cooler, reinicie o Windows antes de enviar leituras.
en.SetupAppRunningError=Right-click the blue drop in the system tray and choose “Exit CoolerSync”. Click OK to continue.
ptBR.SetupAppRunningError=Clique com o botão direito na gota azul da bandeja do Windows e escolha “Sair do CoolerSync”. Clique em OK para continuar.
en.UninstallAppRunningError=Exit CoolerSync from the system tray before continuing.
ptBR.UninstallAppRunningError=Encerre o CoolerSync pela bandeja do Windows antes de continuar.
en.SelectTasksLabel2=Choose how CoolerSync starts. Startup adds a per-user entry and an on-demand task that runs the dashboard with administrator rights. Enable only one version at login.
ptBR.SelectTasksLabel2=Escolha como o CoolerSync inicia. Ative apenas uma versão no login. Saia de outros painéis antes de usar o CoolerSync.
en.FinishedHeadingLabel=CoolerSync is ready
ptBR.FinishedHeadingLabel=O CoolerSync está pronto
en.FinishedLabel=Click the blue drop in the system tray to open CoolerSync. Right-click it to exit.%n%nUse the language menu at the top of the dashboard to switch between English and Portuguese.
ptBR.FinishedLabel=Clique na gota azul da bandeja do Windows para abrir o CoolerSync. Use o botão direito para sair.%n%nEscolha Português ou English no menu de idiomas na parte superior do painel.

[CustomMessages]
en.Desktop=Create a desktop shortcut
ptBR.Desktop=Criar um atalho na área de trabalho
en.Shortcuts=Shortcuts
ptBR.Shortcuts=Atalhos
en.Startup=Startup
ptBR.Startup=Inicialização
en.Login=Start CoolerSync in the tray (manage in Settings > Apps > Startup)
ptBR.Login=Iniciar o CoolerSync na bandeja (gerencie em Configurações > Aplicativos > Inicialização)
en.Display=USB display
ptBR.Display=Visor USB
en.Send=Send readings automatically after validating sensors at launch
ptBR.Send=Enviar leituras automaticamente após validar os sensores ao iniciar
en.Monitor=Monitor only
ptBR.Monitor=Somente monitor
en.Guide=User guide
ptBR.Guide=Guia do aplicativo
en.Launch=Launch CoolerSync now
ptBR.Launch=Abrir o CoolerSync agora

[Tasks]
Name: "desktopicon"; Description: "{cm:Desktop}"; GroupDescription: "{cm:Shortcuts}"; Flags: unchecked
Name: "login"; Description: "{cm:Login}"; GroupDescription: "{cm:Startup}"; Flags: unchecked
Name: "send"; Description: "{cm:Send}"; GroupDescription: "{cm:Display}"; Flags: unchecked

[Files]
Source: "app\{#Bin}"; DestDir: "{app}"; Flags: ignoreversion; Check: NeedsAppCopy
Source: "app\{#Launcher}"; DestDir: "{app}"; Flags: ignoreversion
Source: "app\*.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "app\CoolerSync.exe.config"; DestDir: "{app}"; Flags: ignoreversion
Source: "notices\*"; DestDir: "{app}\Components\Libraries"; Flags: ignoreversion recursesubdirs
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "Guide.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "app\assets\*-OFL.txt"; DestDir: "{app}\Components\Fonts"; Flags: ignoreversion

#ifndef Smoke
[Icons]
Name: "{commonprograms}\{#Product}\{#Product}"; Filename: "{app}\{#Bin}"; Parameters: "{code:LaunchArgs}"; WorkingDir: "{app}"
Name: "{commonprograms}\{#Product}\{cm:Monitor}"; Filename: "{app}\{#Bin}"; Parameters: "--monitor"; WorkingDir: "{app}"
Name: "{commonprograms}\{#Product}\{cm:Guide}"; Filename: "{app}\Guide.txt"
Name: "{commondesktop}\{#Product}"; Filename: "{app}\{#Bin}"; Parameters: "{code:LaunchArgs}"; WorkingDir: "{app}"; Tasks: desktopicon

[InstallDelete]
; Retire only the preview shortcuts that still point to this installation.
Type: files; Name: "{commondesktop}\{#Preview}.lnk"; Check: PreviewShortcut('{commondesktop}\{#Preview}.lnk', '{#Bin}')
Type: files; Name: "{commonprograms}\{#Preview}\{#Preview}.lnk"; Check: PreviewShortcut('{commonprograms}\{#Preview}\{#Preview}.lnk', '{#Bin}')
Type: files; Name: "{commonprograms}\{#Preview}\Monitor only.lnk"; Check: PreviewShortcut('{commonprograms}\{#Preview}\Monitor only.lnk', '{#Bin}')
Type: files; Name: "{commonprograms}\{#Preview}\Somente monitor.lnk"; Check: PreviewShortcut('{commonprograms}\{#Preview}\Somente monitor.lnk', '{#Bin}')
Type: files; Name: "{commonprograms}\{#Preview}\User guide.lnk"; Check: PreviewShortcut('{commonprograms}\{#Preview}\User guide.lnk', 'Guide.txt')
Type: files; Name: "{commonprograms}\{#Preview}\Guia do aplicativo.lnk"; Check: PreviewShortcut('{commonprograms}\{#Preview}\Guia do aplicativo.lnk', 'Guide.txt')
Type: dirifempty; Name: "{commonprograms}\{#Preview}"; Check: PreviewUpgrade
Type: files; Name: "{commondesktop}\{#Product}.lnk"; Tasks: not desktopicon

[Run]
Filename: "{app}\{#Bin}"; Parameters: "{code:LaunchArgs}"; WorkingDir: "{app}"; Description: "{cm:Launch}"; Flags: nowait postinstall skipifsilent runascurrentuser; Check: LaunchNow

[UninstallDelete]
Type: files; Name: "{app}\status.json"
Type: files; Name: "{app}\status.json.tmp"
#endif

[Code]
var
  StartupFailed: Boolean;
const
  JobName = 'CoolerSync - Dashboard (F377B481)';
  JobTag = 'CoolerSync / F377B481-945D-4FBD-8C9E-3BFDC8399B9D';
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';

function InstallFolder(Param: string): string;
var Previous, Legacy: string;
begin
  Result := ExpandConstant('{autopf64}\{#Product}');
  Legacy := ExpandConstant('{autopf64}\{#Preview}');
  { Keep the preview path only for this product's existing installation. }
  if RegQueryStringValue(HKLM64, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{F377B481-945D-4FBD-8C9E-3BFDC8399B9D}_is1', 'InstallLocation', Previous) and
     (CompareText(RemoveBackslashUnlessRoot(Previous), Legacy) = 0) then
    Result := Legacy;
end;

function PreviewUpgrade: Boolean;
begin
  Result := CompareText(ExpandConstant('{app}'), ExpandConstant('{autopf64}\{#Preview}')) = 0;
end;

function PreviewShortcut(Link, Target: string): Boolean;
var Shell, Shortcut: Variant;
begin
  Result := False;
  if not PreviewUpgrade then exit;
  Link := ExpandConstant(Link);
  if not FileExists(Link) then exit;
  try
    Shell := CreateOleObject('WScript.Shell');
    Shortcut := Shell.CreateShortcut(Link);
    Result := CompareText(Shortcut.TargetPath, ExpandConstant('{app}\') + Target) = 0;
  except
    Log('Could not verify preview shortcut. Leaving it unchanged.');
  end;
end;

function Localized(EnglishText, PortugueseText: string): string;
begin
  if ActiveLanguage = 'ptBR' then Result := PortugueseText else Result := EnglishText;
end;

#include "Legacy.iss"
#include "PawnIO.iss"

function NeedsAppCopy: Boolean;
var Exe: string;
begin
  Result := True;
#ifndef Smoke
  Exe := InstallFolder('') + '\{#Bin}';
  if FileExists(Exe) then
    Result := CompareText(GetSHA256OfFile(Exe),'{#BinHash}') <> 0;
#endif
end;

function InstalledAppMutex(Param: string): string;
begin
  { No executable is replaced on a settings-only repair. }
  Result := 'Local\CoolerSync_Desktop_8666';
  if not IsUninstaller then
    if not FileExists(InstallFolder('') + '\{#Bin}') or not NeedsAppCopy then
      Result := '';
end;
function LaunchArgs(Param: string): string;
begin
  Result := '';
  if WizardIsTaskSelected('send') then Result := '--send';
end;

function InitializeSetup(): Boolean;
var Net: Cardinal;
begin
  Result := RegQueryDWordValue(HKLM64, 'SOFTWARE\Microsoft\NET Framework Setup\NDP\v4\Full', 'Release', Net) and (Net >= 528040);
  if not Result then SuppressibleMsgBox(Localized('CoolerSync requires .NET Framework 4.8 or later.','O CoolerSync requer o .NET Framework 4.8 ou posterior.'), mbError, MB_OK, IDOK);
end;

procedure InitializeWizard;
begin
  CheckLegacy;
  InitializePawnPage;
  WizardForm.WelcomeLabel1.Font.Color := $00FFD400;
  WizardForm.FinishedHeadingLabel.Font.Color := $00FFD400;
end;

function PrepareToInstall(var NeedsRestart: Boolean): string;
begin
  Result := '';
#ifndef Smoke
  if CompareText(RemoveBackslashUnlessRoot(ExpandConstant('{app}')),InstallFolder('')) <> 0 then
    Result := 'Use the default folder in Program Files.'
  else begin
    CheckLegacy;
    Result := InstallPawn;
  end;
#else
  TestLegacy;
  TestPawn;
#endif
end;

procedure ConfigureLogin(Enable: Boolean; DryRun: Boolean);
var Service, Folder, Existing, Definition, Action, Principal, Settings, Registered: Variant;
    Account, Params, Xml, Command, Previous, RunName: string; Found, JobEnabled, OwnedRun: Boolean;
    LogonMode, Level, TaskFlags, FirstItem, RC, TriggerCount: Integer;
    XmlPath, Cmd, Diagnostic: string;
    FileSystem, TaskFile: Variant;
    I: Integer;
    Output: TExecOutput;
begin
  Command := '"' + ExpandConstant('{app}\{#Launcher}') + '"';
  { Retain the operating system's enabled/disabled state across upgrades. }
  RunName := '{#Product}';
  if PreviewUpgrade then
    RunName := '{#Preview}';
  OwnedRun := False;
  if not DryRun and RegValueExists(HKCU,RunKey,RunName) then begin
    OwnedRun := RegQueryStringValue(HKCU,RunKey,RunName,Previous) and
                (CompareText(Previous,Command) = 0);
    if Enable and not OwnedRun then
      RaiseException(Localized('A different startup entry already uses the name CoolerSync.',
        'Outro item de inicialização já usa o nome CoolerSync.'));
  end;
  Service := CreateOleObject('Schedule.Service');
  Service.Connect();
  Folder := Service.GetFolder('\');
  Found := False;
  try
    Existing := Folder.GetTask(JobName);
    Found := True;
  except
    Log('Previous startup task missing or unavailable.');
  end;
  if Found then begin
    if Existing.Definition.RegistrationInfo.Description <> JobTag then
      RaiseException(Localized('A different task already uses this name. Setup left it unchanged.','Outra tarefa já usa esse nome. Ela foi preservada.'));
  end;
  if not Enable then begin
    if OwnedRun and not RegDeleteValue(HKCU,RunKey,RunName) then
      RaiseException(Localized('Could not remove the startup entry.','Não foi possível remover a entrada de inicialização.'));
    if Found and not DryRun then Folder.DeleteTask(JobName, 0);
    exit;
  end;
  Account := GetEnv('USERDOMAIN') + '\' + GetUserNameString;
  Definition := Service.NewTask(0);
  Definition.RegistrationInfo.Description := JobTag;
  Definition.RegistrationInfo.Author := 'CoolerSync';
  Principal := Definition.Principal;
  Principal.UserId := Account;
  Principal.LogonType := 3;
  Principal.RunLevel := 1;
  Settings := Definition.Settings;
  Settings.Enabled := True;
  Settings.AllowDemandStart := True;
  Settings.ExecutionTimeLimit := 'PT0S';
  Settings.DisallowStartIfOnBatteries := False;
  Settings.StopIfGoingOnBatteries := False;
  Settings.MultipleInstances := 2;
  { Only Windows Startup Apps initiates a login launch. The task is on demand
    so disabling the Windows entry also disables automatic startup on upgrades. }
  Action := Definition.Actions.Create(0);
  Action.Path := ExpandConstant('{app}\{#Bin}');
  Action.WorkingDirectory := ExpandConstant('{app}');
  Params := Trim(LaunchArgs('') + ' --tray');
  Action.Arguments := Params;
  Xml := Definition.XmlText;
  { Validate in memory first. Registration uses the Windows scheduler CLI so
    that the native error message is available on failure. }
  LogonMode := 3;
  TaskFlags := 1;
  if Pos('CoolerSync.exe',Xml) = 0 then RaiseException('Invalid task definition.');
  Registered := Folder.RegisterTask(JobName,Xml,TaskFlags,Account,Unassigned,LogonMode,Unassigned);
  Log('Windows validated the task definition. Arguments: ' + Params);
  XmlPath := ExpandConstant('{tmp}\CoolerSync-Logon.xml');
  { Preserve Task Scheduler's UTF-16 XML declaration and write a matching BOM. }
  FileSystem := CreateOleObject('Scripting.FileSystemObject');
  TaskFile := FileSystem.CreateTextFile(XmlPath,True,True);
  try
    try
      TaskFile.Write(Xml);
    finally
      TaskFile.Close();
    end;
    if DryRun then begin
#ifdef Smoke
      if not FileCopy(XmlPath,ExpandConstant('{src}\Check-Login.xml'),False) then
        RaiseException('Unable to export test XML.');
#endif
    end else begin
      Cmd := '/Create /TN "' + JobName + '" /XML "' + XmlPath + '"';
      if Found then Cmd := Cmd + ' /F';
      if not ExecAndCaptureOutput(ExpandConstant('{sys}\schtasks.exe'),Cmd,'',SW_HIDE,
          ewWaitUntilTerminated,RC,Output) then RaiseException(SysErrorMessage(RC));
      if RC <> 0 then begin
        Diagnostic := 'Task Scheduler (' + IntToStr(RC) + ')';
        for I := 0 to GetArrayLength(Output.StdErr)-1 do
          Diagnostic := Diagnostic + ' ' + Output.StdErr[I];
        RaiseException(Diagnostic);
      end;
    end;
  finally
    DeleteFile(XmlPath);
  end;
  if DryRun then JobEnabled := Settings.Enabled
  else begin
    Log('Reading the saved task.');
    Registered := Folder.GetTask(JobName);
    Definition := Registered.Definition;
    JobEnabled := Registered.Enabled;
  end;
  FirstItem := 1;
  Action := Definition.Actions.Item(FirstItem);
  TriggerCount := Definition.Triggers.Count;
  Principal := Definition.Principal;
  LogonMode := Principal.LogonType;
  Level := Principal.RunLevel;
  Xml := Definition.XmlText;
  if not JobEnabled or (TriggerCount <> 0) or (Pos('<LogonTrigger',Xml) <> 0) or
     (LogonMode <> 3) or (Level <> 1) or
     (CompareText(Action.Path,ExpandConstant('{app}\{#Bin}')) <> 0) or
     (CompareText(Action.WorkingDirectory,ExpandConstant('{app}')) <> 0) or
     (CompareText(Action.Arguments,Params) <> 0) then
    RaiseException(Localized('Windows did not save the requested sign-in settings.',
      'O Windows não salvou as configurações solicitadas de inicialização.'));
  Log('Verified on-demand task with zero triggers. Arguments: ' + Params);
  if DryRun then exit;
  { Leave an existing Windows toggle alone, including user-disabled entries. }
  if not OwnedRun then
    if not RegWriteStringValue(HKCU,RunKey,RunName,Command) then
      RaiseException(Localized('Cannot add CoolerSync to Startup Apps.',
        'Não foi possível adicionar o CoolerSync aos aplicativos de inicialização.'));
  if not RegQueryStringValue(HKCU,RunKey,RunName,Previous) or (CompareText(Previous,Command) <> 0) then
    RaiseException(Localized('Startup entry not found.','Entrada de inicialização ausente.'));
  Log('Verified CoolerSync in Windows Startup Apps.');
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep <> ssPostInstall then exit;
#ifdef Smoke
  ConfigureLogin(True,True);
  Log('QA: Files extracted without registering tasks, creating shortcuts, installing drivers or starting the app.');
#else
  try
    ConfigureLogin(WizardIsTaskSelected('login'),False);
  except
    StartupFailed := True;
    Log('CoolerSync startup configuration failed: ' + GetExceptionMessage);
    SuppressibleMsgBox(Localized('The app is installed, but setup could not configure startup. ','O aplicativo foi instalado, mas não foi possível configurar a inicialização. ') + GetExceptionMessage + Localized(' Use the Start menu shortcut.',' Use o atalho no menu Iniciar.'),mbInformation,MB_OK,IDOK);
  end;
#endif
end;

function GetCustomSetupExitCode: Integer;
begin
  if StartupFailed then Result := 20 else Result := 0;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
#ifndef Smoke
  if CurUninstallStep = usUninstall then begin
    try
      ConfigureLogin(False,False);
    except
      SuppressibleMsgBox(Localized('Check the CoolerSync startup task in Task Scheduler. ','Verifique a tarefa do CoolerSync no Agendador de Tarefas. ') + GetExceptionMessage,mbInformation,MB_OK,IDOK);
    end;
  end;
#endif
end;
