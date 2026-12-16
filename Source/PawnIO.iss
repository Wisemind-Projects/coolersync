{ SPDX-License-Identifier: MPL-2.0 }
{ The official setup is fetched only after interactive consent. Keep the }
{ upstream signature intact and allow only this exact release. }
const
  PawnURL = 'https://github.com/namazso/PawnIO.Setup/releases/download/2.2.0/PawnIO_setup.exe';
  PawnHash = '1f519a22e47187f70a1379a48ca604981c4fcf694f4e65b734aaa74a9fba3032';
  PawnFile = 'PawnIO_setup.exe';
  PawnService = 'SYSTEM\CurrentControlSet\Services\PawnIO';
  PawnKey = 'SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO';
  PawnMissing = 0;
  PawnPresent = 1;
  PawnUnknown = 2;
var
  PawnPage: TInputOptionWizardPage;
  PawnDownload: TDownloadWizardPage;
  PawnReady, PawnAttempted: Boolean;

function PawnState: Integer;
var Path: string; MS, LS: Cardinal;
begin
  Result := PawnMissing;
  if not RegKeyExists(HKLM64, PawnService) and not RegKeyExists(HKLM64, PawnKey) then exit;
  Result := PawnUnknown;
  if not RegQueryStringValue(HKLM64, PawnService, 'ImagePath', Path) then exit;
  if Pos('\systemroot\', Lowercase(Path)) = 1 then
    Path := ExpandConstant('{win}\') + Copy(Path,13,Length(Path));
  if not FileExists(Path) then exit;
  if GetVersionNumbers(Path, MS, LS) and (MS >= $00020002) then Result := PawnPresent;
end;

procedure InitializePawnPage;
begin
  PawnPage := CreateInputOptionPage(wpSelectTasks,
    Localized('Hardware sensors','Sensores de hardware'),
    Localized('Choose whether to install the optional PawnIO driver.','Escolha se deseja instalar o driver opcional PawnIO.'),
    Localized('PawnIO can provide CPU and motherboard temperatures and fan speeds. Setup downloads the signed driver from GitHub and verifies it before installation. Other programs can also use it.',
      'O PawnIO permite ler temperaturas da CPU e da placa-mãe e a rotação das ventoinhas. O instalador baixa o driver assinado do GitHub e verifica o arquivo antes de instalá-lo. Outros programas também podem usá-lo.') + #13#10#13#10 +
    Localized('Without it, some sensors may be missing. The USB display needs all eight readings.',
      'Sem ele, alguns sensores podem ficar indisponíveis. O visor USB precisa das oito leituras.'),
    True, False);
  PawnPage.Add(Localized('Download and install PawnIO 2.2.0 (recommended, 3.3 MB)',
    'Baixar e instalar o PawnIO 2.2.0 (recomendado, 3,3 MB)'));
  PawnPage.Add(Localized('Continue without installing PawnIO','Continuar sem instalar o PawnIO'));
  PawnPage.SelectedValueIndex := 1;
  PawnDownload := CreateDownloadPage(Localized('Downloading PawnIO','Baixando o PawnIO'),
    Localized('Verifying the official installer from namazso/PawnIO.Setup.',
    'Verificando o instalador oficial de namazso/PawnIO.Setup.'),nil);
  PawnDownload.ShowBaseNameInsteadOfUrl := True;
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := (PageID = PawnPage.ID) and (WizardSilent or (PawnState <> PawnMissing));
end;

function WantPawn(State: Integer; Silent, OptedIn: Boolean): Boolean;
begin
  Result := (State = PawnMissing) and not Silent and OptedIn;
end;

function UpdateReadyMemo(Space, NewLine, MemoUserInfoInfo, MemoDirInfo, MemoTypeInfo,
  MemoComponentsInfo, MemoGroupInfo, MemoTasksInfo: string): string;
var Info, Advice: string;
begin
  case PawnState of
    PawnPresent: Info := Localized('PawnIO detected. The existing driver will be kept.',
      'PawnIO detectado. O driver atual será mantido.');
    PawnUnknown: Info := Localized('Existing PawnIO installation could not be verified. Check it in Windows Settings. Some readings may be missing.',
      'Não foi possível verificar a instalação existente do PawnIO. Confira os aplicativos instalados no Windows. Algumas leituras podem faltar.');
  else
    if not WizardSilent and (PawnPage.SelectedValueIndex = 0) then
      Info := Localized('Download and install PawnIO 2.2.0 from GitHub.','Baixar e instalar o PawnIO 2.2.0 do GitHub.')
    else
      Info := Localized('Skip PawnIO. Some readings may be unavailable.','Ignorar o PawnIO. Algumas leituras podem ficar indisponíveis.');
  end;
  Advice := LegacyAdvice(LegacyActive,LegacyFound,LegacyUnknown);
  Result := MemoDirInfo + NewLine + NewLine + MemoTasksInfo + NewLine + NewLine + Info;
  if Advice <> '' then Result := Advice + NewLine + NewLine + Result;
end;

function ValidPawnFile(Path: string): Boolean;
begin
  Result := FileExists(Path) and (CompareText(GetSHA256OfFile(Path), PawnHash) = 0);
end;

procedure FetchPawn;
begin
  PawnDownload.Clear;
  PawnDownload.Add(PawnURL,PawnFile,PawnHash);
  PawnDownload.Show;
  try
    PawnDownload.Download;
  finally
    PawnDownload.Hide;
  end;
end;

function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if CurPageID <> wpReady then exit;
  PawnReady := False;
  if not WantPawn(PawnState,WizardSilent,PawnPage.SelectedValueIndex = 0) then exit;
  try
    FetchPawn;
    PawnReady := True;
  except
    Log('PawnIO download failed: ' + GetExceptionMessage);
    if PawnDownload.AbortedByUser then begin Result := False; exit; end;
    Result := MsgBox(Localized('Could not download or verify PawnIO. Continue with limited monitoring? Choose No to retry.',
      'Não foi possível baixar ou verificar o PawnIO. Continuar com monitoramento limitado? Escolha Não para tentar novamente.') + #13#10#13#10 + GetExceptionMessage, mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES;
    if Result then PawnPage.SelectedValueIndex := 1;
  end;
end;

#ifdef Smoke
procedure TestPawn;
var Path: string;
begin
  Log('QA: Existing PawnIO state ' + IntToStr(PawnState));
  if not WantPawn(PawnMissing,False,True) or WantPawn(PawnMissing,True,True) or
     WantPawn(PawnMissing,False,False) or WantPawn(PawnPresent,False,True) or
     WantPawn(PawnUnknown,False,True) then RaiseException('Incorrect driver consent policy');
  Path := ExpandConstant('{tmp}\') + PawnFile;
  if PawnReady or FileExists(Path) then RaiseException('Unexpected silent driver download');
  if not SaveStringToFile(Path,'invalid',False) or ValidPawnFile(Path) then
    RaiseException('Driver integrity test failed');
  DeleteFile(Path);
  Log('QA: PawnIO consent and integrity checks passed');
  if ExpandConstant('{param:TestDownload|0}') = '1' then begin
    FetchPawn;
    if not ValidPawnFile(Path) then RaiseException('Bad download');
    Log('QA: Verified official PawnIO download without execution');
  end;
end;
#else
function InstallPawn: string;
var Path: string; RC: Integer;
begin
  Result := '';
  if PawnAttempted or not PawnReady then exit;
  if not WantPawn(PawnState,WizardSilent,PawnPage.SelectedValueIndex = 0) then exit;
  Path := ExpandConstant('{tmp}\') + PawnFile;
  if not ValidPawnFile(Path) then begin
    Result := Localized('PawnIO integrity check failed. Go back to retry or skip the driver.',
      'Falha na verificação do PawnIO. Volte para tentar novamente ou ignorar o driver.');
    exit;
  end;
  PawnAttempted := True;
  Log('Installing verified PawnIO 2.2.0 after interactive consent.');
  if not Exec(Path,'-install -silent',ExpandConstant('{tmp}'),SW_HIDE,ewWaitUntilTerminated,RC) then begin
    MsgBox(Localized('Could not start PawnIO. Monitoring may be limited. ',
      'Não foi possível iniciar o PawnIO. O monitoramento pode ser limitado. ') + SysErrorMessage(RC),mbInformation,MB_OK);
    exit;
  end;
  if RC = 3010 then
    RestartSuggested := True
  else if (RC <> 0) or (PawnState <> PawnPresent) then
    MsgBox(Localized('Could not confirm PawnIO installation. Monitoring may be limited. Check PawnIO in Windows Settings. Exit code ',
      'Não foi possível confirmar a instalação do PawnIO. O monitoramento pode ser limitado. Confira o PawnIO nas configurações do Windows. Código ') +
      IntToStr(RC) + '.',mbInformation,MB_OK);
end;
#endif
