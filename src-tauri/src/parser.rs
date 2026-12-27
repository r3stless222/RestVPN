//! Standalone links, line-oriented subscriptions, JSON and their Base64 wrappers.
//! Never send `Server` directly to the webview: its outbound contains credentials.
use base64::{engine::general_purpose, Engine as _};
use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
#[cfg(not(target_os = "android"))]
use std::time::Duration;
use std::{collections::HashSet, net::IpAddr};
use url::Url;
use uuid::Uuid;
#[path = "parser/groups.rs"]
mod groups;
#[cfg(target_os = "android")]
pub fn expand(nodes: &mut [Server], extra: &str) -> bool {
    if !groups::has_placeholders(nodes) {
        return true;
    }
    // Drop unresolved panel markers even when the JSON request fails.
    let json = serde_json::from_str(extra).unwrap_or_else(|_| json!([]));
    groups::merge(nodes, &json).is_ok()
}

const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_SERVERS: usize = 1_000;
const INVALID: &str = "Некорректная ссылка или параметры сервера";
const TOO_LARGE: &str = "Подписка превышает лимит в 2 МиБ";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Server {
    pub id: String,
    pub name: String,
    pub protocol: String,
    pub host: String,
    pub port: u16,
    pub outbound: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub members: Option<Vec<Server>>,
}

impl Server {
    pub fn unsupported(&self) -> bool {
        self.members.as_ref().is_some_and(Vec::is_empty)
            || self
                .outbound
                .pointer("/transport/type")
                .and_then(Value::as_str)
                == Some("xhttp")
    }
}

/// Panels sometimes encode an error as a valid share link to localhost.
pub fn hwid_notice(server: &Server) -> bool {
    let name = server.name.to_ascii_lowercase().replace(['-', ' '], "");
    name.contains("hwid")
        && (matches!(server.host.as_str(), "localhost" | "0.0.0.0" | "::")
            || server
                .host
                .parse::<IpAddr>()
                .is_ok_and(|ip| ip.is_loopback()))
}

