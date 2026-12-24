// SPDX-License-Identifier: MPL-2.0
//! D3D engine loads for the exact adapter identified by the GPU driver.
//! Layouts from d3dkmthk.h and d3dkmdt.h (Windows x64). Resolve these optional
//! GDI exports dynamically, so a missing statistics API only affects D3D.
use crate::{
    sensors::{Inventory, Reading},
    windows::SystemLibrary,
};
use std::{
    mem::{size_of, transmute},
    time::{Duration, Instant},
};

#[repr(C)]
#[derive(Clone, Copy)]
struct Luid {
    low: u32,
    high: u32,
}
#[repr(C)]
struct Adapter {
    luid: Luid,
    handle: u32,
}
#[repr(C)]
struct QueryInfo {
    handle: u32,
    kind: u32,
    data: *mut Metadata,
    size: u32,
}
#[repr(C, packed)]
#[derive(Default)]
struct Metadata {
    ordinal: u32,
    engine: u32,
    name: [u16; 32],
    flags: u32,
    gpu_mmu: u8,
    io_mmu: u8,
}
#[repr(C)]
struct Statistics {
    kind: u32,
    luid: Luid,
    padding: u32,
    process: usize,
    // D3DKMT_QUERYSTATISTICS_RESULT is a union. ADAPTER starts with
    // NbSegments and NodeCount. NODE starts with GlobalInformation.RunningTime.
    result: [u64; 97],
    node: u32,
    reserved: u32,
}
const _: () = {
    assert!(size_of::<Adapter>() == 12);
    assert!(size_of::<QueryInfo>() == 24);
    assert!(size_of::<Metadata>() == 78);
    assert!(size_of::<Statistics>() == 0x328);
    assert!(std::mem::offset_of!(Statistics, node) == 0x320);
};

type Open = unsafe extern "system" fn(*mut Adapter) -> i32;
type Close = unsafe extern "system" fn(*const u32) -> i32;
type Query = unsafe extern "system" fn(*const QueryInfo) -> i32;
type Stats = unsafe extern "system" fn(*mut Statistics) -> i32;

fn query(stats: Stats, luid: Luid, node: Option<u32>) -> Option<u64> {
    let mut s = Statistics {
        kind: if node.is_some() { 5 } else { 0 },
        luid,
        padding: 0,
        process: 0,
        result: [0; 97],
        node: node.unwrap_or(0),
        reserved: 0,
    };
    // SAFETY: the gdi32 export is live and the entire query is writable.
    (unsafe { stats(&mut s) } == 0).then_some(s.result[0])
}

fn engine_name(engine: u32, friendly: &[u16; 32]) -> String {
    let short = match engine {
        0 => {
            let end = friendly
                .iter()
                .position(|&ch| ch == 0)
                .unwrap_or(friendly.len());
            let text = String::from_utf16_lossy(&friendly[..end]);
            for (prefix, label) in [
                ("OFA_", "Optical Flow Accelerator"),
                ("JPEG_Decode_", "JPEG Decode"),
            ] {
                if let Some(tail) = text.strip_prefix(prefix) {
                    return format!("D3D {label} {tail}");
                }
            }
            if !text.is_empty() {
                return format!("D3D {text}");
            }
            "Other"
        }
        1 => "3D",
        2 => "Video Decode",
        3 => "Video Encode",
        4 => "Video Processing",
        5 => "Scene Assembly",
        6 => "Copy",
        7 => "Overlay",
        8 => "Crypto",
        _ => "Unknown",
    };
    format!("D3D {short}")
}

struct Node {
    name: String,
    rank: usize,
    last: Option<(Instant, u64)>,
}

fn nodes(names: Vec<String>) -> Vec<Node> {
    // Present physical ordinals in driver order. LHM assigns the identifier
    // after a stable name sort, including separate IDs for duplicate engines.
    let mut list: Vec<_> = names
        .into_iter()
        .map(|name| Node {
            name,
            rank: 0,
            last: None,
        })
        .collect();
    let mut by_name: Vec<_> = list.iter_mut().collect();
    // Names from this driver are ASCII. Use alphabetic ordering so "VR"
    // follows "Video", consistent with the compatibility provider.
    by_name.sort_by_cached_key(|node| node.name.to_ascii_lowercase());
    for (i, n) in by_name.into_iter().enumerate() {
        n.rank = i;
    }
    list
}

