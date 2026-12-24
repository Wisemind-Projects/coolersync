// SPDX-License-Identifier: MPL-2.0
//! Project one immutable poll into the dashboard, diagnostic export and
//! replace-only local status file. Neither device paths nor raw handles enter it.
use super::{polling::Snapshot, worker::State, View};
use crate::{
    i18n::{count, tr},
    packet,
    sensors::{Inventory, Preferences, Selection},
    FIELDS,
};
use serde_json::{json, Value};
use std::{
    env, fs,
    io::{self, Write},
};
use time::OffsetDateTime;

fn stamp(t: OffsetDateTime) -> String {
    format!(
        "{}T{:02}:{:02}:{:02}.{:07}Z",
        t.date(),
        t.hour(),
        t.minute(),
        t.second(),
        t.nanosecond() / 100
    )
}

fn missing(s: &Snapshot) -> Vec<&'static str> {
    [
        "CPU °C", "GPU °C", "CPU %", "RAM %", "MB °C", "GPU %", "RPM", "CPU W",
    ]
    .into_iter()
    .zip(s.sel.values)
    .filter_map(|(k, v)| v.is_none().then_some(k))
    .collect()
}

fn reading_status(s: &Snapshot, pt: bool) -> String {
    if s.failure {
        return tr("The sensor provider is unavailable.", pt).into();
    }
    if !s.fresh() {
        return tr("Reading expired", pt).into();
    }
    let names = missing(s);
    if names.is_empty() {
        return tr("All sensors available", pt).into();
    }
    let mut result = format!("{}: {}", tr("Unavailable", pt), names.join(", "));
    if s.inv.pawn_io_registered == Some(false)
        && [0, 4, 6, 7].into_iter().any(|i| s.sel.values[i].is_none())
    {
        result = format!(
            "{}  •  {result}",
            tr("Run setup to add PawnIO for more sensors.", pt)
        );
    }
    result
}

fn frame(s: &Snapshot) -> Option<String> {
    if !s.fresh() {
        return None;
    }
    Some(
        packet(s.sel.values)?
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" "),
    )
}

fn guidance(sel: &Selection) -> &'static str {
    match sel.pending {
        Some(0) => "Choose a graphics card with temperature and usage readings.",
        Some(1) => "Choose a source for CPU temperature.",
        Some(2) if sel.board_selection == "saved-unavailable" => {
            "Saved board sensor unavailable. Choose another source."
        }
        Some(2) => "Match the board temperature to System in your BIOS or board utility.",
        Some(3) => "Choose a fan or pump with an RPM reading.",
        _ => "",
    }
}

fn status(s: Option<&Snapshot>, state: &State, pt: bool) -> String {
    let label = match s {
        _ if state.error.is_some() => "Sending stopped",
        None => "Reading sensors…",
        Some(s) if s.preview => "Read-only preview",
        Some(s) if !s.fresh() => "Reading expired",
        Some(s) if !s.display.compatible() => s.display.state,
        Some(s) if s.sel.pending.is_some() => "Selection needed",
        Some(s) if s.sel.values.contains(&None) => {
            if state.enabled {
                "Waiting for readings"
            } else {
                "Partial"
            }
        }
        _ if !state.enabled => "Updates off",
        _ if !state.active => "Checking readings…",
        _ => return count(state.sent, pt),
    };
    tr(label, pt).into()
}

pub(super) fn fill(v: &mut View, p: &Preferences, last: Option<&Snapshot>, state: &State) {
    let pt = p.portuguese;
    let unavailable = tr("Unavailable", pt);
    let empty = Inventory::default();
    let none = Selection::default();
    let fresh = last.filter(|s| s.fresh());
    let (inv, sel) = fresh.map_or((&empty, &none), |s| (&s.inv, &s.sel));
    v.live = fresh.is_some();
    v.pt = pt;
    v.channel = p.channel;
    v.enabled = state.enabled;
    v.ready = fresh.is_some_and(Snapshot::ready);
    v.active = state.active && v.ready;
    v.pending = sel.pending;
    v.needs_choice = sel.needs_choice;
    v.current = std::array::from_fn(|i| p.current(i, inv, sel));
    v.values = sel.values;
    v.watts = fresh.and_then(|s| s.watts);
    v.fan_names = sel
        .fan_names
        .clone()
        .map(|s| if s.is_empty() { "—".into() } else { s });
    v.fan_rpm = sel.fan_rpm;
    let model = |s: &str| {
        if s.is_empty() {
            unavailable.to_owned()
        } else {
            s.to_owned()
        }
    };
    v.processor = model(&inv.processor);
    v.graphics = model(&sel.graphics);
    v.motherboard = model(&inv.motherboard);
    v.frame = fresh.and_then(frame).unwrap_or_else(|| unavailable.into());
    v.last_sent = state.last.map_or_else(
        || tr("None this session", pt).into(),
        |t| {
            format!(
                "{:02}:{:02}:{:02} UTC    /    {}",
                t.hour(),
                t.minute(),
                t.second(),
                count(state.sent, pt)
            )
        },
    );
    v.status = status(last, state, pt);
    v.display = tr(fresh.map_or("Unavailable", |s| s.display.label()), pt).into();
    v.display_state = tr(fresh.map_or("Unavailable", |s| s.display.state), pt).into();
    v.sensor_status = last.map_or_else(|| v.status.clone(), |s| reading_status(s, pt));
    v.note = if sel.pending.is_some() {
        tr(guidance(sel), pt).into()
    } else if let Some(error) = state.error {
        tr(error, pt).into()
    } else if let Some(s) = last {
        if s.preview {
            tr("Read-only preview", pt).into()
        } else if !v.live || s.sel.values.contains(&None) {
            v.sensor_status.clone()
        } else if !s.display.compatible() {
            tr(s.display.hint(), pt).into()
        } else {
            String::new()
        }
    } else {
        String::new()
    };
}

