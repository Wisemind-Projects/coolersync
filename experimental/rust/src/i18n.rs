// SPDX-License-Identifier: MPL-2.0
include!(concat!(env!("OUT_DIR"), "/catalog.rs"));

pub(crate) fn tr(s: &str, pt: bool) -> &str {
    if !pt {
        return s;
    }
    match s {
        "Read-only preview" => "Prévia somente leitura",
        "The sensor provider is unavailable." => "O provedor de sensores está indisponível.",
        "USB write failed." => "Falha ao enviar os dados ao visor.",
        "Cooler display in use." => "Outro aplicativo já está usando o visor.",
        "USB interface unavailable." => "A interface USB está indisponível.",
        "Incompatible cooler display." => "Visor incompatível.",
        "Cannot verify USB descriptor." => "Não foi possível verificar o descritor USB.",
        "USB access denied." => "Acesso ao USB negado.",
        "Multiple cooler displays detected." => "Vários visores detectados.",
        "No cooler display detected." => "Nenhum visor detectado.",
        "Waiting for eight valid readings." => "Aguardando oito leituras válidas.",
        "Invalid USB interface list." => "Lista de interfaces USB inválida.",
        "Incomplete USB write." => "Envio incompleto ao visor.",
        "Display updates stopped." => "Envio interrompido.",
        "Cannot reserve cooler display." => "Não foi possível reservar o visor.",
        "Cannot check display stop signal." => "Não foi possível verificar o sinal de parada.",
        "Could not save the report." => "Não foi possível salvar o relatório.",
        "Cooler display changed." => "A interface do visor mudou.",
        "Sensor reading expired." => "Leitura vencida.",
        _ => catalog(s),
    }
}
pub(crate) fn count(n: u64, pt: bool) -> String {
    let unit = match (pt, n == 1) {
        (true, true) => "envio",
        (true, false) => "envios",
        (false, true) => "update",
        (false, false) => "updates",
    };
    format!("{n} {unit}")
}
#[test]
fn language_catalog() {
    assert_eq!(tr("Choose source", true), "Escolher fonte");
    assert_eq!(tr("Automatic", false), "Automatic");
    assert_eq!(count(1, true), "1 envio");
}
