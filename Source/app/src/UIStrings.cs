// SPDX-License-Identifier: MPL-2.0
using System;
using System.Collections.Generic;
using System.Globalization;
using Microsoft.Win32;
namespace CoolerSync {
internal static class UIStrings {
    const string Key = @"HKEY_CURRENT_USER\Software\CoolerSync";
    static readonly Dictionary<string,string> PT = new Dictionary<string,string>(StringComparer.Ordinal) {
        {"Choose source","Escolher fonte"},
        {"Saved source unavailable","Fonte salva indisponível"},
        {"Review highlighted sources","Confira as fontes destacadas"},
        {"Selection needed","Seleção pendente"},
        {"Match the board temperature to System in your BIOS or board utility.","Compare com a temperatura System na BIOS ou no app da placa-mãe."},
        {"Saved board sensor unavailable. Choose another source.","Sensor salvo da placa-mãe indisponível. Escolha outra fonte."},
        {"Choose a source for CPU temperature.","Escolha uma fonte para a temperatura da CPU."},
        {"Choose a fan or pump with an RPM reading.","Escolha uma ventoinha ou bomba com leitura de RPM."},
        {"Choose a graphics card with temperature and usage readings.","Escolha uma placa de vídeo com leituras de temperatura e uso."},
        {"Legacy app active","App antigo ativo"},
        {"Legacy service active","Serviço antigo ativo"},
        {"Conflict check failed","Verificação falhou"},
        {"Display busy","Visor ocupado"},
        {"Access denied","Acesso negado"},
        {"HID read failed","Falha ao ler HID"},
        {"Close the old cooler app. If you removed it, restart Windows.","Feche o app antigo do cooler. Se já o removeu, reinicie o Windows."},
        {"Could not check the old cooler service. Restart Windows and try again.","Não foi possível verificar o serviço antigo. Reinicie o Windows e tente novamente."},
        {"Windows denied USB access. Close other cooler apps and check permissions.","O Windows negou acesso ao USB. Feche outros apps do cooler e confira as permissões."},
        {"Cannot read USB details. Restart Windows. If this persists, export a report.","Falha ao ler dados USB. Reinicie o Windows. Se persistir, exporte o relatório."},
        {"Unexpected USB format. Export a report from Settings to check compatibility.","Formato USB inesperado. Exporte o relatório em Configurações para verificar a compatibilidade."},
        {"Maximize","Maximizar"},
        {"Restore","Restaurar"},
        {"Sensor choices are saved for your Windows account.","As fontes escolhidas ficam salvas na sua conta do Windows."},
        {"Settings","Configurações"},
        {"Dashboard","Painel"},
        {"Sensor settings","Configurações dos sensores"},
        {"CPU temperature source","Temperatura da CPU"},
        {"Motherboard temperature","Temperatura da placa-mãe"},
        {"Fan or pump","Ventoinha ou bomba"},
        {"Polling interval","Intervalo de atualização"},
        {"Send at launch","Enviar ao iniciar"},
        {"Installer default","Padrão do instalador"},
        {"Enabled","Ativado"},
        {"Disabled","Desativado"},
        {"Automatic","Automático"},
        {"Export report","Exportar relatório"},
        {"Windows startup apps","Inicialização do Windows"},
        {"Open Startup in Windows Settings.","Abra Inicialização nas configurações do Windows."},
        {"Preferences could not be saved.","Não foi possível salvar as preferências."},
        {"Changes apply immediately","As alterações são aplicadas na hora"},
        {"readings","leituras"},
        {"Compatible","Compatível"},
        {"No supported display","Sem visor compatível"},
        {"Multiple displays","Vários visores"},
        {"Incompatible HID","HID incompatível"},
        {"Display unavailable","Visor indisponível"},
        {"All sensors available","Todos os sensores disponíveis"},
        {"A required driver library is missing or incompatible.","Uma biblioteca do driver está ausente ou é incompatível."},
        {"Access denied. Check your administrator permissions.","Acesso negado. Verifique as permissões de administrador."},
        {"Access denied. Run the app as administrator.","Acesso negado. Execute o aplicativo como administrador."},
        {"Allow display updates before sending.","Autorize explicitamente uma atualização do visor."},
        {"Another app is already sending updates.","Outro transmissor já usa o visor."},
        {"Another application is using the device.","Outro aplicativo está usando o dispositivo."},
        {"Another dashboard is running. Exit it from the system tray before starting CoolerSync.","Outro painel está aberto. Encerre-o pela bandeja do Windows antes de iniciar o CoolerSync."},
        {"Attributes unavailable","Atributos indisponíveis"},
        {"Back to dashboard","Voltar ao painel"},
        {"Bytes accepted by Windows","Bytes aceitos pelo Windows"},
        {"CPU channel","Canal CPU"},
        {"CPU power","Potência da CPU"},
        {"CPU usage","Uso da CPU"},
        {"Checking readings…","Validando leituras…"},
        {"Close did not minimize to the tray.","X não recolheu."},
        {"Close to keep running in the system tray. To quit, right-click the tray icon and choose Exit.","O X recolhe o app para a bandeja. Para sair, clique com o botão direito no ícone."},
        {"Conflict or missing consent blocks transmission","Conflito ou falta de autorização bloqueia envio"},
        {"Could not identify the display.","Não foi possível identificar o visor."},
        {"Could not validate the reading.","Leitura não validada."},
        {"Could not verify the HID device or report size.","Identidade ou tamanho do relatório HID não confirmado."},
        {"Dashboard closed","Painel encerrado"},
        {"Descriptor unavailable","Descritor indisponível"},
        {"Device disconnected.","Dispositivo desconectado."},
        {"Device or driver not found.","Dispositivo ou driver não encontrado."},
        {"Display interface","Interface do visor"},
        {"Display unavailable, busy or not uniquely identified.","Visor ausente, ocupado ou ambíguo."},
        {"English","English"},
        {"Exit CoolerSync","Sair do CoolerSync"},
        {"Expected a text field","Campo deve ser texto"},
        {"Expected an integer field","Campo deve ser inteiro"},
        {"Failed to exit.","Falha ao encerrar."},
        {"Failed to restore the window.","Falha ao restaurar."},
        {"Failed to stop updates from the tray.","Parada pela bandeja falhou."},
        {"Fan speed source","Canal de rotação"},
        {"File exceeds 64 KiB.","Arquivo excede 64 KiB."},
        {"GPU temperature","Temperatura da GPU"},
        {"GPU usage","Uso da GPU"},
        {"Graphics card","Placa de vídeo"},
        {"HidP_GetCaps failed","HidP_GetCaps falhou"},
        {"CoolerSync sensor dashboard","CoolerSync, monitor de sensores"},
        {"USB display","Visor USB"},
        {"Incompatible HID descriptor rejected","Descritor HID incompatível bloqueado"},
        {"Incorrect initial state.","Estado inicial incorreto."},
        {"Independent hardware monitor and USB display","Monitor independente de sensores e visor USB"},
        {"Intel MSR and Windows RAPL","Intel MSR e Windows RAPL"},
        {"Invalid application icon.","Ícone do aplicativo inválido."},
        {"Invalid report.","Relatório inválido."},
        {"JSON exceeds 64 KiB.","JSON excede 64 KiB."},
        {"Keep running in the system tray","Continuar na bandeja do Windows"},
        {"Language","Idioma"},
        {"For Husky water coolers with an AA88:8666 USB display.","Compatível com water coolers Husky com visor USB AA88:8666."},
        {"CoolerSync is an unofficial project, independent of and not sponsored or approved by Husky or KaBuM!","O CoolerSync é um projeto não oficial, sem vínculo, patrocínio ou aprovação da Husky ou do KaBuM!"},
        {"All trademarks belong to their respective owners.","Todas as marcas pertencem aos seus respectivos titulares."},
        {"Language changed for this session only. Windows could not save your preference.","O idioma mudou apenas nesta sessão. O Windows não conseguiu salvar a preferência."},
        {"Last 60 seconds","Último minuto"},
        {"Last update sent","Último envio"},
        {"Latest display packet","Último pacote calculado"},
        {"Live","Ao vivo"},
        {"Max ","Máx "},
        {"Memory usage","Uso da memória"},
        {"Metadata unavailable","Metadados inacessíveis"},
        {"Minimize","Minimizar"},
        {"Minimize to system tray","Recolher para a bandeja"},
        {"Minimized","Minimizado"},
        {"Missing sensor data.","Telemetria ausente."},
        {"Missing sensor source.","Fonte dos sensores ausente."},
        {"Missing temperature blocks transmission","Temperatura ausente impede envio"},
        {"Monitoring continues in the system tray. Click to open or right-click to exit.","Monitor ativo na bandeja. Clique para abrir ou use o botão direito para sair."},
        {"Motherboard","Placa-mãe"},
        {"NVML unavailable.","NVML indisponível."},
        {"None this session","Nenhum nesta sessão"},
        {"Nuvoton D592 not detected.","Nuvoton D592 não identificado."},
        {"OK  Close, tray, restore, minimize, state retention and exit. No HID writes.","OK  X, bandeja, restaurar, minimizar, preservar estado e sair. Sem transporte HID."},
        {"Open dashboard","Abrir painel"},
        {"Out of range","Fora do intervalo"},
        {"Partial","Parcial"},
        {"Português","Português"},
        {"Power source and unit conversion","Origem e unidade da potência"},
        {"Preview","Prévia"},
        {"Processor","Processador"},
        {"Reading expired","Leitura vencida"},
        {"Reading expired.","Leitura vencida."},
        {"Reading sensors…","Lendo sensores…"},
        {"Recorded 11-byte HID test vector","Vetor real do teste HID de 11 bytes"},
        {"Run as administrator to use PawnIO.","Abra como administrador para usar o PawnIO."},
        {"Select CPU fan speed","Selecionar rotação da CPU"},
        {"Select System 1 fan speed","Selecionar rotação System 1"},
        {"Sending","Enviando"},
        {"Sending off","Envio desligado"},
        {"Sending state was lost.","Perda do estado de envio."},
        {"Sending stopped","Envio interrompido"},
        {"Sensor data is over 5 seconds old or dated in the future.","Telemetria vencida ou no futuro (limite: 5 s)."},
        {"Sensor status","Leitura"},
        {"Sensor unavailable","Sensor indisponível"},
        {"Show or hide device details","Mostrar ou ocultar os detalhes do dispositivo"},
        {"Show the CPU header speed without changing it.","Exibir a rotação do conector CPU sem ajustar a velocidade."},
        {"Show the System 1 header speed without changing it.","Exibir a rotação do conector System 1 sem ajustar a velocidade."},
        {"Simulated transport without a physical device","Transporte simulado, sem dispositivo físico"},
        {"Some readings are missing. Select Start sending when all readings are available.","Leituras incompletas. Clique em Iniciar envio quando os sensores voltarem."},
        {"Stale and future readings rejected","Dados vencidos ou futuros bloqueados"},
        {"Start sending","Iniciar envio"},
        {"Starting updates…","Preparando envio…"},
        {"Stop sending","Parar envio"},
        {"Synthetic reading or unspecified source.","Amostra sintética ou origem não declarada."},
        {"Synthetic sample blocked before transmission","Amostra sintética bloqueada antes do transporte"},
        {"System 1 channel","Canal System 1"},
        {"Technical details","Detalhes técnicos"},
        {"The HID interface changed.","Interface HID mudou."},
        {"The JSON root must be an object.","A raiz JSON deve ser um objeto."},
        {"The original cooler app is running.","Programa original em execução."},
        {"Unavailable","Indisponível"},
        {"Run setup to add PawnIO for more sensors.","Execute o instalador para adicionar o PawnIO e acessar mais sensores."},
        {"Unexpected byte count","Contagem inesperada"},
        {"Unexpected response length.","Tamanho de resposta inesperado."},
        {"Unknown field","Campo desconhecido"},
        {"Update blocked. The original app or service is running or its status is unavailable.","Envio bloqueado. O programa ou serviço original está ativo ou não foi possível verificar o estado."},
        {"Updates off","Envio desligado"},
        {"Use Brazilian Portuguese","Usar português do Brasil"},
        {"Use English","Usar inglês"},
        {"Waiting","Aguardando"},
        {"Waiting for readings","Envio em espera"},
        {"Waiting for valid readings.","Aguardando sensores válidos."},
        {"Windows could not read the hardware information.","O Windows não conseguiu ler os dados de hardware."},
        {"capturedUtc must be an ISO UTC timestamp ending in Z.","capturedUtc deve ser uma data ISO UTC com Z."},
        {"isolated test","teste isolado"},
        {"motherboard °C","placa °C"},
        {"synthetic must be a Boolean.","synthetic deve ser booleano."},
    };
    public static bool Portuguese {get; private set;}
    public static string Language {get{return Portuguese?"pt-BR":"en-US";}}
    public static CultureInfo Format {get{return CultureInfo.GetCultureInfo(Language);}}
    public static void Load(){
        try{Portuguese=String.Equals(Registry.GetValue(Key,"Language","en-US") as string,"pt-BR",StringComparison.OrdinalIgnoreCase);}
        catch{Portuguese=false;}
    }
    public static bool Set(bool pt,bool save){
        Portuguese=pt;
        if(!save)return true;
        try{Registry.SetValue(Key,"Language",Language,RegistryValueKind.String);return true;}
        catch{return false;}
    }
    public static string Count(int n){
        return n.ToString(CultureInfo.InvariantCulture)+(Portuguese?(n==1?" envio":" envios"):(n==1?" update":" updates"));
    }
    public static string Get(string text){
        if(!Portuguese||String.IsNullOrEmpty(text))return text;
        string found;if(PT.TryGetValue(text,out found))return found;
        if(text.Contains("  •  ")){
            var parts=text.Split(new[]{"  •  "},StringSplitOptions.None);
            return String.Join("  •  ",Array.ConvertAll(parts,Get));
        }
        int pos=text.IndexOf(": ",StringComparison.Ordinal);
        if(pos>0){
            string piece=text.Substring(0,pos);
            return Get(piece)+": "+Get(text.Substring(pos+2));
        }
        if(text.StartsWith("Device access failed (Windows error ",StringComparison.Ordinal))
            return text.Replace("Device access failed (Windows error ","Falha de acesso ao dispositivo (erro do Windows ");
        return text;
    }
}
}