fn telemetry(s: &Snapshot) -> Value {
    let mut value = json!({"synthetic":s.preview,"source":if s.preview{"CoolerSync / preview"}else{"CoolerSync / sensors"},"capturedUtc":stamp(s.time)});
    for (key, n) in FIELDS.into_iter().zip(s.sel.values) {
        value[key] = json!(n);
    }
    value
}

fn redact(text: &str) -> String {
    if let Ok(home) = env::var("USERPROFILE") {
        if !home.is_empty() {
            return text.replace(&home, "%USERPROFILE%");
        }
    }
    text.to_owned()
}

pub(super) fn report(s: &Snapshot, state: &State) -> Value {
    let d = &s.display;
    json!({
    "app":"CoolerSync Rust","time":stamp(s.time),"fresh":s.fresh(),
    "cpu":s.inv.processor,"gpu":s.sel.graphics,"board":s.inv.motherboard,"display":d.label(),
    "compatible":d.compatible(),"displayState":d.state,"hid":d.candidates,"legacyConflict":d.conflict,
    "sendingError":state.error.map(redact),"boardSelection":s.sel.board_selection,
    "pawnIORegistered":s.inv.pawn_io_registered,"missing":missing(s),"readings":telemetry(s),"sources":s.sel.sources,
    "sensors":s.inv.sensors,"warnings":s.inv.warnings.iter().map(|t|redact(t)).collect::<Vec<_>>()
    })
}

pub(super) fn record(s: &Snapshot) -> Value {
    let mut h =
        serde_json::to_value(&s.inv).expect("Inventory consists of serializable scalar fields");
    let d = &s.display;
    let a = &s.sel;
    h["Graphics"] = json!(a.graphics);
    h["VideoId"] = json!(a.video_id);
    h["Display"] = json!(d.label());
    h["DisplayState"] = json!(d.state);
    h["Compatible"] = json!(d.compatible());
    h["DisplayCandidates"] = json!(d.candidates);
    h["Conflict"] = json!(d.conflict);
    h["Sources"] = json!(a.sources);
    h["BoardSelection"] = json!(a.board_selection);
    h["FanA"] = json!(a.fan_names[0]);
    h["FanB"] = json!(a.fan_names[1]);
    let frame = frame(s);
    json!({"Hardware":h,"Missing":missing(s),"T":telemetry(s),"CpuRpm":a.fan_rpm[0],"SystemRpm":a.fan_rpm[1],
        "Watts":s.watts,"Status":reading_status(s,false),"Complete":frame.is_some(),"Fresh":s.fresh(),
        "Time":stamp(s.time),"Frame":frame})
}

pub(super) fn log(
    last: Option<&Snapshot>,
    p: &Preferences,
    state: &State,
    hidden: bool,
    closing: bool,
) -> io::Result<()> {
    let s = last.filter(|s| s.fresh() && !closing);
    let text = if closing {
        tr("Dashboard closed", p.portuguese).to_owned()
    } else {
        status(last, state, p.portuguese)
    };
    let data = json!({"timestamp":stamp(OffsetDateTime::now_utc()),"language":if p.portuguese{"pt-BR"}else{"en-US"},
   "updates":state.sent,"active":!closing && state.active && s.is_some(),"lastSent":state.last.map(stamp),
   "status":text,"inTray":hidden&&!closing,"channel":s.map(|s|&s.sel.fan_names[p.channel]),"sample":s.map(record)});
    let path = env::current_exe()?.with_file_name("status.json");
    let tmp = path.with_file_name(format!("status.json.{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)?;
    let written = file.write_all(&serde_json::to_vec(&data)?);
    drop(file);
    let result = written.and_then(|_| fs::rename(&tmp, &path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
