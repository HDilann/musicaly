use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;

#[cfg(target_os = "windows")]
const MUTEX_NAME: &str = "Local\\musicaly_single_instance_mutex_v1\0";
#[cfg(target_os = "windows")]
const PIPE_NAME: &str = "\\\\.\\pipe\\musicaly_ipc_v1\0";

pub struct SingleInstanceGuard {
    #[cfg(target_os = "windows")]
    handle: *mut std::ffi::c_void,
}

#[cfg(target_os = "windows")]
unsafe impl Send for SingleInstanceGuard {}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        #[cfg(target_os = "windows")]
        unsafe {
            if !self.handle.is_null() {
                windows_sys::Win32::Foundation::CloseHandle(self.handle);
            }
        }
    }
}

pub enum InstanceState {
    Primary(SingleInstanceGuard),
    Secondary,
}

/// Acquire a per-user named mutex. If another instance already holds it,
/// forward any CLI file path over the named pipe and signal `Secondary`.
#[cfg(target_os = "windows")]
pub fn acquire_or_forward(cli_path: Option<&PathBuf>) -> InstanceState {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    let wide: Vec<u16> = MUTEX_NAME.encode_utf16().collect();
    let handle = unsafe { CreateMutexW(std::ptr::null(), 1, wide.as_ptr()) };
    let last_err = unsafe { GetLastError() };

    crate::diagnostics::breadcrumb(&format!(
        "cli/single_instance check: handle_null={}, GetLastError={last_err}",
        handle.is_null()
    ));

    // Only exit early when another instance explicitly already owns the mutex.
    if last_err == ERROR_ALREADY_EXISTS {
        if !handle.is_null() {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(handle);
            }
        }
        send_to_primary(cli_path);
        return InstanceState::Secondary;
    }

    InstanceState::Primary(SingleInstanceGuard { handle })
}

#[cfg(not(target_os = "windows"))]
pub fn acquire_or_forward(_cli_path: Option<&PathBuf>) -> InstanceState {
    InstanceState::Primary(SingleInstanceGuard {})
}

#[cfg(target_os = "windows")]
fn send_to_primary(cli_path: Option<&PathBuf>) {
    use windows_sys::Win32::Foundation::{
        CloseHandle, GENERIC_WRITE, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, WriteFile, FILE_ATTRIBUTE_NORMAL, OPEN_EXISTING,
    };

    let payload = cli_path
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "__FOCUS__".to_string());

    let wide_pipe: Vec<u16> = PIPE_NAME.encode_utf16().collect();
    unsafe {
        let pipe = CreateFileW(
            wide_pipe.as_ptr(),
            GENERIC_WRITE,
            0,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        );
        if pipe != INVALID_HANDLE_VALUE {
            let bytes = payload.as_bytes();
            let mut written: u32 = 0;
            let _ = WriteFile(
                pipe,
                bytes.as_ptr(),
                bytes.len() as u32,
                &mut written,
                std::ptr::null_mut(),
            );
            CloseHandle(pipe);
        }
    }
}

/// Spawn a background named-pipe listener that forwards opened file paths
/// or focus requests into the primary instance.
#[cfg(target_os = "windows")]
pub fn spawn_ipc_listener() -> mpsc::Receiver<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::ReadFile;
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
        PIPE_TYPE_BYTE, PIPE_WAIT,
    };
    const PIPE_ACCESS_INBOUND: u32 = 0x0000_0001;

    let (tx, rx) = mpsc::channel::<String>();

    thread::Builder::new()
        .name("musicaly-ipc".into())
        .spawn(move || {
            let wide_pipe: Vec<u16> = PIPE_NAME.encode_utf16().collect();
            loop {
                unsafe {
                    let pipe = CreateNamedPipeW(
                        wide_pipe.as_ptr(),
                        PIPE_ACCESS_INBOUND,
                        PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                        1,
                        0,
                        4096,
                        0,
                        std::ptr::null(),
                    );
                    if pipe == INVALID_HANDLE_VALUE {
                        thread::sleep(std::time::Duration::from_millis(500));
                        continue;
                    }

                    let connected = ConnectNamedPipe(pipe, std::ptr::null_mut());
                    if connected != 0 {
                        let mut buf = [0u8; 4096];
                        let mut read: u32 = 0;
                        let ok = ReadFile(
                            pipe,
                            buf.as_mut_ptr(),
                            buf.len() as u32,
                            &mut read,
                            std::ptr::null_mut(),
                        );
                        if ok != 0 && read > 0 {
                            let msg = String::from_utf8_lossy(&buf[..read as usize])
                                .trim()
                                .to_string();
                            if !msg.is_empty() && tx.send(msg).is_err() {
                                DisconnectNamedPipe(pipe);
                                CloseHandle(pipe);
                                break;
                            }
                        }
                        DisconnectNamedPipe(pipe);
                    }
                    CloseHandle(pipe);
                }
            }
        })
        .ok();

    rx
}

#[cfg(not(target_os = "windows"))]
pub fn spawn_ipc_listener() -> mpsc::Receiver<String> {
    let (_tx, rx) = mpsc::channel();
    rx
}
