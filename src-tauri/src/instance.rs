//! Serialize access to the profile and Windows proxy in one logon session.
//! Hold the guard on the main thread until Tauri finishes its exit handlers.

#[cfg(windows)]
pub use windows::*;

#[cfg(windows)]
mod windows {
    use std::{
        io, ptr, thread,
        time::{Duration, Instant},
    };
    use windows_sys::{
        w,
        Win32::{
            Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT},
            System::Threading::{
                CreateMutexExW, ReleaseMutex, WaitForSingleObject, MUTEX_MODIFY_STATE,
                SYNCHRONIZATION_SYNCHRONIZE,
            },
            UI::WindowsAndMessaging::{
                FindWindowW, IsIconic, SetForegroundWindow, ShowWindowAsync, SW_RESTORE, SW_SHOW,
            },
        },
    };

    // A raw HANDLE also keeps this guard !Send. Windows mutex ownership is
    // thread-specific, so the acquiring thread must release it.
    #[must_use]
    pub struct Guard(HANDLE);

    impl Drop for Guard {
        fn drop(&mut self) {
            // SAFETY: the only constructor obtained ownership via a successful
            // wait, and this handle has never been shared or closed.
            unsafe {
                ReleaseMutex(self.0);
                CloseHandle(self.0);
            }
        }
    }

    fn lock(name: &str, wait_ms: u32) -> io::Result<Option<Guard>> {
        let name: Vec<_> = name.encode_utf16().chain([0]).collect();
        let deadline = Instant::now() + Duration::from_millis(wait_ms.into());
        let handle = loop {
            // SAFETY: the terminated name remains alive, and the default
            // security descriptor produces a non-inheritable handle.
            let handle = unsafe {
                CreateMutexExW(
                    ptr::null(),
                    name.as_ptr(),
                    0,
                    SYNCHRONIZATION_SYNCHRONIZE | MUTEX_MODIFY_STATE,
                )
            };
            if !handle.is_null() {
                break handle;
            }
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::PermissionDenied {
                return Err(error);
            }
            // UAC can use a different account. If it cannot open the old
            // mutex, wait for that process to release its last handle.
            if Instant::now() >= deadline {
                return Ok(None);
            }
            thread::sleep(Duration::from_millis(100));
        };
        let remaining = deadline.saturating_duration_since(Instant::now());
        // SAFETY: this is a live synchronizable handle. On failure it is
        // closed here, on successful acquisition Guard takes ownership.
        unsafe {
            match WaitForSingleObject(handle, remaining.as_millis() as u32) {
                WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Some(Guard(handle))),
                status => {
                    let error = io::Error::last_os_error();
                    CloseHandle(handle);
                    if status == WAIT_TIMEOUT {
                        Ok(None)
                    } else {
                        Err(error)
                    }
                }
            }
        }
    }

    const INSTANCE: &str = r"Local\app.restvpn.desktop";

    pub fn recovery_lock() -> io::Result<Option<Guard>> {
        lock(INSTANCE, 2_000)
    }

    pub fn acquire() -> Result<Guard, String> {
        // ShellExecuteW("runas") may start the elevated replacement before
        // the previous process has returned from its Tauri event loop.
        let wait_ms = if crate::system_proxy::is_admin() {
            8_000
        } else {
            0
        };
        if let Some(guard) = lock(INSTANCE, wait_ms)
            .map_err(|e| format!("Не удалось проверить запуск RestVPN: {e}"))?
        {
            return Ok(guard);
        }
        // SAFETY: both UTF-16 literals live for the duration of the call.
        // The window might still be starting or Windows might deny focus.
        unsafe {
            let window = FindWindowW(w!("Tauri Window"), w!("RestVPN"));
            if !window.is_null() && !std::env::args_os().any(|arg| arg == "--minimized") {
                if IsIconic(window) != 0 {
                    ShowWindowAsync(window, SW_RESTORE);
                } else {
                    ShowWindowAsync(window, SW_SHOW);
                }
                SetForegroundWindow(window);
            }
        }
        Err("RestVPN уже запущен".into())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn prevents_duplicate_but_allows_handoff_after_release() {
            let name = format!(r"Local\restvpn-test-{}", uuid::Uuid::new_v4());
            let first = lock(&name, 0).unwrap().unwrap();
            let (send, receive) = std::sync::mpsc::channel();
            let second = thread::spawn(move || {
                assert!(lock(&name, 0).unwrap().is_none());
                send.send(()).unwrap();
                let _guard = lock(&name, 3_000).unwrap().unwrap();
            });
            receive.recv().unwrap();
            drop(first);
            second.join().unwrap();
        }
    }
}

#[cfg(not(windows))]
pub struct Guard;

#[cfg(not(windows))]
pub fn acquire() -> Result<Guard, String> {
    Ok(Guard)
}