/// Fetch only the URL the user supplied. Never follow URLs embedded in a feed.
/// Don't include reqwest errors in messages: they may contain an access token.
#[cfg(not(target_os = "android"))]
pub async fn fetch_subscription(
    url: &str,
) -> Result<(Vec<Server>, crate::provider::Metadata), String> {
    // URL parsers can silently strip line breaks. Never append a second
    // clipboard line containing credentials to a provider's request.
    let url = url.trim();
    if url.chars().any(char::is_control) {
        return Err("Введите одну ссылку подписки".into());
    }
    let url = Url::parse(url).map_err(|_| "Некорректный адрес подписки")?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.host().is_none()
    {
        return Err("Нужна HTTP(S)-ссылка без логина и пароля".into());
    }
    let headers = crate::hwid::headers(&url)?;
    let client = reqwest::Client::builder()
        .user_agent(concat!("RestVPN/", env!("CARGO_PKG_VERSION"), " (Windows)"))
        .referer(false)
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            let next = attempt.url();
            let previous = attempt.previous();
            let downgrade =
                previous.last().is_some_and(|p| p.scheme() == "https") && next.scheme() != "https";
            if previous.len() > 3
                || downgrade
                || !matches!(next.scheme(), "http" | "https")
                || next.host() != previous.first().and_then(Url::host)
                || !next.username().is_empty()
                || next.password().is_some()
            {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .build()
        .map_err(|_| "Не удалось создать HTTP-клиент")?;
    let mut retries = 0;
    let mut response = loop {
        match client
            .get(url.clone())
            .headers(headers.clone())
            .send()
            .await
        {
            Ok(response) => break response,
            Err(error) if error.is_connect() && retries < 2 => {
                retries += 1;
                tokio::time::sleep(Duration::from_millis(300 * retries)).await;
            }
            Err(_) => return Err("Подписка недоступна".into()),
        }
    };
    crate::hwid::check_response(response.headers())?;
    if !response.status().is_success() {
        return Err(format!(
            "Ошибка подписки HTTP {}",
            response.status().as_u16()
        ));
    }
    if response
        .content_length()
        .is_some_and(|n| n > MAX_BYTES as u64)
    {
        return Err(TOO_LARGE.into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "Не удалось загрузить подписку")?
    {
        if bytes.len() + chunk.len() > MAX_BYTES {
            return Err(TOO_LARGE.into());
        }
        bytes.extend_from_slice(&chunk);
    }
    let mut servers =
        parse_payload(std::str::from_utf8(&bytes).map_err(|_| "Ожидается подписка в UTF-8")?)?;
    servers.retain(|s| !hwid_notice(s));
    if servers.is_empty() {
        return Err("Провайдер вернул сообщение о HWID вместо серверов. Проверьте HTTPS-ссылку и лимит устройств.".into());
    }
    if url.scheme() == "https" && groups::has_placeholders(&servers) {
        let json = groups::download(&client, &url).await?;
        groups::merge(&mut servers, &json)?;
    }
    let metadata = crate::provider::parse(
        response.headers(),
        std::str::from_utf8(&bytes).unwrap_or_default(),
        &url,
    );
    Ok((servers, metadata))
}

pub(crate) fn decode64(input: &str) -> Result<String, String> {
    let compact: String = input.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    let bytes = general_purpose::STANDARD_NO_PAD
        .decode(compact.trim_end_matches('='))
        .or_else(|_| general_purpose::URL_SAFE_NO_PAD.decode(compact.trim_end_matches('=')))
        .map_err(|_| "Некорректная кодировка Base64")?;
    String::from_utf8(bytes).map_err(|_| INVALID.into())
}

fn unescape(s: &str) -> Result<String, String> {
    percent_decode_str(s)
        .decode_utf8()
        .map(|s| s.into_owned())
        .map_err(|_| INVALID.into())
}

pub fn parse_payload(input: &str) -> Result<Vec<Server>, String> {
    if input.len() > MAX_BYTES {
        return Err(TOO_LARGE.into());
    }
    let trim = |c: char| c == '\u{feff}' || c.is_whitespace();
    let mut input = input.trim_matches(trim);
    if input.is_empty() {
        return Err("Нет данных для импорта".into());
    }
    let decoded;
    if !input.starts_with(['[', '{', '"']) && !input.contains("://") {
        decoded = decode64(input)?;
        input = decoded.trim_matches(trim);
    }

    // Providers often mix unsupported protocols, selectors and comment lines
    // with usable servers. Preserve named aliases in the provider's order.
    let mut servers = Vec::new();
    let mut seen = HashSet::new();
    let mut endpoints = HashSet::new();
    let mut last_error = "Не найдено поддерживаемых серверов".to_owned();
    let mut add = |item: Result<Server, String>| -> Result<(), String> {
        match item {
            Ok(mut s) => {
                if seen.insert((s.id.clone(), s.name.clone())) {
                    if !endpoints.insert(s.id.clone()) {
                        s.id = Uuid::new_v5(
                            &Uuid::NAMESPACE_URL,
                            format!("{}:{}", s.id, s.name).as_bytes(),
                        )
                        .to_string();
                    }
                    if servers.len() >= MAX_SERVERS {
                        return Err("В подписке более 1000 серверов".into());
                    }
                    servers.push(s);
                }
            }
            Err(err) => last_error = err,
        }
        Ok(())
    };
    if input.starts_with(['[', '{', '"']) {
        let json: Value = serde_json::from_str(input).map_err(|_| "Некорректный JSON подписки")?;
        collect_json(&json, &mut add)?;
    } else {
        for line in input
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.starts_with('#'))
        {
            add(parse_link(line))?;
        }
    }
    if servers.is_empty() {
        return Err(last_error);
    }
    Ok(servers)
}

fn collect_json(
    item: &Value,
    add: &mut impl FnMut(Result<Server, String>) -> Result<(), String>,
) -> Result<(), String> {
    if let Some(items) = item.as_array() {
        for child in items {
            collect_json(child, add)?;
        }
    } else if let Some(s) = item.as_str() {
        add(parse_link(s.trim()))?;
    } else if let Some(items) = ["outbounds", "servers", "links", "urls", "proxies", "data"]
        .iter()
        .find_map(|&key| item.get(key))
    {
        collect_json(items, add)?;
    } else if let Some(uri) = text(item, &["uri", "url", "link"]) {
        add(parse_link(uri))?;
    } else if item.get("add").is_some() && item.get("id").is_some() {
        add(vmess_json(item))?;
    } else if item.is_object() {
        add(server(item))?;
    }
    Ok(())
}

fn text<'a>(item: &'a Value, names: &[&str]) -> Option<&'a str> {
    names
        .iter()
        .find_map(|&key| item[key].as_str().filter(|s| !s.is_empty()))
}

