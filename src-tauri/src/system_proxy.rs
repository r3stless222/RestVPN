//! Per-user Windows proxy, optional autostart and explicit elevation for TUN.
//! Keep the guard alive only while sing-box owns the local mixed listener.

pub use platform::*;

#[cfg(windows)]
mod platform {
    use std::{env, ffi::OsString, io, mem::size_of, os::windows::ffi::OsStrExt, ptr};
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        Networking::WinInet::{
            InternetSetOptionW, INTERNET_OPTION_PROXY_SETTINGS_CHANGED, INTERNET_OPTION_REFRESH,
            INTERNET_OPTION_SETTINGS_CHANGED,
        },
        Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY},
        System::Threading::{GetCurrentProcess, OpenProcessToken},
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    };
    use winreg::{
        enums::{HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE},
        types::ToRegValue,
        RegKey, RegValue,
    };

    const INTERNET: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    const SNAPSHOT: &str = r"Software\RestVPN\ProxyRecovery";
    const OWNER: &str = "OwnerPort";
    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const RUN_NAME: &str = env!("CARGO_PKG_NAME");

    fn optional<T>(result: io::Result<T>) -> io::Result<Option<T>> {
        match result {
            Ok(value) => Ok(Some(value)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn internet_settings() -> io::Result<RegKey> {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(INTERNET, KEY_QUERY_VALUE | KEY_SET_VALUE)
    }

    fn put_back(key: &RegKey, name: &str, value: &Option<RegValue>) -> io::Result<()> {
        match value {
            Some(raw) => key.set_raw_value(name, raw),
            None => optional(key.delete_value(name)).map(|_| ()),
        }
    }

    fn notify() {
        // SAFETY: these WinINet notifications use a null global handle and no buffer.
        for option in [
            INTERNET_OPTION_SETTINGS_CHANGED,
            INTERNET_OPTION_REFRESH,
            INTERNET_OPTION_PROXY_SETTINGS_CHANGED,
        ] {
            unsafe { InternetSetOptionW(ptr::null(), option, ptr::null(), 0) };
        }
    }

    struct Snapshot {
        server: Option<RegValue>,
        enabled: Option<RegValue>,
    }

    #[derive(Debug, PartialEq)]
    enum Restore {
        Nothing,
        AddressOnly,
        Both,
    }

    impl Snapshot {
        fn read(key: &RegKey) -> io::Result<Self> {
            Ok(Self {
                server: optional(key.get_raw_value("ProxyServer"))?,
                enabled: optional(key.get_raw_value("ProxyEnable"))?,
            })
        }

        fn persist(&self, port: u16) -> io::Result<()> {
            let (backup, _) = RegKey::predef(HKEY_CURRENT_USER)
                .create_subkey_with_flags(SNAPSHOT, KEY_QUERY_VALUE | KEY_SET_VALUE)?;
            // Even a malformed marker blocks new writes until recovery succeeds.
            if optional(backup.get_raw_value(OWNER))?.is_some() {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "Сначала необходимо восстановить предыдущие настройки прокси",
                ));
            }
            // Commit the marker last, before touching Internet Settings. A crash
            // before this point leaves only an incomplete, unused snapshot.
            put_back(&backup, "ProxyServer", &self.server)?;
            put_back(&backup, "ProxyEnable", &self.enabled)?;
            backup.set_value(OWNER, &u32::from(port))
        }

        fn restore_plan(&self, port: u16) -> Restore {
            // If another app or the user changed the address, leave both settings
            // alone. A manual change of the toggle alone is preserved as well.
            if self.server != Some(format!("127.0.0.1:{port}").to_reg_value()) {
                Restore::Nothing
            } else if self.enabled == Some(1u32.to_reg_value()) {
                Restore::Both
            } else {
                Restore::AddressOnly
            }
        }

        fn undo(&self, port: u16) -> io::Result<()> {
            let key = internet_settings()?;
            let plan = Self::read(&key)?.restore_plan(port);
            if plan != Restore::Nothing {
                if plan == Restore::Both {
                    put_back(&key, "ProxyEnable", &self.enabled)?;
                }
                put_back(&key, "ProxyServer", &self.server)?;
                notify();
            }
            // Delete only our own snapshot, including its marker, in one step.
            // A failed restore above leaves the snapshot in place for a retry.
            optional(RegKey::predef(HKEY_CURRENT_USER).delete_subkey(SNAPSHOT))?;
            Ok(())
        }
    }

    /// Call once after acquiring the app's single-instance lock.
    pub fn recover_proxy(port: u16) -> Result<(), String> {
        let recover = || -> io::Result<()> {
            let root = RegKey::predef(HKEY_CURRENT_USER);
            let Some(backup) = optional(root.open_subkey_with_flags(SNAPSHOT, KEY_QUERY_VALUE))?
            else {
                return Ok(());
            };
            let Some(owner) = optional(backup.get_value::<u32, _>(OWNER))? else {
                // Incomplete snapshot; Internet Settings were never changed.
                drop(backup);
                return root.delete_subkey(SNAPSHOT);
            };
            if port == 0 || owner != u32::from(port) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Снимок прокси принадлежит другому порту",
                ));
            }
            let snapshot = Snapshot::read(&backup)?;
            drop(backup);
            snapshot.undo(port)
        };
        recover().map_err(|e| format!("Не удалось восстановить прокси Windows: {e}"))
    }

    #[must_use = "Dropping the guard restores the previous Windows proxy"]
    pub struct ProxyGuard {
        snapshot: Snapshot,
        port: u16,
        active: bool,
        recovery: crate::lifecycle::ProxyRecovery,
    }

    impl ProxyGuard {
        pub fn enable(port: u16) -> Result<Self, String> {
            if port == 0 {
                return Err("Не задан порт локального прокси".into());
            }
            Self::install(port).map_err(|e| format!("Не удалось включить прокси Windows: {e}"))
        }

        fn install(port: u16) -> io::Result<Self> {
            let key = internet_settings()?;
            let snapshot = Snapshot::read(&key)?;
            let recovery = crate::lifecycle::ProxyRecovery::spawn()?;
            snapshot.persist(port)?;
            // Drop also rolls back a failed first or second registry write.
            let guard = Self {
                snapshot,
                port,
                active: true,
                recovery,
            };
            key.set_value("ProxyServer", &format!("127.0.0.1:{port}"))?;
            key.set_value("ProxyEnable", &1u32)?;
            notify();
            Ok(guard)
        }

        pub fn restore(&mut self) -> Result<(), String> {
            if self.active {
                self.snapshot
                    .undo(self.port)
                    .map_err(|e| format!("Не удалось восстановить прокси Windows: {e}"))?;
                self.active = false;
                self.recovery.disarm();
            }
            Ok(())
        }
    }

    impl Drop for ProxyGuard {
        fn drop(&mut self) {
            let _ = self.restore();
        }
    }

    pub fn is_admin() -> bool {
        let mut token = ptr::null_mut();
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut size = 0;
        // SAFETY: query our own token into a fixed-size stack buffer. Only the
        // token handle belongs to us, and it is closed on both query outcomes.
        unsafe {
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return false;
            }
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                ptr::addr_of_mut!(elevation).cast(),
                size_of::<TOKEN_ELEVATION>() as u32,
                &mut size,
            );
            CloseHandle(token);
            ok != 0 && elevation.TokenIsElevated != 0
        }
    }

    /// Only launch our own executable, with no inherited command-line options.
    /// The caller shuts down the old session after a successful UAC prompt.
    pub fn restart_elevated() -> Result<(), String> {
        if is_admin() {
            return Err("Приложение уже запущено с правами администратора".into());
        }
        let path = env::current_exe().map_err(|e| e.to_string())?;
        let exe: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
        let verb: Vec<_> = "runas".encode_utf16().chain([0]).collect();
        // SAFETY: both UTF-16 buffers are NUL-terminated and live through the call.
        let status = unsafe {
            ShellExecuteW(
                ptr::null_mut(),
                verb.as_ptr(),
                exe.as_ptr(),
                ptr::null(),
                ptr::null(),
                SW_SHOWNORMAL,
            )
        } as isize;
        if status <= 32 {
            return Err(format!("Перезапуск отменён или недоступен (код {status})"));
        }
        Ok(())
    }

    fn startup_command(minimized: bool) -> io::Result<OsString> {
        let mut command = OsString::from("\"");
        command.push(env::current_exe()?);
        command.push("\"");
        if minimized {
            command.push(" --minimized");
        }
        if command.encode_wide().count() > 260 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Слишком длинный путь для автозапуска Windows",
            ));
        }
        Ok(command)
    }

    /// Some(false) is the original, visible startup command.
    pub fn autostart() -> Option<bool> {
        let value = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(RUN, KEY_QUERY_VALUE)
            .and_then(|key| key.get_value::<OsString, _>(RUN_NAME))
            .ok()?;
        [false, true]
            .into_iter()
            .find(|&minimized| startup_command(minimized).is_ok_and(|command| command == value))
    }

    pub fn set_autostart(enabled: bool, minimized: bool) -> Result<(), String> {
        let change = || -> io::Result<()> {
            let root = RegKey::predef(HKEY_CURRENT_USER);
            if enabled {
                let command = startup_command(minimized)?;
                let (key, _) = root.create_subkey_with_flags(RUN, KEY_SET_VALUE)?;
                key.set_value(RUN_NAME, &command)?;
            } else if let Some(key) = optional(root.open_subkey_with_flags(RUN, KEY_SET_VALUE))? {
                optional(key.delete_value(RUN_NAME))?;
            }
            Ok(())
        };
        change().map_err(|e| format!("Не удалось изменить автозапуск Windows: {e}"))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn recovery_respects_manual_proxy_changes() {
            let mut active = Snapshot {
                server: Some("127.0.0.1:8080".to_reg_value()),
                enabled: Some(1u32.to_reg_value()),
            };
            assert_eq!(active.restore_plan(8080), Restore::Both);
            assert_eq!(active.restore_plan(8081), Restore::Nothing);
            active.enabled = Some(0u32.to_reg_value());
            assert_eq!(active.restore_plan(8080), Restore::AddressOnly);
            active.server = Some("proxy.example.org:8080".to_reg_value());
            assert_eq!(active.restore_plan(8080), Restore::Nothing);
            active.server = None;
            assert_eq!(active.restore_plan(8080), Restore::Nothing);
        }

        #[test]
        fn snapshot_distinguishes_absent_keys_from_denied_access() {
            let missing = optional::<u32>(Err(io::ErrorKind::NotFound.into()));
            let denied = optional::<u32>(Err(io::ErrorKind::PermissionDenied.into()));
            assert_eq!(missing.unwrap(), None);
            assert_eq!(denied.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        }

        #[test]
        fn autostart_quotes_only_the_current_executable() {
            let mut expected = OsString::from("\"");
            expected.push(env::current_exe().unwrap());
            expected.push("\"");
            if expected.encode_wide().count() > 260 {
                assert!(startup_command(false).is_err());
            } else {
                assert_eq!(startup_command(false).unwrap(), expected);
                expected.push(" --minimized");
                if expected.encode_wide().count() <= 260 {
                    assert_eq!(startup_command(true).unwrap(), expected);
                } else {
                    assert!(startup_command(true).is_err());
                }
            }
        }
    }
}

#[cfg(not(windows))]
mod platform {
    const UNSUPPORTED: &str = "Функция доступна только в Windows";

    pub fn recover_proxy(_: u16) -> Result<(), String> {
        Ok(())
    }

    pub struct ProxyGuard;

    impl ProxyGuard {
        pub fn enable(_: u16) -> Result<Self, String> {
            Err(UNSUPPORTED.into())
        }

        pub fn restore(&mut self) -> Result<(), String> {
            Ok(())
        }
    }

    pub fn is_admin() -> bool {
        false
    }

    pub fn restart_elevated() -> Result<(), String> {
        Err(UNSUPPORTED.into())
    }

    pub fn autostart() -> Option<bool> {
        None
    }

    pub fn set_autostart(_: bool, _: bool) -> Result<(), String> {
        Err(UNSUPPORTED.into())
    }
}
