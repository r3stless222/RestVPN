//! Public, binary SagerNet rule sets. A failed update must never replace a
//! working file or turn smart routing into a different mode.
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tauri::{AppHandle, Emitter};
use tokio::{
    fs,
    process::Command,
    sync::Mutex,
    time::{sleep, timeout},
};
use uuid::Uuid;

const TTL: Duration = Duration::from_secs(24 * 3600);
const MAX_BYTES: usize = 2 * 1024 * 1024;
static UPDATE: Mutex<()> = Mutex::const_new(());

#[derive(Clone, Copy)]
pub struct RuleSet {
    pub tag: &'static str,
    repo: &'static str,
}

pub const SETS: [RuleSet; 2] = [
    RuleSet {
        tag: "geoip-ru",
        repo: "sing-geoip",
    },
    RuleSet {
        tag: "geosite-category-ru",
        repo: "sing-geosite",
    },
];

impl RuleSet {
    pub fn filename(self) -> String {
        format!("{}.srs", self.tag)
    }

    fn url(self) -> String {
        format!(
            "https://raw.githubusercontent.com/SagerNet/{}/rule-set/{}",
            self.repo,
            self.filename()
        )
    }
}

async fn valid(exe: &Path, file: &Path) -> bool {
    let Ok(meta) = fs::metadata(file).await else {
        return false;
    };
    if !meta.is_file() || !(1024..=MAX_BYTES as u64).contains(&meta.len()) {
        return false;
    }
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    cmd.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    let status = cmd
        .args(["rule-set", "decompile"])
        .arg(file)
        .args(["-o", if cfg!(windows) { "NUL" } else { "/dev/null" }])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .status();
    matches!(timeout(Duration::from_secs(5), status).await, Ok(Ok(s)) if s.success())
}

async fn download(client: &reqwest::Client, set: RuleSet) -> Result<Vec<u8>, String> {
    let fail = || format!("Не удалось загрузить {}", set.filename());
    let mut response = client.get(set.url()).send().await.map_err(|_| fail())?;
    if !response.status().is_success() {
        return Err(fail());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| fail())? {
        if bytes.len() + chunk.len() > MAX_BYTES {
            return Err(fail());
        }
        bytes.extend_from_slice(&chunk);
    }
    if !bytes.starts_with(b"SRS") {
        return Err(fail());
    }
    Ok(bytes)
}

async fn install(exe: &Path, dest: &Path, bytes: &[u8]) -> Result<(), String> {
    let temp = dest.with_extension(format!("{}.srs", Uuid::new_v4()));
    let result = async {
        fs::write(&temp, bytes).await.map_err(|e| e.to_string())?;
        if !valid(exe, &temp).await {
            return Err("sing-box отклонил обновление правил".into());
        }
        fs::rename(&temp, dest).await.map_err(|e| e.to_string())
    }
    .await;
    if result.is_err() {
        let _ = fs::remove_file(temp).await;
    }
    result
}

async fn refresh(exe: &Path, folder: &Path) -> Result<(), String> {
    let _lock = UPDATE.lock().await;
    let cache = folder.join("rules");
    fs::create_dir_all(&cache)
        .await
        .map_err(|e| e.to_string())?;
    let client = reqwest::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;
    let update = |set: RuleSet| {
        let cache = &cache;
        let client = &client;
        async move {
            let path = cache.join(set.filename());
            let fresh = fs::metadata(&path)
                .await
                .and_then(|m| m.modified())
                .ok()
                .and_then(|mtime| mtime.elapsed().ok())
                .is_some_and(|age| age < TTL);
            if fresh && valid(exe, &path).await {
                return Ok(());
            }
            let bytes = download(client, set).await?;
            install(exe, &path, &bytes).await
        }
    };
    let (geoip, geosite) = tokio::join!(update(SETS[0]), update(SETS[1]));
    geoip.and(geosite)
}

pub async fn schedule(app: AppHandle, exe: PathBuf, folder: PathBuf) {
    loop {
        if let Err(e) = refresh(&exe, &folder).await {
            let _ = app.emit(
                "core-log",
                format!("Правила РФ: {e}. Проверим локальные копии при подключении."),
            );
        }
        sleep(Duration::from_secs(3600)).await;
    }
}

async fn available(exe: &Path, folder: &Path, set: RuleSet) -> Option<PathBuf> {
    for candidate in [
        folder.join("rules").join(set.filename()),
        exe.with_file_name(set.filename()),
    ] {
        if valid(exe, &candidate).await {
            return Some(candidate);
        }
    }
    None
}

// The portable package works offline, even on first launch. Only wait for
// the download if neither the cache nor the bundled rules can be read.
pub async fn paths(exe: &Path, folder: &Path) -> Result<Vec<PathBuf>, String> {
    for retry in [false, true] {
        let (ip, site) = tokio::join!(
            available(exe, folder, SETS[0]),
            available(exe, folder, SETS[1])
        );
        if let (Some(ip), Some(site)) = (ip, site) {
            return Ok(vec![ip, site]);
        }
        if !retry {
            refresh(exe, folder).await?;
        }
    }
    Err("Для умного обхода нужны geoip-ru.srs и geosite-category-ru.srs".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "Requires SING_BOX_EXE and both bundled SRS files"]
    async fn malformed_update_keeps_previous_rules_and_offline_fallback() {
        let exe = PathBuf::from(std::env::var_os("SING_BOX_EXE").unwrap());
        let dir = std::env::temp_dir().join(format!("restvpn-{}", Uuid::new_v4()));
        fs::create_dir_all(dir.join("rules")).await.unwrap();
        let fallback = paths(&exe, &dir).await.unwrap();
        assert_eq!(fallback[1], exe.with_file_name(SETS[1].filename()));
        let dest = dir.join("rules").join(SETS[1].filename());
        let bytes = fs::read(&fallback[1]).await.unwrap();
        install(&exe, &dest, &bytes).await.unwrap();
        let mut bad = vec![0; 4096];
        bad[..3].copy_from_slice(b"SRS");
        assert!(install(&exe, &dest, &bad).await.is_err());
        assert_eq!(fs::read(&dest).await.unwrap(), bytes);
        assert_eq!(paths(&exe, &dir).await.unwrap()[1], dest);
        fs::remove_dir_all(dir).await.unwrap();
    }
}
