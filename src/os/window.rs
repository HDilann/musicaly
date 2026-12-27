use std::ffi::c_void;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use raw_window_handle::{HasWindowHandle, RawWindowHandle};

static ORIGINAL_WNDPROC: AtomicIsize = AtomicIsize::new(0);
static IS_MINI_MODE: AtomicBool = AtomicBool::new(false);

const MIN_NORMAL_WIDTH: f32 = 720.0;
const MIN_NORMAL_HEIGHT: f32 = 520.0;
const RESIZE_BORDER_LOGICAL: f32 = 8.0;
const HEADER_HEIGHT_LOGICAL: f32 = 44.0;
const HEADER_LEFT_EXCLUDE_LOGICAL: f32 = 54.0;
// Covers `•••` + divider + 3 circular traffic-light dots (Green, Yellow, Red) + right padding.
const HEADER_RIGHT_EXCLUDE_LOGICAL: f32 = 148.0;

pub fn set_mini_mode_flag(enabled: bool) {
    IS_MINI_MODE.store(enabled, Ordering::Relaxed);
}

/// Apply Windows 11 DWM rounded corners, subtle border tint, frame shadow,
/// and install a safe Win32 subclass proc for native resize borders, Aero Snap,
/// taskbar-safe maximizing, and monitor-refresh-rate `HTCAPTION` dragging.
#[cfg(target_os = "windows")]
pub fn apply_dwm_styling(hwnd_raw: isize) {
    use windows_sys::Win32::Graphics::Dwm::{
        DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWCP_ROUND, DWMWA_BORDER_COLOR,
        DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    };
    use windows_sys::Win32::UI::Controls::MARGINS;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWLP_WNDPROC, GWL_STYLE,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
        WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_THICKFRAME,
    };

    let hwnd = hwnd_raw as *mut c_void;
    unsafe {
        // Ensure native resize, minimize, and maximize styles exist even with decorations: false.
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let desired = style | (WS_THICKFRAME | WS_MAXIMIZEBOX | WS_MINIMIZEBOX) as isize;
        if desired != style {
            SetWindowLongPtrW(hwnd, GWL_STYLE, desired);
        }

        // Subclass once so WM_NCCALCSIZE, WM_GETMINMAXINFO, and WM_NCHITTEST run natively.
        if ORIGINAL_WNDPROC.load(Ordering::Acquire) == 0 {
            let prev = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, subclass_wnd_proc as usize as isize);
            if prev != 0 {
                ORIGINAL_WNDPROC.store(prev, Ordering::Release);
            }
        }

        // Dark mode frame hint (attribute 20 on Win10 2004+ / Win11).
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &dark as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as u32,
        );

        // Windows 11 native rounded corners.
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

        // 1px glass frame extension enables native drop shadow & rounded corners on frameless windows.
        let margins = MARGINS {
            cxLeftWidth: 1,
            cxRightWidth: 1,
            cyTopHeight: 1,
            cyBottomHeight: 1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);

        // Notify DWM/Win32 of frame style changes immediately.
        let _ = SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

