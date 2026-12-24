// SPDX-License-Identifier: MPL-2.0
//! Fixed sensor profile. Never accept a module, register or port from the CLI.
mod intel;
mod nct;

use crate::windows::{machine_string, SystemLibrary};
use std::ffi::{c_char, c_void, CStr};
use std::mem::transmute;
use std::ptr::null_mut;

const INTEL: &[u8] = include_bytes!("../../../../.cache/pawnio/IntelMSR.bin");
const LPC: &[u8] = include_bytes!("../../../../.cache/pawnio/LpcIO.bin");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Error {
    NotInstalled,
    AccessDenied,
    Unsupported,
    Invalid,
    Busy,
    Os(u32),
}

type Handle = *mut c_void;
type Open = unsafe extern "system" fn(*mut Handle) -> i32;
type Load = unsafe extern "system" fn(Handle, *const u8, usize) -> i32;
type Execute = unsafe extern "system" fn(
    Handle,
    *const c_char,
    *const u64,
    usize,
    *mut u64,
    usize,
    *mut usize,
) -> i32;
type Close = unsafe extern "system" fn(Handle) -> i32;

fn check(hr: i32) -> Result<(), Error> {
    if hr >= 0 {
        Ok(())
    } else if hr as u32 == 0x80070005 {
        Err(Error::AccessDenied)
    } else {
        Err(Error::Os(hr as u32))
    }
}

// The driver validates the signatures of the bundled official modules.
// Each executor is private to one module and remains on its opening thread.
struct Module {
    _library: SystemLibrary,
    handle: Handle,
    execute: Execute,
    close: Close,
}
impl Module {
    fn open(bytes: &'static [u8]) -> Result<Self, Error> {
        let library = SystemLibrary::pawn_io().ok_or(Error::NotInstalled)?;
        let find = |name: &CStr| library.symbol(name).ok_or(Error::Unsupported);
        // SAFETY: Signatures match PawnIOLib.h (HRESULT API). Resolve every symbol
        // before opening a handle and keep the library alive through Drop.
        unsafe {
            let open = transmute::<Handle, Open>(find(c"pawnio_open")?);
            let load = transmute::<Handle, Load>(find(c"pawnio_load")?);
            let execute = transmute::<Handle, Execute>(find(c"pawnio_execute")?);
            let close = transmute::<Handle, Close>(find(c"pawnio_close")?);
            let mut handle = null_mut();
            check(open(&mut handle))?;
            if handle.is_null() || handle as isize == -1 {
                return Err(Error::Invalid);
            }
            let m = Self {
                _library: library,
                handle,
                execute,
                close,
            };
            check(load(m.handle, bytes.as_ptr(), bytes.len()))?;
            Ok(m)
        }
    }

    fn invoke(&self, name: &CStr, input: &[u64], output: &mut [u64]) -> Result<(), Error> {
        let mut count = 0;
        // SAFETY: Input/output sizes here are cell counts, not byte lengths.
        // The slices are valid and disjoint throughout the synchronous call.
        let hr = unsafe {
            (self.execute)(
                self.handle,
                name.as_ptr(),
                input.as_ptr(),
                input.len(),
                output.as_mut_ptr(),
                output.len(),
                &mut count,
            )
        };
        check(hr)?;
        if count != output.len() {
            return Err(Error::Invalid);
        }
        Ok(())
    }
    fn call(&self, name: &CStr, input: &[u64]) -> Result<(), Error> {
        self.invoke(name, input, &mut [])
    }
    fn read(&self, name: &CStr, input: &[u64]) -> Result<u64, Error> {
        let mut out = [0];
        self.invoke(name, input, &mut out)?;
        Ok(out[0])
    }
}
impl Drop for Module {
    fn drop(&mut self) {
        // SAFETY: Every successful open is balanced once, including load errors.
        unsafe {
            (self.close)(self.handle);
        }
    }
}

fn supported_board(vendor: &str, product: &str) -> bool {
    vendor
        .trim()
        .eq_ignore_ascii_case("Micro-Star International Co., Ltd.")
        && product
            .trim()
            .eq_ignore_ascii_case("PRO H610M-B DDR4 (MS-7D46)")
}

fn open_board() -> Result<nct::Board, Error> {
    const BIOS: &str = r"HARDWARE\DESCRIPTION\System\BIOS";
    let vendor = machine_string(BIOS, "BaseBoardManufacturer").ok_or(Error::Unsupported)?;
    let product = machine_string(BIOS, "BaseBoardProduct").ok_or(Error::Unsupported)?;
    if !supported_board(&vendor, &product) {
        return Err(Error::Unsupported);
    }
    nct::Board::open(Module::open(LPC)?)
}

pub(crate) struct Sensors {
    cpu: Result<intel::Package, Error>,
    board: Result<nct::Board, Error>,
    errors: [Option<Error>; 2],
}
impl Sensors {
    pub fn new() -> Self {
        Self {
            cpu: intel::Package::open(),
            board: open_board(),
            errors: [None; 2],
        }
    }
    pub fn poll(&mut self) -> [Option<u32>; 3] {
        // A busy ISA mutex is transient. Do not repeatedly probe unknown chips.
        if matches!(self.board, Err(Error::Busy)) {
            self.board = open_board();
        }
        let cpu = self
            .cpu
            .as_ref()
            .map_err(|e| *e)
            .and_then(intel::Package::poll);
        let board = self
            .board
            .as_ref()
            .map_err(|e| *e)
            .and_then(nct::Board::poll);
        self.errors = [cpu.err(), board.err()];
        let (temp, rpm) = board.unwrap_or_default();
        [cpu.ok(), temp, rpm]
    }
    pub fn inventory(&mut self, inv: &mut crate::sensors::Inventory) {
        if matches!(self.board, Err(Error::Busy)) {
            self.board = open_board();
        }
        let board = self
            .board
            .as_ref()
            .map_err(|e| *e)
            .and_then(|board| board.inventory(inv));
        let cpu = match &mut self.cpu {
            Ok(cpu) => cpu.inventory(inv),
            Err(e) => {
                if *e == Error::AccessDenied {
                    intel::unavailable(inv);
                }
                Err(*e)
            }
        };
        self.errors = [cpu.err(), board.err()];
        for (name, error) in ["CPU", "NCT6687D"].into_iter().zip(self.errors) {
            if let Some(error) = error {
                inv.warnings.push(format!("PawnIO {name} / {error:?}"));
            }
        }
    }
    pub fn diagnostics(&self) -> [String; 2] {
        self.errors
            .map(|e| e.map_or_else(|| "OK".to_owned(), |err| format!("{err:?}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limit_board_profile_and_classify_access_errors() {
        let vendor = "Micro-Star International Co., Ltd.";
        let board = "PRO H610M-B DDR4 (MS-7D46)";
        assert!(supported_board(vendor, board));
        assert!(!supported_board(vendor, "X870"));
        assert!(!supported_board("Other", board));
        assert_eq!(check(0x80070005u32 as i32), Err(Error::AccessDenied));
        assert_eq!(check(0), Ok(()));
    }
}
