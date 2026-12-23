// SPDX-License-Identifier: MPL-2.0
#![windows_subsystem = "windows"]
use coolersync::dashboard;

fn main() {
    let result = coolersync::Monitor::from_args()
        .and_then(|mut monitor| dashboard::run(move || monitor.poll()));
    if let Err(error) = result {
        #[link(name = "user32")]
        extern "system" {
            fn MessageBoxW(owner: usize, text: *const u16, title: *const u16, flags: u32) -> i32;
        }
        let text: Vec<_> = error.encode_utf16().chain([0]).collect();
        let title: Vec<_> = "CoolerSync".encode_utf16().chain([0]).collect();
        // SAFETY: both UTF-16 buffers remain live until the modal dialog returns.
        unsafe { MessageBoxW(0, text.as_ptr(), title.as_ptr(), 0x10) };
        std::process::exit(1);
    }
}