fn number(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| value.as_str()?.parse().ok())
}

fn enabled(value: &Value) -> bool {
    value.as_bool() == Some(true)
        || value == 1
        || matches!(value.as_str(), Some("true" | "1" | "tls"))
}

fn canonical(protocol: &str) -> Result<&'static str, String> {
    match protocol.to_ascii_lowercase().as_str() {
        "vless" => Ok("vless"),
        "vmess" => Ok("vmess"),
        "trojan" => Ok("trojan"),
        "hysteria2" | "hy2" => Ok("hysteria2"),
        "ss" | "shadowsocks" => Ok("shadowsocks"),
        "tuic" => Ok("tuic"),
        _ => Err("Неподдерживаемый протокол".into()),
    }
}

fn parse_link(raw: &str) -> Result<Server, String> {
    let (scheme, rest) = raw.split_once("://").ok_or(INVALID)?;
    let protocol = canonical(scheme)?;
    let (rest, fragment) = rest.split_once('#').unwrap_or((rest, ""));
    let (authority, query) = rest.split_once('?').unwrap_or((rest, ""));
    if protocol == "vmess" && !authority.contains('@') {
        let value: Value = serde_json::from_str(&decode64(&unescape(authority)?)?)
            .map_err(|_| "Некорректная ссылка VMess")?;
        return vmess_json(&value);
    }
    // Parse userinfo separately because older ss:// links encode the entire
    // authority with standard Base64, where '/' is a valid character.
    let legacy;
    let authority = if protocol == "shadowsocks" && !authority.contains('@') {
        legacy = decode64(&unescape(authority)?)?;
        legacy.as_str()
    } else {
        authority
    };
    let (credentials, address) = authority.rsplit_once('@').ok_or(INVALID)?;
    let endpoint = Url::parse(&format!("vpn://{address}")).map_err(|_| INVALID)?;
    let host = endpoint.host_str().ok_or(INVALID)?;
    let port = endpoint
        .port()
        .or_else(|| (protocol == "hysteria2").then_some(443))
        .ok_or(INVALID)?;
    let mut params = json!({});
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        params[key.as_ref()] = json!(value);
    }
    let mut obj = json!({
        "type": protocol, "tag": unescape(fragment)?,
        "server": unescape(host)?, "server_port": port,
    });
    match protocol {
        "vless" | "vmess" => {
            obj["uuid"] = json!(unescape(credentials)?);
            if protocol == "vless" {
                if !matches!(text(&params, &["encryption"]), None | Some("none")) {
                    return Err("Неподдерживаемый тип шифрования VLESS".into());
                }
                obj["flow"] = params["flow"].clone();
            } else {
                obj["security"] = params["encryption"].clone();
                obj["alter_id"] = params["aid"].clone();
            }
        }
        "trojan" => obj["password"] = json!(unescape(credentials)?),
        "tuic" => {
            let (uuid, password) = credentials.split_once(':').ok_or(INVALID)?;
            obj["uuid"] = json!(unescape(uuid)?);
            obj["password"] = json!(unescape(password)?);
            obj["congestion_control"] = params["congestion_control"].clone();
            obj["udp_relay_mode"] = params["udp_relay_mode"].clone();
        }
        "hysteria2" => {
            obj["password"] = json!(unescape(credentials)?);
            if let Some(kind) = text(&params, &["obfs"]) {
                obj["obfs"] = json!({"type":kind, "password":params["obfs-password"]});
            }
            if text(&params, &["pinSHA256", "pinsha256"]).is_some() {
                return Err("Hysteria 2 с pinSHA256 не поддерживается".into());
            }
        }
        "shadowsocks" => {
            let mut auth = unescape(credentials)?;
            if !auth.contains(':') {
                auth = decode64(&auth)?;
            }
            let (method, password) = auth.split_once(':').ok_or(INVALID)?;
            obj["method"] = json!(method);
            obj["password"] = json!(password);
            if let Some(plugin) = text(&params, &["plugin"]) {
                let (name, opts) = plugin.split_once(';').unwrap_or((plugin, ""));
                obj["plugin"] = json!(name);
                obj["plugin_opts"] = json!(opts);
            }
            return server(&obj);
        }
        _ => return Err(INVALID.into()),
    }
    let security = text(&params, &["security"]).unwrap_or(match protocol {
        "trojan" | "tuic" | "hysteria2" => "tls",
        _ => "none",
    });
    apply_options(&mut obj, &params, security, text(&params, &["type"]))?;
    server(&obj)
}

