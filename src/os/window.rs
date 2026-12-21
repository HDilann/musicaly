use std::ffi::c_void;
use std::path::Path;
use std::process::Command;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// Apply Windows 11 DWM rounded corners, subtle border tint, and frame shadow.
#[cfg(target_os = "windows")]
pub fn apply_dwm_styling(hwnd_raw: isize) {
    use windows_sys::Win32::Graphics::Dwm::{
        DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWCP_ROUND, DWMWA_BORDER_COLOR,
        DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    };
    use windows_sys::Win32::UI::Controls::MARGINS;

    let hwnd = hwnd_raw as *mut c_void;
    unsafe {
        // Dark mode frame hint (attribute 20 on Win10 2004+ / Win11).
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &dark as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as u32,
        );

        // Windows 11 rounded corners.
        let corner: i32 = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            &corner as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as u32,
        );

        // Subtle dark translucent border (COLORREF 0x00BBGGRR).
        let border_color: u32 = 0x002A2624;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR as u32,
            &border_color as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );

        // 1px glass frame extension enables native drop shadow on frameless windows.
        let margins = MARGINS {
            cxLeftWidth: 1,
            cxRightWidth: 1,
            cyTopHeight: 1,
            cyBottomHeight: 1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
    }
}

#[cfg(not(target_os = "windows"))]
pub fn apply_dwm_styling(_hwnd_raw: isize) {}

/// Extract the Win32 HWND value as `isize` from an `iced` window handle.
pub fn extract_hwnd<H: HasWindowHandle>(handle: &H) -> Option<isize> {
    let wh = handle.window_handle().ok()?;
    match wh.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

/// Set or clear always-on-top z-order for a window (used by Mini Player).
#[cfg(target_os = "windows")]
pub fn set_always_on_top(hwnd_raw: isize, on_top: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOMOVE, SWP_NOSIZE, SWP_NOACTIVATE,
    };

    let hwnd = hwnd_raw as *mut c_void;
    let insert_after = if on_top { HWND_TOPMOST } else { HWND_NOTOPMOST };
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            insert_after,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

#[cfg(not(target_os = "windows"))]
pub fn set_always_on_top(_hwnd_raw: isize, _on_top: bool) {}

/// Bring an existing window to the foreground.
#[cfg(target_os = "windows")]
pub fn focus_window(hwnd_raw: isize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetForegroundWindow, ShowWindow, SW_RESTORE,
    };
    let hwnd = hwnd_raw as *mut c_void;
    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let _ = SetForegroundWindow(hwnd);
    }
}

#[cfg(not(target_os = "windows"))]
pub fn focus_window(_hwnd_raw: isize) {}

/// Reveal an audio file in Windows Explorer.
pub fn reveal_in_explorer(path: &Path) {
    let arg = format!("/select,\"{}\"", path.display());
    if let Err(err) = Command::new("explorer.exe").raw_arg_or_arg(&arg).spawn() {
        tracing::warn!("Failed to launch explorer.exe: {err}");
    }
}

trait CommandArgExt {
    fn raw_arg_or_arg(&mut self, s: &str) -> &mut Self;
}

impl CommandArgExt for Command {
    fn raw_arg_or_arg(&mut self, s: &str) -> &mut Self {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            self.raw_arg(s)
        }
        #[cfg(not(target_os = "windows"))]
        {
            self.arg(s)
        }
    }
}
