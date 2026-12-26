//! Per-user storage for imported profiles and subscription URLs. Only DPAPI
//! ciphertext reaches the destination or its temporary sibling.

pub use platform::{load, save};

#[cfg(windows)]
mod platform {
    use std::{
        fs::{self, OpenOptions},
        io::{self, Write},
        path::Path,
        ptr, slice,
    };
    use uuid::Uuid;
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{
            CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        },
    };

    enum Operation {
        Protect,
        Unprotect,
    }

    fn dpapi(data: &[u8], operation: Operation) -> io::Result<Vec<u8>> {
        let input = CRYPT_INTEGER_BLOB {
            cbData: data.len().try_into().map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidInput, "Хранилище слишком велико")
            })?,
            pbData: data.as_ptr().cast_mut(),
        };
        let mut output = CRYPT_INTEGER_BLOB::default();
        // SAFETY: DPAPI reads input synchronously, writes a newly allocated
        // output blob and receives no optional description or UI pointers.
        let success = unsafe {
            match operation {
                Operation::Protect => CryptProtectData(
                    &input,
                    ptr::null(),
                    ptr::null(),
                    ptr::null(),
                    ptr::null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut output,
                ),
                Operation::Unprotect => CryptUnprotectData(
                    &input,
                    ptr::null_mut(),
                    ptr::null(),
                    ptr::null(),
                    ptr::null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut output,
                ),
            }
        };
        if success == 0 {
            return Err(io::Error::last_os_error());
        }
        if output.pbData.is_null() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        // SAFETY: this buffer belongs exclusively to us after a successful call.
        // Clear the plaintext copy before returning its allocation to Windows.
        unsafe {
            let bytes = slice::from_raw_parts_mut(output.pbData, output.cbData as usize);
            let result = bytes.to_vec();
            if matches!(operation, Operation::Unprotect) {
                for byte in bytes {
                    ptr::write_volatile(byte, 0);
                }
            }
            LocalFree(output.pbData.cast());
            Ok(result)
        }
    }

    fn replace(path: &Path, ciphertext: &[u8]) -> io::Result<()> {
        let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        fs::create_dir_all(parent)?;
        let temp = parent.join(format!(".{}.tmp", Uuid::new_v4()));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        let write = file.write_all(ciphertext).and_then(|_| file.sync_all());
        drop(file);
        // Rename on the same volume, without a gap where the old file is gone.
        if let Err(error) = write.and_then(|_| fs::rename(&temp, path)) {
            let _ = fs::remove_file(&temp);
            return Err(error);
        }
        Ok(())
    }

    pub fn save(path: &Path, data: &[u8]) -> Result<(), String> {
        let ciphertext =
            dpapi(data, Operation::Protect).map_err(|e| format!("Ошибка шифрования DPAPI: {e}"))?;
        replace(path, &ciphertext).map_err(|e| format!("Не удалось сохранить профили: {e}"))
    }

    pub fn load(path: &Path) -> Result<Option<Vec<u8>>, String> {
        let ciphertext = match fs::read(path) {
            Ok(data) => data,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(format!("Не удалось прочитать профили: {error}")),
        };
        dpapi(&ciphertext, Operation::Unprotect)
            .map(Some)
            .map_err(|e| {
                format!("Не удалось расшифровать профили в этой учётной записи Windows: {e}")
            })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn protected_profiles_round_trip_and_replace_without_plaintext_files() {
            let dir = std::env::temp_dir().join(format!("restvpn-{}", Uuid::new_v4()));
            let path = dir.join("профили.bin");
            let data = b"https://example.invalid/subscription/test-token";
            assert_eq!(load(&path).unwrap(), None);
            save(&path, data).unwrap();
            assert_eq!(load(&path).unwrap().unwrap(), data);
            assert!(!fs::read(&path)
                .unwrap()
                .windows(data.len())
                .any(|s| s == data));

            save(&path, b"updated").unwrap();
            assert_eq!(load(&path).unwrap().unwrap(), b"updated");
            assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
            let blocked = dir.join("existing-directory");
            fs::create_dir(&blocked).unwrap();
            assert!(save(&blocked, b"never written").is_err());
            fs::remove_dir(blocked).unwrap();
            assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
            fs::write(&path, b"invalid").unwrap();
            assert!(load(&path).is_err());
            assert_eq!(fs::read(&path).unwrap(), b"invalid");
            fs::remove_file(path).unwrap();
            fs::remove_dir(dir).unwrap();
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use std::path::Path;

    pub fn load(_: &Path) -> Result<Option<Vec<u8>>, String> {
        Ok(None)
    }

    pub fn save(_: &Path, _: &[u8]) -> Result<(), String> {
        Err("Для защищённого хранения профилей необходима Windows".into())
    }
}