fn vmess_json(value: &Value) -> Result<Server, String> {
    let mut obj = json!({
        "type":"vmess", "server":value["add"], "server_port":value["port"],
        "tag":value["ps"], "uuid":value["id"], "security":value["scy"],
        "alter_id":value["aid"]
    });
    let security = if enabled(&value["tls"]) {
        "tls"
    } else {
        "none"
    };
    apply_options(&mut obj, value, security, text(value, &["net"]))?;
    server(&obj)
}

fn apply_options(
    obj: &mut Value,
    params: &Value,
    security: &str,
    network: Option<&str>,
) -> Result<(), String> {
    if !matches!(security, "tls" | "reality" | "none") {
        return Err("Неподдерживаемый режим TLS".into());
    }
    let host = text(params, &["host"]);
    if security != "none" {
        let mut tls = json!({"enabled":true});
        if let Some(sni) = text(params, &["sni", "serverName", "peer"]).or(host) {
            tls["server_name"] = json!(sni);
        }
        if let Some(alpn) = text(params, &["alpn"]) {
            tls["alpn"] = json!(alpn.split(',').map(str::trim).collect::<Vec<_>>());
        }
        if enabled(&params["insecure"]) || enabled(&params["allowInsecure"]) {
            tls["insecure"] = json!(true);
        }
        let fp = text(params, &["fp", "fingerprint"]);
        if security == "reality" {
            tls["reality"] = json!({
                "enabled":true,
                "public_key":text(params, &["pbk", "publicKey"]).ok_or("Не указан публичный ключ Reality")?,
                "short_id":text(params, &["sid", "shortId"]).unwrap_or("")
            });
        }
        if security == "reality" || fp.is_some() {
            tls["utls"] = json!({"enabled":true, "fingerprint":fp.unwrap_or("chrome")});
        }
        obj["tls"] = tls;
    }
    let path = text(params, &["path"]).unwrap_or("/");
    let mut transport = match network.unwrap_or("tcp") {
        "tcp" | "raw" | "none" => return Ok(()),
        "xhttp" => json!({"type":"xhttp","path":path}),
        "ws" => json!({"type":"ws", "path":path}),
        "httpupgrade" => json!({"type":"httpupgrade", "path":path}),
        "h2" | "http" => json!({"type":"http", "path":path}),
        "grpc" => {
            json!({"type":"grpc", "service_name":text(params, &["serviceName","service_name","path"]).unwrap_or("")})
        }
        "quic" => json!({"type":"quic"}),
        _ => return Err("Неподдерживаемый транспорт".into()),
    };
    if let Some(host) = host {
        match transport["type"].as_str() {
            Some("ws") => transport["headers"] = json!({"Host":host}),
            Some("http") => transport["host"] = json!([host]),
            Some("httpupgrade") => transport["host"] = json!(host),
            _ => {}
        }
    }
    obj["transport"] = transport;
    Ok(())
}

/// Rebuild even native sing-box outbounds from an allowlist. In particular a
/// subscription must never supply file paths, interface bindings or detours.
fn pick(source: &Value, fields: &[&str]) -> Value {
    let mut result = json!({});
    for &field in fields {
        if !source[field].is_null() {
            result[field] = source[field].clone();
        }
    }
    result
}

