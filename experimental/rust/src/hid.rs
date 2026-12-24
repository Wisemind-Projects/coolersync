// SPDX-License-Identifier: MPL-2.0
//! Only Session can send a live, complete, natively collected sample.
//! Interface paths can contain serial numbers. Never include them in errors.

mod legacy;
mod native;
#[cfg(test)]
mod tests;

use crate::{packet, NativeSample};
use native::Windows;
use std::time::{Duration, Instant};

type Check<T> = Result<T, &'static str>;

// Do not filter out inaccessible or incompatible interfaces before counting.
// With two matching paths it is unsafe to guess which one is the display.
fn candidates(list: &[u16]) -> Check<Vec<&[u16]>> {
    if list.last() != Some(&0) {
        return Err("Invalid USB interface list.");
    }
    let mut found = Vec::new();
    for path in list.split(|&unit| unit == 0).take_while(|p| !p.is_empty()) {
        if String::from_utf16_lossy(path)
            .to_ascii_lowercase()
            .contains("vid_aa88&pid_8666")
        {
            found.push(path);
        }
    }
    Ok(found)
}

fn single_path(list: &[u16]) -> Check<Vec<u16>> {
    let paths = candidates(list)?;
    let path = match paths.as_slice() {
        [] => return Err("No cooler display detected."),
        [only] => *only,
        _ => return Err("Multiple cooler displays detected."),
    };
    Ok(path.iter().copied().chain([0]).collect())
}

#[derive(PartialEq, Eq, Clone, Copy)]
struct Profile {
    vid: u16,
    pid: u16,
    usage: u16,
    page: u16,
    input: u16,
    output: u16,
    feature: u16,
}

