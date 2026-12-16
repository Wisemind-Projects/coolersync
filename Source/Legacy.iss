{ SPDX-License-Identifier: MPL-2.0 }
{ Read-only checks. Never stop, disable or uninstall another product. }
var
  LegacyFound, LegacyActive, LegacyUnknown, RestartSuggested: Boolean;

function LegacyName(Name: string): Boolean;
begin
  Name := Lowercase(Trim(Name));
  Result := (Name = 'cpu cooler v3.0') or (Name = 'cpu cooler') or
    (Name = 'husky watercooler') or (Pos('husky watercooler ',Name) = 1) or
    (Pos('cpu cooler v3.0 ',Name) = 1);
end;

const LegacyKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall';
function LegacyRegistered(Root: Integer): Boolean;
var Keys: TArrayOfString; I: Integer; Name: string;
begin
  Result := False;
  if not RegGetSubkeyNames(Root,LegacyKey,Keys) then exit;
  for I := 0 to GetArrayLength(Keys)-1 do
    if RegQueryStringValue(Root,LegacyKey + '\' + Keys[I],'DisplayName',Name) and LegacyName(Name) then begin
      Result := True;
      exit;
    end;
end;

procedure CheckLegacy;
var Locator, Services, Rows: Variant;
begin
  LegacyActive := False;
  LegacyUnknown := False;
  LegacyFound := RegKeyExists(HKLM64,'SYSTEM\CurrentControlSet\Services\tifSer') or
    LegacyRegistered(HKLM64) or LegacyRegistered(HKLM32) or LegacyRegistered(HKCU);
  try
    Locator := CreateOleObject('WbemScripting.SWbemLocator');
    Services := Locator.ConnectServer('.', 'root\cimv2');
    Rows := Services.ExecQuery('SELECT Name FROM Win32_Process WHERE Name = ''CPU COOLER V3.0.exe'' OR Name = ''CPU Server.exe'' OR Name = ''SendTemp.exe'' OR Name = ''HuskyWatercooler.exe''');
    LegacyActive := Rows.Count > 0;
    Rows := Services.ExecQuery('SELECT Name FROM Win32_Service WHERE Name = ''tifSer'' AND State <> ''Stopped''');
    if Rows.Count > 0 then LegacyActive := True;
    Log('Legacy process and service check completed.');
  except
    LegacyUnknown := True;
    Log('Could not query legacy processes or services.');
  end;
  LegacyFound := LegacyFound or LegacyActive;
  if LegacyActive then RestartSuggested := True;
end;

function LegacyAdvice(Active, Installed, Unknown: Boolean): string;
begin
  if Active then
    Result := Localized('An older cooler app or service is running. Exit it and disable its startup before sending. If you uninstall it, restart Windows first.',
      'Um app ou serviço antigo do cooler está ativo. Feche o app e desative a inicialização dele antes de enviar. Se o desinstalar, reinicie o Windows primeiro.')
  else if Installed then
    Result := Localized('Older cooler software detected. Keep only one app active at login. Restart Windows after removing the old app.',
      'Software antigo do cooler detectado. Deixe apenas um app ativo no login. Reinicie o Windows após remover o antigo.')
  else if Unknown then
    Result := Localized('Could not check other cooler apps. Close them before sending to the display.',
      'Não foi possível verificar outros apps do cooler. Feche-os antes de enviar ao visor.')
  else Result := '';
end;

function LaunchNow: Boolean;
begin
  Result := not (LegacyActive or RestartSuggested);
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if (CurPageID = wpFinished) and RestartSuggested then
    WizardForm.FinishedLabel.Caption := Localized(
      'Restart Windows before using CoolerSync. If an older cooler app is installed, disable its startup or uninstall it first. Only one app can send to the display.',
      'Reinicie o Windows antes de usar o CoolerSync. Se houver um app antigo do cooler, desative sua inicialização ou desinstale-o primeiro. Apenas um app pode enviar ao visor.');
end;

#ifdef Smoke
procedure TestLegacy;
begin
  if not LegacyName('CPU COOLER V3.0') or not LegacyName('Husky Watercooler 2.2.0') or
     LegacyName('CoolerSync Preview') or LegacyName('CPU Monitor') then RaiseException('Legacy name detection failed');
  if (LegacyAdvice(False,False,False) <> '') or (LegacyAdvice(True,True,False) = '') or
     (LegacyAdvice(False,True,False) = '') or (LegacyAdvice(False,False,True) = '') then
    RaiseException('Legacy guidance failed');
  RestartSuggested := True;
  if LaunchNow then RaiseException('Launch before restart');
  RestartSuggested := False;
  LegacyActive := False;
  if not LaunchNow then RaiseException('Missing normal launch');
  Log('QA: Legacy checks and restart guidance passed');
end;
#endif
