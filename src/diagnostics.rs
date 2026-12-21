use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn logs_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("musicaly")
        .join("logs")
}

fn timestamp_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn append_flushed(filename: &str, message: &str) {
    let dir = logs_dir();
    let _ = fs::create_dir_all(&dir);
    let path = dir.join(filename);
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "[{}] {message}", timestamp_ms());
        let _ = file.flush();
    }
}

/// Immediately append and flush a startup breadcrumb to `%LOCALAPPDATA%\musicaly\logs\startup.log`.
pub fn breadcrumb(step: &str) {
    append_flushed("startup.log", step);
}

/// Immediately append and flush a crash/error entry to `%LOCALAPPDATA%\musicaly\logs\crash.log`.
pub fn crash_log(message: &str) {
    append_flushed("crash.log", message);
    append_flushed("startup.log", &format!("CRASH: {message}"));
}

/// Show a native Windows error dialog so release builds (`windows_subsystem = "windows"`)
/// never silently exit on a panic or fatal startup error.
#[cfg(target_os = "windows")]
pub fn show_error_dialog(title: &str, message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

    let wide_title: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let wide_msg: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            wide_msg.as_ptr(),
            wide_title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(target_os = "windows"))]
pub fn show_error_dialog(_title: &str, _message: &str) {}