const DISPLAY: Profile = Profile {
    vid: 0xaa88,
    pid: 0x8666,
    usage: 0,
    page: 1,
    input: 11,
    output: 11,
    feature: 0,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Access {
    Metadata,
    Exclusive,
}

// Kept private so callers cannot supply a device path or arbitrary report.
trait Backend {
    type Signal;
    type Device;
    fn reserve(&self) -> Check<Self::Signal>;
    fn ensure_running(&self, signal: &Self::Signal) -> Check<()>;
    fn interfaces(&self) -> Check<Vec<u16>>;
    fn conflicts(&self) -> Check<()>;
    fn open(&self, path: &[u16], access: Access) -> Check<(Self::Device, Profile, u16)>;
    fn write(&self, device: &Self::Device, report: &[u8; 11]) -> Check<u32>;
    fn now(&self) -> Instant {
        Instant::now()
    }
}

fn checked_open<B: Backend>(io: &B, path: &[u16], access: Access) -> Check<B::Device> {
    let (device, profile, _) = io.open(path, access)?;
    if profile != DISPLAY {
        return Err("Incompatible cooler display.");
    }
    Ok(device)
}

fn preflight(io: &impl Backend) -> Check<Vec<u16>> {
    let path = single_path(&io.interfaces()?)?;
    drop(checked_open(io, &path, Access::Metadata)?);
    io.conflicts()?;
    Ok(path)
}

/// Inspect metadata only. Does not reserve, signal or write to a device.
pub(crate) fn inspect() -> Check<()> {
    preflight(&Windows::load()?).map(drop)
}

fn fresh(started: Instant, now: Instant) -> Check<()> {
    match now.checked_duration_since(started) {
        Some(age) if age <= Duration::from_secs(5) => Ok(()),
        _ => Err("Sensor reading expired."),
    }
}

struct Active<B: Backend> {
    io: B,
    stop: B::Signal,
    path: Vec<u16>,
}

impl<B: Backend> Active<B> {
    fn begin(consent: bool, load: impl FnOnce() -> Check<B>) -> Check<Self> {
        if !consent {
            return Err("Allow display updates first.");
        }
        let io = load()?;
        let stop = io.reserve()?;
        let path = preflight(&io)?;
        Ok(Self { io, stop, path })
    }

    fn send(&self, sample: &NativeSample) -> Check<()> {
        self.io.ensure_running(&self.stop)?;
        fresh(sample.started, self.io.now())?;
        if sample.shared.contains(&true) {
            return Err("Display requires native readings.");
        }
        let report = packet(sample.values).ok_or("Waiting for eight valid readings.")?;
        if report[0] != 0 {
            return Err("Invalid USB report identifier.");
        }
        if single_path(&self.io.interfaces()?)? != self.path {
            return Err("Cooler display changed.");
        }
        self.io.conflicts()?;
        // Check the descriptor on the very handle that will receive the write.
        // No previous metadata check can authorize a reconnected device.
        let device = checked_open(&self.io, &self.path, Access::Exclusive)?;
        self.io.ensure_running(&self.stop)?;
        fresh(sample.started, self.io.now())?;
        if self.io.write(&device, &report)? != report.len() as u32 {
            return Err("Incomplete USB write.");
        }
        Ok(())
    }
}

pub(crate) struct Session(Option<Active<Windows>>);

impl Session {
    pub(crate) fn check_running(&self) -> Check<()> {
        let active = self.0.as_ref().ok_or("Display updates stopped.")?;
        active.io.ensure_running(&active.stop)
    }

    pub(crate) fn begin(consent: bool) -> Check<Self> {
        Ok(Self(Some(Active::begin(consent, Windows::load)?)))
    }

    pub(crate) fn send(&mut self, sample: &NativeSample) -> Check<()> {
        // Release the named event on every error. Restarting requires consent.
        let active = self.0.take().ok_or("Display updates stopped.")?;
        active.send(sample)?;
        self.0 = Some(active);
        Ok(())
    }
}

/// Display discovery for the dashboard and exported reports. This does not
/// reserve the display or replace any of the checks on the actual write path.
#[derive(Clone, Debug)]
pub(crate) struct DisplayInfo {
    pub state: &'static str,
    pub conflict: Option<&'static str>,
    pub candidates: Vec<serde_json::Value>,
}

impl DisplayInfo {
    pub fn detect() -> Self {
        Windows::load()
            .and_then(|io| describe(&io))
            .unwrap_or(Self {
                state: "Display unavailable",
                conflict: None,
                candidates: Vec::new(),
            })
    }
    pub fn compatible(&self) -> bool {
        self.state == "Compatible"
    }
    pub fn label(&self) -> &'static str {
        if self.compatible() {
            "USB HID    AA88:8666    /    11 bytes"
        } else {
            self.state
        }
    }
    pub fn hint(&self) -> &'static str {
        match self.state {
            "Legacy app active" | "Legacy service active" | "Display busy" => {
                "Close the old cooler app. If you removed it, restart Windows."
            }
            "Conflict check failed" => {
                "Could not check the old cooler service. Restart Windows and try again."
            }
            "Access denied" => {
                "Windows denied USB access. Close other cooler apps and check permissions."
            }
            "HID read failed" => {
                "Cannot read USB details. Restart Windows. If this persists, export a report."
            }
            "Incompatible HID" => {
                "Unexpected USB format. Export a report from Settings to check compatibility."
            }
            _ => self.state,
        }
    }
}

fn describe(io: &impl Backend) -> Check<DisplayInfo> {
    use serde_json::json;
    let list = io.interfaces()?;
    let paths = candidates(&list)?;
    let mut records = vec![];
    let mut status = "No supported display";
    let conflict = if paths.len() == 1 {
        io.conflicts().err()
    } else {
        None
    };
    for path in paths {
        let terminated: Vec<_> = path.iter().copied().chain([0]).collect();
        records.push(match io.open(&terminated,Access::Metadata){
           Ok((_,p,version))=>{
              status=if p==DISPLAY{"Compatible"}else{"Incompatible HID"};
              json!({"Vendor":format!("{:04X}",p.vid),"Product":format!("{:04X}",p.pid),"Version":format!("{version:04X}"),"Error":null,"InputBytes":p.input,"OutputBytes":p.output,"FeatureBytes":p.feature,"UsagePage":p.page,"Usage":p.usage})
           }
           Err(e)=>{
              status=match e {"Cooler display in use."=>"Display busy","USB access denied."=>"Access denied",_=>"HID read failed"};
              json!({"Error":e})
           }
        });
    }
    let state = if records.len() > 1 {
        "Multiple displays"
    } else {
        conflict.unwrap_or(status)
    };
    Ok(DisplayInfo {
        state,
        conflict,
        candidates: records,
    })
}
