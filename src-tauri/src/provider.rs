#[cfg(target_os = "android")]
use http::HeaderMap;
#[cfg(not(target_os = "android"))]
use reqwest::header::HeaderMap;
use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Metadata {
    pub title: Option<String>,
    pub description: Option<String>,
    pub support: Option<String>,
    pub website: Option<String>,
    pub used: Option<u64>,
    pub total: Option<u64>,
    pub expire: Option<u64>,
}

fn decode(value: &str, limit: usize) -> Option<String> {
    let raw = value.trim();
    let text = if raw
        .get(..7)
        .is_some_and(|s| s.eq_ignore_ascii_case("base64:"))
    {
        crate::parser::decode64(&raw[7..]).ok()?
    } else {
        raw.to_owned()
    };
    let clean: String = text
        .trim()
        .chars()
        .filter(|c| !c.is_control() || (*c == '\n' && limit > 128))
        .take(limit)
        .collect();
    (!clean.is_empty()).then_some(clean)
}

fn web(value: &str) -> Option<Url> {
    let u = Url::parse(value).ok()?;
    (matches!(u.scheme(), "http" | "https")
        && u.host().is_some()
        && u.username().is_empty()
        && u.password().is_none())
    .then_some(u)
}

pub fn parse(headers: &HeaderMap, body: &str, source: &Url) -> Metadata {
    let wrapped = if !body.contains("://") && !body.trim_start().starts_with(['{', '[']) {
        crate::parser::decode64(body).ok()
    } else {
        None
    };
    let body = wrapped
        .as_deref()
        .unwrap_or(body)
        .trim_start_matches('\u{feff}')
        .trim();
    let json: serde_json::Value = if body.starts_with('{') {
        serde_json::from_str(body).unwrap_or_default()
    } else {
        serde_json::Value::Null
    };
    let field = |key: &str| {
        headers
            .get(key)
            .and_then(|v| std::str::from_utf8(v.as_bytes()).ok())
            .or_else(|| json.get(key)?.as_str())
            .or_else(|| {
                body.lines().take(40).find_map(|line| {
                    let (k, v) = line.trim().strip_prefix('#')?.trim().split_once(':')?;
                    k.trim().eq_ignore_ascii_case(key).then_some(v.trim())
                })
            })
    };
    let safe = |v: &str| {
        !v.contains(source.as_str())
            && !source
                .path_segments()
                .into_iter()
                .flatten()
                .any(|part| part.len() >= 16 && v.contains(part))
            && !source
                .query_pairs()
                .any(|(_, part)| part.len() >= 12 && v.contains(part.as_ref()))
    };
    let get = |key: &str, n| field(key).and_then(|v| decode(v, n)).filter(|v| safe(v));
    let link = |key: &str| get(key, 2048).and_then(|v| web(&v)).map(String::from);
    let filename = field("content-disposition").and_then(|s| {
        s.split(';').find_map(|part| {
            let (k, v) = part.trim().split_once('=')?;
            if !matches!(k.to_ascii_lowercase().as_str(), "filename" | "filename*") {
                return None;
            }
            let v = v.trim_matches('"').split("''").last()?;
            let name = percent_encoding::percent_decode_str(v).decode_utf8().ok()?;
            let name = name.strip_suffix(".txt").unwrap_or(&name);
            if matches!(
                name.to_lowercase().as_str(),
                "config" | "subscription" | "sub"
            ) {
                return None;
            }
            decode(name, 128).filter(|v| safe(v))
        })
    });
    let info = field("subscription-userinfo").unwrap_or_default();
    let number = |key: &str| {
        info.split(';').find_map(|part| {
            let (k, v) = part.split_once('=')?;
            if k.trim().eq_ignore_ascii_case(key) {
                v.trim().parse::<u64>().ok()
            } else {
                None
            }
        })
    };
    let used = match (number("upload"), number("download")) {
        (None, None) => None,
        (up, down) => Some(up.unwrap_or(0).saturating_add(down.unwrap_or(0))),
    };
    Metadata {
        title: get("profile-title", 128)
            .or_else(|| get("title", 128))
            .or(filename),
        description: get("announce", 4096)
            .or_else(|| get("profile-description", 4096))
            .or_else(|| get("description", 4096)),
        support: link("support-url"),
        website: link("profile-web-page-url"),
        used,
        total: number("total"),
        expire: number("expire").filter(|n| *n > 0 && *n < 253402300800),
    }
}

#[cfg(not(target_os = "android"))]
#[tauri::command]
pub fn open_provider_link(url: String) -> Result<(), String> {
    let address = web(&url).ok_or("Недопустимая ссылка")?;
    #[cfg(windows)]
    {
        use windows_sys::{
            w,
            Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
        };
        let wide: Vec<_> = address.as_str().encode_utf16().chain([0]).collect();
        // Only a parsed HTTP(S) URL can reach the default browser. No shell command.
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                w!("open"),
                wide.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if result as isize > 32 {
            return Ok(());
        }
    }
    Err("Не удалось открыть ссылку".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn headers_and_fallbacks() {
        let url = Url::parse("https://example.org/sub/0123456789abcdef").unwrap();
        let mut h = HeaderMap::new();
        h.insert("profile-title", "base64:VGVzdA==".parse().unwrap());
        h.insert("announce", "base64:SGkKQGhlbHA=".parse().unwrap());
        h.insert("profile-web-page-url", url.as_str().parse().unwrap());
        h.insert(
            "subscription-userinfo",
            "upload=3; download=4; total=0; expire=0".parse().unwrap(),
        );
        let m = parse(&h, "", &url);
        assert_eq!(m.title.as_deref(), Some("Test"));
        assert_eq!(m.description.as_deref(), Some("Hi\n@help"));
        assert_eq!(m.used, Some(7));
        assert_eq!(m.total, Some(0));
        assert!(m.expire.is_none() && m.website.is_none());
        assert!(web("javascript:alert(1)").is_none());
        assert!(web("file:///bad").is_none());
        let m = parse(
            &HeaderMap::new(),
            "#profile-title: Example\n#announce: Notes\n",
            &url,
        );
        assert_eq!(m.title.as_deref(), Some("Example"));
        assert_eq!(m.description.as_deref(), Some("Notes"));
    }
}