impl Node {
    fn load(&mut self, now: Instant, ticks: Option<u64>) -> Option<f64> {
        let (start, before) = std::mem::replace(&mut self.last, ticks.map(|t| (now, t)))?;
        let elapsed = now.checked_duration_since(start)?;
        if elapsed.is_zero() || elapsed > Duration::from_secs(5) {
            return None;
        }
        // Running time and the reference provider's wall time use 100 ns ticks.
        let delta = ticks?.checked_sub(before)?;
        Some((delta as f64 / (elapsed.as_secs_f64() * 100_000.)).min(100.))
    }
}

pub(crate) struct Engines {
    _gdi: SystemLibrary,
    stats: Stats,
    luid: Luid,
    nodes: Vec<Node>,
}

impl Engines {
    pub(crate) fn open(id: u64) -> Option<Self> {
        let gdi = SystemLibrary::load(c"gdi32.dll")?;
        // SAFETY: signatures follow the x64 WDK. Resolve before opening a
        // handle. Only the statistics function is retained with the library.
        let (open, close, info, stats) = unsafe {
            (
                transmute::<*mut _, Open>(gdi.symbol(c"D3DKMTOpenAdapterFromLuid")?),
                transmute::<*mut _, Close>(gdi.symbol(c"D3DKMTCloseAdapter")?),
                transmute::<*mut _, Query>(gdi.symbol(c"D3DKMTQueryAdapterInfo")?),
                transmute::<*mut _, Stats>(gdi.symbol(c"D3DKMTQueryStatistics")?),
            )
        };
        let luid = Luid {
            low: id as u32,
            high: (id >> 32) as u32,
        };
        let count = (query(stats, luid, None)? >> 32) as u32;
        if !(1..=256).contains(&count) {
            return None;
        }
        let mut adapter = Adapter { luid, handle: 0 };
        // SAFETY: valid output structure, handle closed below on every path.
        if unsafe { open(&mut adapter) } != 0 {
            return None;
        }
        let names: Option<Vec<_>> = (0..count)
            .map(|ordinal| {
                let mut data = Metadata {
                    ordinal,
                    ..Default::default()
                };
                let request = QueryInfo {
                    handle: adapter.handle,
                    kind: 25,
                    data: &mut data,
                    size: size_of::<Metadata>() as u32,
                };
                // SAFETY: NODEMETADATA uses a packed in/out buffer valid for the call.
                if unsafe { info(&request) } != 0 {
                    return None;
                }
                let name = data.name;
                Some(engine_name(data.engine, &name))
            })
            .collect();
        // SAFETY: D3DKMT_CLOSEADAPTER contains only the adapter handle.
        unsafe { close(&adapter.handle) };
        Some(Self {
            _gdi: gdi,
            stats,
            luid,
            nodes: nodes(names?),
        })
    }
    pub(crate) fn inventory(
        &mut self,
        inv: &mut Inventory,
        device: &str,
        model: &str,
        first_id: usize,
    ) {
        let now = Instant::now();
        for (i, node) in self.nodes.iter_mut().enumerate() {
            let value = node.load(now, query(self.stats, self.luid, Some(i as u32)));
            inv.add(Reading {
                kind: "load".into(),
                device: device.into(),
                model: model.into(),
                id: format!("{device}/load/{}", first_id + node.rank),
                name: node.name.clone(),
                value,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ids_follow_sorted_engine_names_but_preserve_driver_order() {
        let mut name = [0; 32];
        for (p, c) in name.iter_mut().zip("OFA_0".encode_utf16()) {
            *p = c;
        }
        assert_eq!(engine_name(0, &name), "D3D Optical Flow Accelerator 0");
        let video = nodes(vec![
            "D3D VR".into(),
            engine_name(2, &name),
            engine_name(3, &name),
        ]);
        assert_eq!(video.iter().map(|n| n.rank).collect::<Vec<_>>(), [2, 0, 1]);
        let list = nodes([7, 6, 1, 6].map(|n| engine_name(n, &name)).to_vec());
        assert_eq!(
            list.iter().map(|n| n.rank).collect::<Vec<_>>(),
            [3, 1, 0, 2]
        );
    }
    #[test]
    fn gpu_load_rejects_resets_gaps_and_stale_counters() {
        let t = Instant::now();
        let mut node = nodes(vec![String::new()]).pop().unwrap();
        let mut read = |sec, x| node.load(t + Duration::from_secs(sec), x);
        assert_eq!(read(0, Some(3)), None);
        assert_eq!(read(1, Some(2_500_003)), Some(25.));
        assert_eq!(read(2, Some(3)), None);
        assert_eq!(read(3, None), None);
        assert_eq!(read(4, Some(3)), None);
        assert_eq!(read(10, Some(3)), None);
        assert_eq!(read(11, Some(3)), Some(0.));
    }
}