#[cfg(target_os = "windows")]
unsafe extern "system" fn subclass_wnd_proc(
    hwnd: windows_sys::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
) -> windows_sys::Win32::Foundation::LRESULT {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, ScreenToClient, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, DefWindowProcW, GetClientRect, IsZoomed, HTBOTTOM, HTBOTTOMLEFT,
        HTBOTTOMRIGHT, HTCAPTION, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, MINMAXINFO,
        NCCALCSIZE_PARAMS, WM_GETMINMAXINFO, WM_NCCALCSIZE, WM_NCHITTEST,
    };

    let orig_ptr = ORIGINAL_WNDPROC.load(Ordering::Acquire);
    let call_orig = |h, m, w, l| {
        if orig_ptr != 0 {
            let proc_fn: windows_sys::Win32::UI::WindowsAndMessaging::WNDPROC =
                std::mem::transmute(orig_ptr);
            CallWindowProcW(proc_fn, h, m, w, l)
        } else {
            DefWindowProcW(h, m, w, l)
        }
    };

    match msg {
        WM_NCCALCSIZE => {
            if wparam != 0 && lparam != 0 {
                let params = &mut *(lparam as *mut NCCALCSIZE_PARAMS);
                // When maximized, clamp client area to the monitor work area so the taskbar stays visible.
                if IsZoomed(hwnd) != 0 {
                    let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                    if !monitor.is_null() {
                        let mut mi: MONITORINFO = std::mem::zeroed();
                        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
                        if GetMonitorInfoW(monitor, &mut mi) != 0 {
                            params.rgrc[0] = mi.rcWork;
                        }
                    }
                }
            }
            0
        }
        WM_GETMINMAXINFO => {
            let ret = call_orig(hwnd, msg, wparam, lparam);
            if lparam != 0 && !IS_MINI_MODE.load(Ordering::Relaxed) {
                let dpi = GetDpiForWindow(hwnd).max(96) as f32;
                let scale = dpi / 96.0;
                let info = &mut *(lparam as *mut MINMAXINFO);
                info.ptMinTrackSize.x = (MIN_NORMAL_WIDTH * scale).round() as i32;
                info.ptMinTrackSize.y = (MIN_NORMAL_HEIGHT * scale).round() as i32;
            }
            ret
        }
        WM_NCHITTEST => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let mut pt = POINT { x, y };
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };

            if ScreenToClient(hwnd, &mut pt) != 0 && GetClientRect(hwnd, &mut rc) != 0 {
                let dpi = GetDpiForWindow(hwnd).max(96) as f32;
                let scale = dpi / 96.0;
                let border = (RESIZE_BORDER_LOGICAL * scale).round() as i32;
                let header_h = (HEADER_HEIGHT_LOGICAL * scale).round() as i32;
                let left_excl = (HEADER_LEFT_EXCLUDE_LOGICAL * scale).round() as i32;
                let right_excl = (HEADER_RIGHT_EXCLUDE_LOGICAL * scale).round() as i32;
                let width = rc.right - rc.left;
                let height = rc.bottom - rc.top;

                if IsZoomed(hwnd) == 0 && !IS_MINI_MODE.load(Ordering::Relaxed) {
                    let on_left = pt.x >= 0 && pt.x < border;
                    let on_right = pt.x >= width - border && pt.x <= width;
                    let on_top = pt.y >= 0 && pt.y < border;
                    let on_bottom = pt.y >= height - border && pt.y <= height;

                    if on_top && on_left {
                        return HTTOPLEFT as isize;
                    }
                    if on_top && on_right {
                        return HTTOPRIGHT as isize;
                    }
                    if on_bottom && on_left {
                        return HTBOTTOMLEFT as isize;
                    }
                    if on_bottom && on_right {
                        return HTBOTTOMRIGHT as isize;
                    }
                    if on_left {
                        return HTLEFT as isize;
                    }
                    if on_right {
                        return HTRIGHT as isize;
                    }
                    if on_top {
                        return HTTOP as isize;
                    }
                    if on_bottom {
                        return HTBOTTOM as isize;
                    }
                }

                // Native DWM compositor dragging on the empty header band (monitor full Hz).
                if !IS_MINI_MODE.load(Ordering::Relaxed)
                    && pt.y >= 0
                    && pt.y < header_h
                    && pt.x >= left_excl
                    && pt.x <= (width - right_excl).max(left_excl)
                {
                    return HTCAPTION as isize;
                }
            }

            call_orig(hwnd, msg, wparam, lparam)
        }
        _ => call_orig(hwnd, msg, wparam, lparam),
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
        SetWindowPos, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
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

/// Return `true` if the given window rectangle intersects any connected monitor's work area.
#[cfg(target_os = "windows")]
pub fn is_rect_on_any_monitor(x: f32, y: f32, w: f32, h: f32) -> bool {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{MonitorFromRect, MONITOR_DEFAULTTONULL};

    let rc = RECT {
        left: x.round() as i32,
        top: y.round() as i32,
        right: (x + w).round() as i32,
        bottom: (y + h).round() as i32,
    };
    unsafe { !MonitorFromRect(&rc, MONITOR_DEFAULTTONULL).is_null() }
}

#[cfg(not(target_os = "windows"))]
pub fn is_rect_on_any_monitor(_x: f32, _y: f32, _w: f32, _h: f32) -> bool {
    true
}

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
