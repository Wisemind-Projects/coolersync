// SPDX-License-Identifier: MPL-2.0
//! Private, request-driven channel to the optional LibreHardwareMonitor provider.
//! Only per-poll scalar readings travel back. The child has no USB commands.
use crate::sensors::Inventory;
use serde::Deserialize;
use std::{
    env,
    io::{BufRead, BufReader, Read, Write},
    os::windows::process::CommandExt,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    thread,
    time::Duration,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_FRAME: usize = 1024 * 1024;
const DISCONNECTED: &str = "Hardware sensor provider disconnected.";
const INVALID: &str = "Invalid hardware sensor response.";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    sequence: u64,
    inventory: Inventory,
    watts: Option<f64>,
}

fn decode(
    line: &[u8],
    sequence: u64,
    power_fallback: bool,
) -> Result<(Inventory, Option<f64>), String> {
    let reply: Reply = serde_json::from_slice(line).map_err(|_| INVALID)?;
    if reply.sequence != sequence
        || reply
            .watts
            .is_some_and(|w| !power_fallback || w <= 0.0 || w > 1000.0)
        || reply.inventory.sensors.iter().any(|r| {
            r.id.is_empty()
                || r.device.is_empty()
                || !matches!(
                    r.kind.as_str(),
                    "cpu" | "power" | "board" | "fan" | "gpu" | "load"
                )
        })
    {
        return Err(INVALID.into());
    }
    Ok((reply.inventory, reply.watts))
}

fn read_frame(reader: &mut impl BufRead) -> Option<Vec<u8>> {
    let mut line = Vec::new();
    reader
        .take(MAX_FRAME as u64)
        .read_until(b'\n', &mut line)
        .ok()?;
    (line.last() == Some(&b'\n')).then_some(line)
}

pub(crate) struct Bridge {
    child: Child,
    frames: Receiver<Vec<u8>>,
    sequence: u64,
}

impl Bridge {
    pub fn open() -> Result<Self, String> {
        // Never run a provider found via PATH, the working directory or a user preference.
        let dir = env::current_exe()
            .map_err(|_| "Could not locate the sensor provider.")?
            .with_file_name("compat");
        let mut child = Command::new(dir.join("CoolerSync.Sensors.exe"))
            .current_dir(dir)
            .creation_flags(CREATE_NO_WINDOW)
            .arg("--pipe")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Could not start the sensor provider. Check the compat folder.")?;
        let mut reader = BufReader::new(child.stdout.take().ok_or(DISCONNECTED)?);
        let (tx, frames) = mpsc::sync_channel(1);
        // A blocking pipe read must never leave polling stuck inside a vendor driver.
        let bridge = Self {
            child,
            frames,
            sequence: 0,
        };
        thread::Builder::new()
            .name("sensor-replies".into())
            .spawn(move || {
                while let Some(line) = read_frame(&mut reader) {
                    if tx.try_send(line).is_err() {
                        break;
                    }
                }
            })
            .map_err(|_| "Could not start the sensor reader.")?;
        Ok(bridge)
    }

    pub fn poll(&mut self, power_fallback: bool) -> Result<(Inventory, Option<f64>), String> {
        // At most one two-byte request can be in flight. After a timeout discard
        // the whole session so a delayed reply cannot become a fresh sample.
        let result = self.request(power_fallback);
        if result.is_err() && self.child.stdin.take().is_some() {
            let _ = self.child.kill();
        }
        result
    }

    fn request(&mut self, power_fallback: bool) -> Result<(Inventory, Option<f64>), String> {
        self.sequence += 1;
        self.child
            .stdin
            .as_mut()
            .ok_or(DISCONNECTED)?
            .write_all(if power_fallback { b"2\n" } else { b"1\n" })
            .map_err(|_| DISCONNECTED)?;
        // Computer.Open() and WMI discovery can exceed a polling interval
        // on first launch. A late first sample still fails the USB age check.
        let timeout = if self.sequence == 1 { 20 } else { 5 };
        let line = self
            .frames
            .recv_timeout(Duration::from_secs(timeout))
            .map_err(|err| match err {
                RecvTimeoutError::Timeout => "Hardware sensor provider timed out.",
                RecvTimeoutError::Disconnected => DISCONNECTED,
            })?;
        decode(&line, self.sequence, power_fallback)
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        // EOF requests Computer.Close() and releases the managed sensor tree.
        self.child.stdin.take();
        for _ in 0..50 {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let _ = self.child.kill();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_frames_require_a_complete_line() {
        let mut lines = &b"{}\r\n{}\n{"[..];
        assert_eq!(read_frame(&mut lines).unwrap(), b"{}\r\n");
        assert_eq!(read_frame(&mut lines).unwrap(), b"{}\n");
        assert!(read_frame(&mut lines).is_none());
        let mut huge = vec![b' '; MAX_FRAME];
        huge.push(b'\n');
        assert!(read_frame(&mut huge.as_slice()).is_none());
    }

    #[test]
    fn provider_checks_sequence_sources_and_requested_power() {
        let line = br#"{"sequence":2,"inventory":{"Processor":"Ryzen","PawnIORegistered":true,
            "Sensors":[{"Kind":"cpu","Device":"/amdcpu/0","Id":"/amdcpu/0/temperature/0",
            "Name":"Core (Tctl/Tdie)","Value":51.25,"Model":"Ryzen"},
            {"Kind":"fan","Id":"fan/1","Device":"/board","Value":-9}]},"watts":36.71}"#;
        let (inv, watts) = decode(line, 2, true).unwrap();
        assert_eq!(watts, Some(36.71));
        assert_eq!(inv.pawn_io_registered, Some(true));
        assert_eq!(inv.sensors[0].value, Some(51.25));
        assert_eq!(inv.sensors[1].value, None);
        assert!(decode(line, 3, true).is_err());
        assert!(decode(line, 2, false).is_err());
        for bad in [
            r#"{"sequence":1,"inventory":{"Sensors":[{"Kind":"cpu","Value":50}]}}"#,
            r#"{"sequence":1,"inventory":{},"watts":1001}"#,
            r#"{"sequence":1,"library":"LibreHardwareMonitorLib"}"#,
            r#"{"sequence":1,"inventory":{},"synthetic":true}"#,
        ] {
            assert!(decode(bad.as_bytes(), 1, true).is_err());
        }
    }
}
