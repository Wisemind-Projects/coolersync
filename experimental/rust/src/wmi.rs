// SPDX-License-Identifier: MPL-2.0
//! Local WMI fallback for a missing PDH package-power sample. No COM objects
//! survive the call, so the polling worker can exit or move between samples.

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

const QUERY: &str = "SELECT Name,Power FROM Win32_PerfFormattedData_PowerMeterCounter_EnergyMeter \
                     WHERE Name='RAPL_Package0_PKG'";
type Ptr = *mut c_void;
type Text = *const u16;
#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);
const LOCATOR: Guid = Guid(
    0x4590f811,
    0x1d3a,
    0x11d0,
    [0x89, 0x1f, 0, 0xaa, 0, 0x4b, 0x2e, 0x24],
);
const I_LOCATOR: Guid = Guid(
    0xdc12a687,
    0x737f,
    0x11cf,
    [0x88, 0x4d, 0, 0xaa, 0, 0x4b, 0x2e, 0x24],
);

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(reserved: Ptr, flags: u32) -> i32;
    fn CoUninitialize();
    fn CoCreateInstance(
        class: *const Guid,
        outer: Ptr,
        context: u32,
        iid: *const Guid,
        out: *mut Ptr,
    ) -> i32;
    fn CoSetProxyBlanket(
        proxy: Ptr,
        authn: u32,
        authz: u32,
        principal: Text,
        level: u32,
        impersonation: u32,
        identity: Ptr,
        flags: u32,
    ) -> i32;
}
#[link(name = "oleaut32")]
extern "system" {
    fn SysAllocString(text: Text) -> Text;
    fn SysFreeString(text: Text);
    fn SysStringLen(text: Text) -> u32;
    fn VariantClear(value: *mut Variant) -> i32;
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: only created on S_OK or S_FALSE, dropped last on this thread.
        unsafe { CoUninitialize() }
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

struct Bstr(Text);
impl Bstr {
    fn new(text: &str) -> Option<Self> {
        // SAFETY: SysAllocString copies the terminated UTF-16 string.
        let ptr = unsafe { SysAllocString(wide(text).as_ptr()) };
        if ptr.is_null() {
            return None;
        }
        Some(Self(ptr))
    }
}
impl Drop for Bstr {
    fn drop(&mut self) {
        // SAFETY: sole owner of the allocated input string.
        unsafe { SysFreeString(self.0) }
    }
}

// wbemcli.h: each interface starts with IUnknown. Only declare the one
// method we call on each interface and skip its unused predecessors.
#[repr(C)]
struct Vtable<F, const SKIP: usize> {
    _query_addref: [usize; 2],
    release: unsafe extern "system" fn(Ptr) -> u32,
    _unused: [usize; SKIP],
    method: F,
}
struct Com<F, const SKIP: usize>(*mut *const Vtable<F, SKIP>);
impl<F: Copy, const SKIP: usize> Com<F, SKIP> {
    // The caller must match the returned COM interface to its vtable below.
    unsafe fn receive(call: impl FnOnce(*mut Ptr) -> i32) -> Option<Self> {
        let mut ptr = null_mut();
        if call(&mut ptr) < 0 || ptr.is_null() {
            return None;
        }
        Some(Self(ptr.cast()))
    }
    fn method(&self) -> F {
        // SAFETY: receive acquired a reference to this specific interface.
        unsafe { (**self.0).method }
    }
}
impl<F, const SKIP: usize> Drop for Com<F, SKIP> {
    fn drop(&mut self) {
        // SAFETY: every owned interface has IUnknown::Release in slot 2.
        unsafe { ((**self.0).release)(self.0.cast()) };
    }
}

type Locator =
    Com<unsafe extern "system" fn(Ptr, Text, Text, Text, Text, i32, Text, Ptr, *mut Ptr) -> i32, 0>;
type Services = Com<unsafe extern "system" fn(Ptr, Text, Text, i32, Ptr, *mut Ptr) -> i32, 17>;
type Enumerator = Com<unsafe extern "system" fn(Ptr, i32, u32, *mut Ptr, *mut u32) -> i32, 1>;
type Row =
    Com<unsafe extern "system" fn(Ptr, Text, i32, *mut Variant, *mut i32, *mut i32) -> i32, 1>;

#[repr(C)]
union Data {
    text: Text,
    number32: u32,
    number64: u64,
    storage: [u64; 2],
}
#[repr(C)]
struct Variant {
    kind: u16,
    reserved: [u16; 3],
    data: Data,
}
const _: () = assert!(std::mem::size_of::<Variant>() == 24);

impl Variant {
    fn get(row: &Row, field: &str) -> Option<Self> {
        let mut value = Self {
            kind: 0,
            reserved: [0; 3],
            data: Data { storage: [0; 2] },
        };
        // SAFETY: IWbemClassObject::Get receives a terminated field name and
        // writable VT_EMPTY value. The two optional outputs are not needed.
        let hr = unsafe {
            (row.method())(
                row.0.cast(),
                wide(field).as_ptr(),
                0,
                &mut value,
                null_mut(),
                null_mut(),
            )
        };
        (hr >= 0).then_some(value)
    }

    fn text(&self) -> Option<String> {
        if self.kind != 8 {
            // VT_BSTR
            return None;
        }
        // SAFETY: read only the active field. SysStringLen counts UTF-16
        // units, including embedded NULs, while the VARIANT owns the BSTR.
        unsafe {
            let ptr = self.data.text;
            if ptr.is_null() {
                return None;
            }
            let len = SysStringLen(ptr) as usize;
            if len > 32 {
                return None;
            }
            String::from_utf16(std::slice::from_raw_parts(ptr, len)).ok()
        }
    }

    fn watts(&self, name: &str) -> Option<f64> {
        if name != "RAPL_Package0_PKG" {
            return None;
        }
        // WMI normally exposes CIM_UINT64 as decimal VT_BSTR. Also accept
        // direct integers. Negative signed values fail the unsigned bound.
        let mw = match self.kind {
            8 => self.text()?.parse::<u64>().ok()?,
            // SAFETY: VT_I4 / VT_UI4 and VT_I8 / VT_UI8 respectively.
            3 | 19 => u64::from(unsafe { self.data.number32 }),
            20 | 21 => unsafe { self.data.number64 },
            _ => return None,
        };
        (1..=1_000_000).contains(&mw).then_some(mw as f64 / 1000.0)
    }
}
impl Drop for Variant {
    fn drop(&mut self) {
        // SAFETY: release fields of the initialized VARIANT exactly once.
        unsafe { VariantClear(self) };
    }
}

fn read() -> Option<f64> {
    // SAFETY: all interface types and method offsets follow wbemcli.h.
    // Input strings and out parameters remain live through each call.
    unsafe {
        let _apartment = match CoInitializeEx(null_mut(), 0) {
            0 | 1 => Some(Apartment),
            hr if hr as u32 == 0x80010106 => None, // RPC_E_CHANGED_MODE: use caller's apartment.
            _ => return None,
        };
        let locator =
            Locator::receive(|out| CoCreateInstance(&LOCATOR, null_mut(), 1, &I_LOCATOR, out))?;
        let namespace = Bstr::new(r"root\CIMV2")?;
        let services = Services::receive(|out| {
            // IWbemLocator::ConnectServer, local credentials and bounded connect.
            (locator.method())(
                locator.0.cast(),
                namespace.0,
                null(),
                null(),
                null(),
                0x80,
                null(),
                null_mut(),
                out,
            )
        })?;
        // WINNT, CALL, IMPERSONATE on this proxy only. Leave process-wide
        // COM security settings untouched.
        if CoSetProxyBlanket(services.0.cast(), 10, 0, null(), 3, 3, null_mut(), 0) < 0 {
            return None;
        }
        let language = Bstr::new("WQL")?;
        let query = Bstr::new(QUERY)?;
        let rows = Enumerator::receive(|out| {
            // IWbemServices::ExecQuery, RETURN_IMMEDIATELY | FORWARD_ONLY.
            (services.method())(
                services.0.cast(),
                language.0,
                query.0,
                0x10 | 0x20,
                null_mut(),
                out,
            )
        })?;
        let mut count = 0;
        let row = Row::receive(|out| {
            // IEnumWbemClassObject::Next, one row and the original 4 s timeout.
            (rows.method())(rows.0.cast(), 4000, 1, out, &mut count)
        })?;
        if count != 1 {
            return None;
        }
        let name = Variant::get(&row, "Name")?.text()?;
        Variant::get(&row, "Power")?.watts(&name)
    }
}

pub(crate) fn package_watts() -> Option<f64> {
    let start = Instant::now();
    let watts = read()?;
    (start.elapsed() <= Duration::from_secs(5)).then_some(watts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_package_meter_and_valid_milliwatts_are_accepted() {
        let meter = "RAPL_Package0_PKG";
        let value = |number32| Variant {
            kind: 3,
            reserved: [0; 3],
            data: Data { number32 },
        };
        assert_eq!(value(57_212).watts(meter), Some(57.212));
        assert_eq!(value(1).watts(meter), Some(0.001));
        assert_eq!(value(1_000_000).watts(meter), Some(1000.0));
        for mw in [0, 1_000_001, u32::MAX] {
            assert_eq!(value(mw).watts(meter), None);
        }
        for other in ["_Total", "rapl_package0_pkg", "RAPL_Package1_PKG"] {
            assert_eq!(value(57_212).watts(other), None);
        }
    }

    #[test]
    fn wmi_uint64_strings_and_nulls() {
        let meter = "RAPL_Package0_PKG";
        for (text, expected) in [
            ("57212", Some(57.212)),
            ("", None),
            ("0", None),
            ("1.2", None),
            ("-500", None),
            ("18446744073709551616", None),
        ] {
            // SAFETY: the VARIANT owns the copy until VariantClear.
            let text = unsafe { SysAllocString(wide(text).as_ptr()) };
            let v = Variant {
                kind: 8,
                reserved: [0; 3],
                data: Data { text },
            };
            assert_eq!(v.watts(meter), expected);
        }
        let null = Variant {
            kind: 1,
            reserved: [0; 3],
            data: Data { storage: [0; 2] },
        };
        assert_eq!(null.watts(meter), None);
    }

    #[test]
    #[ignore = "requires a live local WMI RAPL_Package0_PKG energy meter"]
    fn read_local_wmi_package_power() {
        let watts = package_watts().expect("WMI package power unavailable");
        assert!(watts > 0.0 && watts <= 1000.0);
    }
}
