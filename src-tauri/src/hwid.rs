//! Device metadata for subscription downloads only. Never expose the registry
//! identifier or its derived value through the IPC catalog or log messages.
use reqwest::header::{HeaderMap, HeaderValue};
use sha2::{Digest, Sha256};
use url::Url;

const DEVICE_ERROR: &str = "Не удалось получить идентификатор Windows для HWID";

fn device_id(machine: &str, host: &str) -> String {
    let mut hash = Sha256::new();
    hash.update(b"app.restvpn.desktop/hwid/v1\0");
    hash.update(host.trim_end_matches('.').to_ascii_lowercase());
    hash.update([0]);
    hash.update(machine.trim().to_ascii_lowercase());
    use std::fmt::Write;
    let mut id = String::with_capacity(64);
    for byte in hash.finalize() {
        write!(id, "{byte:02x}").expect("writing to a String cannot fail");
    }
    id
}

#[cfg(windows)]
fn windows_identity() -> Result<(String, Option<String>), String> {
    use winreg::{
        enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY},
        RegKey,
    };
    let open = |path: &str| {
        RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(path, KEY_READ | KEY_WOW64_64KEY)
    };
    let guid: String = open(r"SOFTWARE\Microsoft\Cryptography")
        .and_then(|key| key.get_value("MachineGuid"))
        .map_err(|_| DEVICE_ERROR)?;
    if guid.trim().is_empty() {
        return Err(DEVICE_ERROR.into());
    }
    let build = open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        .ok()
        .and_then(|key| key.get_value::<String, _>("CurrentBuildNumber").ok())
        .and_then(|s| s.parse::<u32>().ok())
        .map(|build| format!("10.0.{build}"));
    Ok((guid, build))
}

#[cfg(not(windows))]
fn windows_identity() -> Result<(String, Option<String>), String> {
    Err(DEVICE_ERROR.into())
}

pub fn headers(url: &Url) -> Result<HeaderMap, String> {
    let mut headers = HeaderMap::new();
    // Keep legacy HTTP subscriptions usable without exposing a persistent
    // device identifier on plaintext connections. Allow local test servers.
    let local = match url.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        _ => false,
    };
    if url.scheme() != "https" && !local {
        return Ok(headers);
    }
    let (machine, version) = windows_identity()?;
    let id = device_id(&machine, url.host_str().ok_or(DEVICE_ERROR)?);
    let mut hwid = HeaderValue::from_str(&id).map_err(|_| DEVICE_ERROR)?;
    hwid.set_sensitive(true);
    headers.insert("x-hwid", hwid);
    headers.insert("x-device-os", HeaderValue::from_static("Windows"));
    headers.insert("x-device-model", HeaderValue::from_static("PC"));
    if let Some(version) = version {
        headers.insert(
            "x-ver-os",
            HeaderValue::from_str(&version).map_err(|_| DEVICE_ERROR)?,
        );
    }
    Ok(headers)
}

pub fn check_response(headers: &HeaderMap) -> Result<(), String> {
    let flag = |name: &str| {
        headers
            .get(name)
            .is_some_and(|value| value.as_bytes().eq_ignore_ascii_case(b"true") || value == "1")
    };
    if flag("x-hwid-max-devices-reached") || flag("x-hwid-limit") {
        return Err(
            "Достигнут лимит устройств подписки. Освободите место в кабинете провайдера.".into(),
        );
    }
    if flag("x-hwid-not-supported") {
        return Err("Провайдер не принял HWID. Проверьте HTTPS-ссылку подписки.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_per_device_and_provider() {
        let id = device_id("Test-Machine", "example.org");
        assert_eq!(id.len(), 64);
        assert!(id.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(id, device_id("test-machine", "EXAMPLE.ORG."));
        assert_ne!(id, device_id("other", "example.org"));
        assert_ne!(id, device_id("Test-Machine", "example.net"));
        assert!(headers(&Url::parse("http://example.org/sub").unwrap())
            .unwrap()
            .is_empty());
    }

    #[test]
    fn distinguishes_limit_from_missing_hwid() {
        let mut headers = HeaderMap::new();
        headers.insert("x-hwid-active", HeaderValue::from_static("true"));
        check_response(&headers).unwrap();
        headers.insert("x-hwid-not-supported", HeaderValue::from_static("true"));
        assert!(check_response(&headers).unwrap_err().contains("HWID"));
        headers.insert(
            "x-hwid-max-devices-reached",
            HeaderValue::from_static("true"),
        );
        assert!(check_response(&headers).unwrap_err().contains("лимит"));
    }
}
