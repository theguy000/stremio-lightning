//! Windows single-instance lock (named mutex) and deep-link IPC (named pipe).

use std::fs::OpenOptions;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, ERROR_PIPE_CONNECTED, HANDLE,
    INVALID_HANDLE_VALUE,
};
use windows::Win32::Storage::FileSystem::{ReadFile, PIPE_ACCESS_INBOUND};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE,
    PIPE_WAIT,
};
use windows::Win32::System::Threading::CreateMutexW;

use super::{decode_payload, encode_payload, Dispatcher};

pub(super) struct WinGuard {
    mutex: usize,
    pipe_name: String,
}

impl WinGuard {
    pub(super) fn cleanup(&mut self) {
        let _ = OpenOptions::new().write(true).open(&self.pipe_name);
        if self.mutex != 0 {
            unsafe {
                let _ = CloseHandle(HANDLE(self.mutex as *mut core::ffi::c_void));
            }
            self.mutex = 0;
        }
    }
}

pub(super) fn acquire(
    key: &str,
    targets: &[String],
    dispatcher: Arc<Dispatcher>,
    shutdown: Arc<AtomicBool>,
) -> Result<Option<WinGuard>, String> {
    let mutex_name = HSTRING::from(format!("Local\\{key}"));
    let pipe_name = format!("\\\\.\\pipe\\{key}");
    let handle = unsafe { CreateMutexW(None, false, PCWSTR(mutex_name.as_ptr())) }
        .map_err(|e| format!("CreateMutexW failed: {e}"))?;
    let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;

    if already_exists {
        unsafe {
            let _ = CloseHandle(handle);
        }
        send_to_pipe(&pipe_name, targets);
        return Ok(None);
    }

    let server_pipe = pipe_name.clone();
    std::thread::Builder::new()
        .name("single-instance-pipe".into())
        .spawn(move || serve_pipe(&server_pipe, dispatcher, shutdown))
        .map_err(|e| format!("failed to spawn single-instance thread: {e}"))?;

    Ok(Some(WinGuard {
        mutex: handle.0 as usize,
        pipe_name,
    }))
}

fn send_to_pipe(pipe_name: &str, targets: &[String]) {
    let payload = encode_payload(targets);
    for _ in 0..10 {
        if let Ok(mut file) = OpenOptions::new().write(true).open(pipe_name) {
            let _ = file.write_all(&payload);
            let _ = file.flush();
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn serve_pipe(pipe_name: &str, dispatcher: Arc<Dispatcher>, shutdown: Arc<AtomicBool>) {
    let wide = HSTRING::from(pipe_name);
    while !shutdown.load(Ordering::SeqCst) {
        let pipe = unsafe {
            CreateNamedPipeW(
                PCWSTR(wide.as_ptr()),
                PIPE_ACCESS_INBOUND,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                8,
                0,
                64 * 1024,
                0,
                None,
            )
        };
        if pipe == INVALID_HANDLE_VALUE {
            break;
        }
        let connected = unsafe { ConnectNamedPipe(pipe, None) }.is_ok()
            || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
        if connected && !shutdown.load(Ordering::SeqCst) {
            let mut data = Vec::new();
            let mut buf = [0u8; 4096];
            let mut read = 0u32;
            while unsafe { ReadFile(pipe, Some(&mut buf), Some(&mut read), None) }.is_ok()
                && read > 0
            {
                data.extend_from_slice(&buf[..read as usize]);
                if data.len() > 256 * 1024 {
                    break;
                }
            }
            if !data.is_empty() {
                let line = String::from_utf8_lossy(&data);
                dispatcher.deliver(decode_payload(&line));
            }
        }
        unsafe {
            let _ = DisconnectNamedPipe(pipe);
            let _ = CloseHandle(pipe);
        }
    }
}