fn server(input: &Value) -> Result<Server, String> {
    let protocol = canonical(text(input, &["type", "protocol"]).ok_or(INVALID)?)?;
    let raw_host = text(input, &["server", "address", "host"]).ok_or(INVALID)?;
    let host = match raw_host.parse::<IpAddr>() {
        Ok(ip) => ip.to_string(),
        Err(_) => match url::Host::parse(raw_host).map_err(|_| INVALID)? {
            url::Host::Domain(domain) if !domain.is_empty() && domain.len() <= 253 => domain,
            url::Host::Ipv4(ip) => ip.to_string(),
            url::Host::Ipv6(ip) => ip.to_string(),
            _ => return Err(INVALID.into()),
        },
    };
    let port = number(&input["server_port"])
        .or_else(|| number(&input["port"]))
        .and_then(|n| u16::try_from(n).ok())
        .filter(|&n| n != 0)
        .ok_or("Некорректный порт сервера")?;
    let mut out = json!({"type":protocol, "tag":"proxy", "server":host, "server_port":port});
    if matches!(protocol, "vless" | "vmess" | "tuic") {
        let uuid = Uuid::parse_str(text(input, &["uuid", "id"]).ok_or("Не указан UUID")?)
            .map_err(|_| "Некорректный UUID сервера")?;
        out["uuid"] = json!(uuid.to_string());
    }
    if !matches!(protocol, "vless" | "vmess") {
        out["password"] = json!(text(input, &["password"]).ok_or("Не указан пароль сервера")?);
    }
    match protocol {
        "vless" => {
            if let Some(flow) = text(input, &["flow"]) {
                if flow != "xtls-rprx-vision" {
                    return Err("Неподдерживаемый режим VLESS flow".into());
                }
                out["flow"] = json!(flow);
            }
        }
        "vmess" => {
            out["security"] = json!(text(input, &["security"]).unwrap_or("auto"));
            out["alter_id"] = json!(number(&input["alter_id"]).unwrap_or(0));
        }
        "shadowsocks" => {
            out["method"] =
                json!(text(input, &["method", "cipher"]).ok_or("Не указан метод Shadowsocks")?);
            if let Some(plugin) = text(input, &["plugin"]) {
                if !matches!(plugin, "obfs-local" | "v2ray-plugin") {
                    return Err("Неподдерживаемый плагин Shadowsocks".into());
                }
                out["plugin"] = json!(plugin);
                out["plugin_opts"] = json!(input["plugin_opts"].as_str().unwrap_or(""));
            }
        }
        "hysteria2" => {
            if !input["obfs"].is_null() {
                let obfs = &input["obfs"];
                if obfs["type"] != "salamander" || text(obfs, &["password"]).is_none() {
                    return Err("Некорректный параметр obfs для Hysteria 2".into());
                }
                out["obfs"] = pick(obfs, &["type", "password"]);
            }
            for key in ["up_mbps", "down_mbps"] {
                if let Some(mbps) = number(&input[key]) {
                    out[key] = json!(mbps);
                }
            }
        }
        "tuic" => {
            for key in ["congestion_control", "udp_relay_mode"] {
                if let Some(value) = text(input, &[key]) {
                    out[key] = json!(value);
                }
            }
        }
        _ => {}
    }
    let tls = &input["tls"];
    if protocol != "shadowsocks"
        && (enabled(tls) || enabled(&tls["enabled"]) || matches!(protocol, "hysteria2" | "tuic"))
    {
        let mut clean = pick(
            tls,
            &[
                "server_name",
                "disable_sni",
                "alpn",
                "insecure",
                "min_version",
                "max_version",
                "certificate_public_key_sha256",
            ],
        );
        clean["enabled"] = json!(true);
        if let Some(sni) = text(input, &["sni", "servername"]) {
            clean["server_name"] = json!(sni);
        }
        if enabled(&tls["reality"]["enabled"]) {
            let reality = &tls["reality"];
            let key = text(reality, &["public_key"]).ok_or("Нет публичного ключа Reality")?;
            let sid = reality["short_id"].as_str().unwrap_or("");
            if general_purpose::URL_SAFE_NO_PAD
                .decode(key)
                .map(|key| key.len())
                != Ok(32)
                || sid.len() > 16
                || sid.len() % 2 != 0
                || !sid.bytes().all(|c| c.is_ascii_hexdigit())
            {
                return Err("Неверный публичный ключ или short ID Reality".into());
            }
            clean["reality"] = pick(reality, &["enabled", "public_key", "short_id"]);
            clean["utls"] = json!({"enabled":true, "fingerprint":"chrome"});
        }
        if enabled(&tls["utls"]["enabled"]) {
            clean["utls"] = pick(&tls["utls"], &["enabled", "fingerprint"]);
        }
        out["tls"] = clean;
    }
    if matches!(protocol, "vless" | "vmess" | "trojan") && input["transport"].is_object() {
        let tr = &input["transport"];
        if !matches!(
            tr["type"].as_str(),
            Some("ws" | "http" | "grpc" | "httpupgrade" | "quic" | "xhttp")
        ) {
            return Err("Неподдерживаемый транспорт".into());
        }
        out["transport"] = pick(
            tr,
            &[
                "type",
                "path",
                "host",
                "headers",
                "method",
                "service_name",
                "max_early_data",
                "early_data_header_name",
            ],
        );
    }
    // Stable across renames and reordering, distinct for different credentials.
    let id = Uuid::new_v5(&Uuid::NAMESPACE_URL, out.to_string().as_bytes()).to_string();
    let name = text(input, &["tag", "name", "remarks"])
        .unwrap_or(&host)
        .chars()
        .filter(|c| !c.is_control())
        .take(128)
        .collect();
    Ok(Server {
        id,
        name,
        protocol: protocol.into(),
        host,
        port,
        outbound: out,
        members: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "d48bc0c6-8935-42ed-a7bc-bb1f3290e8a7";
    const TROJAN: &str = "trojan://pa%3Ass%40word@example.com:443?type=grpc&serviceName=test#Paris";

    fn examples() -> Vec<String> {
        let vmess = json!({
            "v":"2", "ps":"Berlin", "add":"example.com", "port":"8443",
            "id":ID, "aid":"0", "net":"ws", "host":"cdn.example.com",
            "path":"/stream", "tls":"tls", "sni":"example.com"
        });
        let v = general_purpose::STANDARD.encode(vmess.to_string());
        let ss = general_purpose::URL_SAFE_NO_PAD.encode("aes-256-gcm:a:b");
        let key = general_purpose::URL_SAFE_NO_PAD.encode([29; 32]);
        vec![
            format!("vless://{ID}@example.com:443?security=reality&flow=xtls-rprx-vision&pbk={key}&sid=01af&sni=example.org&fp=chrome#New%20York"),
            format!("vmess://{v}"),
            TROJAN.to_owned(),
            "hy2://user:pass@example.com?obfs=salamander&obfs-password=test&sni=example.org".into(),
            "hysteria2://secret@[2001:db8::1]:8443/?sni=example.org".into(),
            format!("ss://{ss}@example.com:8388#Tokyo"),
            format!("tuic://{ID}:pass@example.com:443?congestion_control=bbr&udp_relay_mode=native&alpn=h3"),
        ]
    }

    #[test]
    fn all_protocols_and_tls() {
        let result = parse_payload(&examples().join("\r\n")).unwrap();
        assert_eq!(result.len(), 7);
        assert_eq!(result[0].name, "New York");
        assert_eq!(result[0].outbound["flow"], "xtls-rprx-vision");
        assert_eq!(result[0].outbound["tls"]["reality"]["short_id"], "01af");
        assert_eq!(result[0].outbound["tls"]["utls"]["fingerprint"], "chrome");
        assert_eq!(
            result[1].outbound["transport"]["headers"]["Host"],
            "cdn.example.com"
        );
        assert_eq!(result[1].port, 8443);
        assert_eq!(result[2].outbound["password"], "pa:ss@word");
        assert_eq!(result[2].outbound["transport"]["service_name"], "test");
        assert_eq!(result[3].outbound["password"], "user:pass");
        assert_eq!(result[3].outbound["obfs"]["password"], "test");
        assert_eq!(result[3].port, 443);
        assert_eq!(result[4].host, "2001:db8::1");
        assert_eq!(result[5].outbound["password"], "a:b");
        assert_eq!(result[6].outbound["congestion_control"], "bbr");
        assert_eq!(result[6].outbound["tls"]["alpn"], json!(["h3"]));
        assert!(result[6].outbound["tls"].get("insecure").is_none());
    }

    #[test]
    fn aliases_and_unavailable_transports_are_listed() {
        let feed = format!(
            "{TROJAN}\n{TROJAN}\n{}\nvless://{ID}@example.org:443?type=xhttp#Third",
            TROJAN.replace("Paris", "London")
        );
        let nodes = parse_payload(&feed).unwrap();
        assert_eq!(nodes.len(), 3);
        assert_ne!(nodes[0].id, nodes[1].id);
        assert_eq!(nodes[0].outbound, nodes[1].outbound);
        assert!(nodes[2].unsupported());
        assert!(
            crate::core_manager::build_config(&nodes[2], "global", false, 9999, "test").is_err()
        );
    }

    #[test]
    fn legacy_ss_and_wrapped_feeds() {
        let legacy = general_purpose::STANDARD.encode("aes-128-gcm:secret@example.net:8388");
        let feed = format!("ss://{legacy}#test\n{TROJAN}\nnot-a-link\n{TROJAN}");
        let encoded = general_purpose::URL_SAFE_NO_PAD.encode(feed);
        let servers =
            parse_payload(&format!("\u{feff}{}\n{}", &encoded[..40], &encoded[40..])).unwrap();
        assert_eq!(servers.len(), 2);
        assert_eq!(servers[0].protocol, "shadowsocks");
        let renamed = parse_link(&TROJAN.replace("Paris", "London")).unwrap();
        assert_eq!(servers[1].id, renamed.id);
        let links = general_purpose::STANDARD.encode(json!({"servers":examples()}).to_string());
        assert_eq!(parse_payload(&links).unwrap().len(), 7);
    }

    #[test]
    fn native_json_only_keeps_connection_fields() {
        let feed = json!({"outbounds":[
            {"type":"direct", "tag":"ignore"},
            {"type":"trojan","tag":"A","server":"example.com","server_port":443,
             "password":"p","detour":"flow","tls":{"enabled":true,"server_name":"example.org",
             "client_key_path":"file","ech":{"config_path":"file"}}},
            {"url":TROJAN}
        ]});
        let result = parse_payload(&feed.to_string()).unwrap();
        assert_eq!(result.len(), 2);
        assert_eq!(
            result[0].outbound["tls"],
            json!({"enabled":true,"server_name":"example.org"})
        );
        assert!(result[0].outbound.get("detour").is_none());
        assert_eq!(result[0].name, "A");
    }

    #[test]
    fn invalid_feeds_fail_without_echoing_credentials() {
        for bad in [
            "",
            "ftp://example.com",
            "vmess://broken",
            "vless://secret@a:443",
            "hy2://secret@a:0",
            "tuic://secret@host:100000",
            "ss://secret",
            "[null]",
        ] {
            assert!(!parse_payload(bad).unwrap_err().contains("secret"));
        }
        assert!(parse_payload(&"A".repeat(MAX_BYTES + 1)).is_err());
    }

    #[tokio::test]
    async fn subscription_http_bounds_and_success() {
        use tokio::{
            io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
            net::TcpListener,
        };
        assert!(fetch_subscription("file:///example").await.is_err());
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/sub", listener.local_addr().unwrap());
        assert!(fetch_subscription(&format!("{url}\n{TROJAN}"))
            .await
            .is_err());
        let feed = general_purpose::STANDARD.encode(TROJAN);
        let responder = tokio::spawn(async move {
            let mut ids = Vec::new();
            for size in [feed.len(), MAX_BYTES + 1] {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut lines = BufReader::new(&mut socket).lines();
                let mut windows = false;
                while let Some(line) = lines.next_line().await.unwrap() {
                    if let Some((name, value)) = line.split_once(':') {
                        if name.eq_ignore_ascii_case("x-hwid") {
                            ids.push(value.trim().to_owned());
                        }
                        if name.eq_ignore_ascii_case("x-device-os") {
                            windows = value.trim() == "Windows";
                        }
                    }
                    if line.is_empty() {
                        break;
                    }
                }
                assert!(windows);
                let response = format!(
                    "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {size}\r\n\r\n{feed}"
                );
                socket.write_all(response.as_bytes()).await.unwrap();
            }
            assert_eq!(ids.len(), 2);
            assert!(ids[0].len() == 64 && ids[0] == ids[1]);
        });
        assert_eq!(fetch_subscription(&url).await.unwrap().0[0].name, "Paris");
        assert_eq!(fetch_subscription(&url).await.unwrap_err(), TOO_LARGE);
        responder.await.unwrap();
    }

    #[test]
    #[ignore = "Set SING_BOX_EXE to a local sing-box executable"]
    fn integration_sing_box() {
        use std::{
            io::Write,
            process::{Command, Stdio},
        };
        let exe = std::env::var_os("SING_BOX_EXE").expect("SING_BOX_EXE");
        for link in examples() {
            let server = parse_link(&link).unwrap();
            let config =
                crate::core_manager::build_config(&server, "global", false, 19090, "example")
                    .unwrap();
            let mut child = Command::new(&exe)
                .args(["check", "-c", "stdin"])
                .stdin(Stdio::piped())
                .stderr(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            child
                .stdin
                .take()
                .unwrap()
                .write_all(config.to_string().as_bytes())
                .unwrap();
            let result = child.wait_with_output().unwrap();
            assert!(
                result.status.success(),
                "{}: {}{}",
                server.protocol,
                String::from_utf8_lossy(&result.stdout),
                String::from_utf8_lossy(&result.stderr)
            );
        }
    }
}
