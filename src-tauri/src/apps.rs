use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Clone, Deserialize)]
pub struct Mode {
    pub routing: String,
    pub tun: bool,
    pub split: Option<Split>,
}

#[derive(Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Split {
    Off,
    Include { apps: Vec<String> },
    Exclude { apps: Vec<String> },
}

fn valid(name: &str) -> bool {
    name.len() > 4
        && name.encode_utf16().count() <= 255
        && name.to_ascii_lowercase().ends_with(".exe")
        && name.trim() == name
        && !name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
        && !name.chars().any(char::is_control)
}

impl Mode {
    pub fn bypass(&self) -> Result<Option<Value>, String> {
        if !self.tun {
            return Ok(None);
        }
        let (apps, invert) = match &self.split {
            None | Some(Split::Off) => return Ok(None),
            Some(Split::Include { apps }) => (apps, true),
            Some(Split::Exclude { apps }) => (apps, false),
        };
        if apps.is_empty() || apps.len() > 256 || !apps.iter().all(|s| valid(s)) {
            return Err("Проверьте список приложений TUN".into());
        }
        // Invert only the process match. The mixed inbound carries health
        // checks and must always follow the VPN's ordinary routing rules.
        Ok(Some(json!({"type":"logical","mode":"and","rules":[
            {"inbound":["tun-in"]},{"process_name":apps,"invert":invert}
        ],"action":"route","outbound":"direct"})))
    }
}

#[tauri::command]
pub fn running_apps() -> Result<Vec<String>, String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::{
            Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
            System::Diagnostics::ToolHelp::*,
        };
        let mut names = Vec::new();
        // SAFETY: the snapshot is owned here, and the process entry buffer
        // has the size required by Process32FirstW and Process32NextW.
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot == INVALID_HANDLE_VALUE {
                return Err(std::io::Error::last_os_error().to_string());
            }
            let mut item = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let mut ok = Process32FirstW(snapshot, &mut item);
            while ok != 0 {
                let len = item
                    .szExeFile
                    .iter()
                    .position(|&n| n == 0)
                    .unwrap_or(item.szExeFile.len());
                let name = String::from_utf16_lossy(&item.szExeFile[..len]);
                if valid(&name) {
                    names.push(name);
                }
                ok = Process32NextW(snapshot, &mut item);
            }
            CloseHandle(snapshot);
        }
        names.sort_by_cached_key(|n| n.to_lowercase());
        names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        Ok(names)
    }
    #[cfg(not(windows))]
    Ok(Vec::new())
}
