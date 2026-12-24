// SPDX-License-Identifier: MPL-2.0
//! Report coverage by default. The explicit measurement modes emit a local sensor inventory.
use coolersync::{packet, Monitor, FIELDS};
use std::{thread::sleep, time::Duration};

fn main() -> Result<(), String> {
    for (arg, native) in [("--measure-compat", false), ("--measure-native", true)] {
        if std::env::args_os().skip(1).eq([arg]) {
            return coolersync::dashboard::measure_provider(native);
        }
    }
    if std::env::args_os().skip(1).eq(["--check-tray"])
        || (!cfg!(feature = "standalone") && std::env::args_os().skip(1).eq(["--compat-tray"]))
    {
        return coolersync::dashboard::check_default_tray().map_err(|e| e.to_string());
    }
    if std::env::args_os().skip(1).eq(["--compat"]) {
        return coolersync::dashboard::probe_compat();
    }
    if std::env::args_os().skip(1).eq(["--check-usb"]) {
        coolersync::inspect_display()?;
        println!("Compatible HID display");
        return Ok(());
    }
    let mut monitor = Monitor::from_args()?;
    monitor.poll();
    sleep(Duration::from_millis(1050));
    let (values, shared) = monitor.poll();
    let [cpu, board] = monitor.pawnio_status();
    let mut native = vec![];
    let mut imported = vec![];
    let mut missing = vec![];
    for i in 0..8 {
        match (values[i], shared[i]) {
            (None, _) => missing.push(FIELDS[i]),
            (_, true) => imported.push(FIELDS[i]),
            _ => native.push(FIELDS[i]),
        }
    }
    println!(
        "{}",
        serde_json::json!({
            "native":native, "shared":imported, "missing":missing,
            "validPacket":packet(values).is_some(),
            "pawnio":{"intel":cpu,"nct":board}
        })
    );
    Ok(())
}
