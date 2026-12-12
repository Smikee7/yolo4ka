#![cfg(windows)]

use std::ptr::null_mut;
use windows_sys::Win32::UI::{Shell::ExtractIconExW, WindowsAndMessaging::DestroyIcon};

#[test]
fn explorer_can_extract_both_icon_sizes_from_the_built_exe() {
    let exe: Vec<u16> = env!("CARGO_BIN_EXE_elochka")
        .encode_utf16()
        .chain([0])
        .collect();
    let (mut large, mut small) = (null_mut(), null_mut());
    // Test the actual binary, not a runtime tray icon or the source .ico.
    unsafe {
        ExtractIconExW(exe.as_ptr(), 0, &mut large, &mut small, 1);
        for icon in [large, small] {
            if !icon.is_null() {
                DestroyIcon(icon);
            }
        }
    }
    assert!(!large.is_null(), "missing large Explorer icon");
    assert!(!small.is_null(), "missing small Explorer icon");
}
