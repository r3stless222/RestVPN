//! Some panels publish named SS placeholders in the share-link response and
//! the actual node lists in a second, Xray-compatible representation.
use super::{server, text, Server, MAX_SERVERS};
use serde_json::{json, Value};
use std::collections::HashSet;
#[cfg(not(target_os = "android"))]
use url::Url;

#[cfg(not(target_os = "android"))]
const LIMIT: usize = 8 * 1024 * 1024;
const UNAVAILABLE: &str = "Не удалось получить группы серверов провайдера";

fn marker(s: &Server) -> bool {
    s.protocol == "shadowsocks"
        && s.port == 1234
        && s.outbound["method"] == "chacha20-ietf-poly1305"
        && s.name.to_lowercase().contains("автовыбор")
}

pub(super) fn has_placeholders(servers: &[Server]) -> bool {
    servers.iter().any(|s| {
        marker(s)
            && servers
                .iter()
                .any(|v| v.name != s.name && v.outbound == s.outbound)
    })
}

#[cfg(not(target_os = "android"))]
pub(super) async fn download(client: &reqwest::Client, url: &Url) -> Result<Value, String> {
    let mut response = client
        .get(url.clone())
        .headers(crate::hwid::headers(url)?)
        .header(
            reqwest::header::USER_AGENT,
            concat!(
                "Happ/2.18.3 (Windows; compatible; RestVPN/",
                env!("CARGO_PKG_VERSION"),
                ")"
            ),
        )
        .header(reqwest::header::ACCEPT, "application/json, */*")
        .send()
        .await
        .map_err(|_| UNAVAILABLE)?;
    crate::hwid::check_response(response.headers())?;
    if !response.status().is_success()
        || response.content_length().is_some_and(|n| n > LIMIT as u64)
    {
        return Err(UNAVAILABLE.into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| UNAVAILABLE)? {
        if bytes.len() + chunk.len() > LIMIT {
            return Err(UNAVAILABLE.into());
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| UNAVAILABLE.into())
}

// Interpret only the connection fields supported by this client. Never run
// provider inbounds, DNS, scripts, proxy chains or arbitrary routing rules.
fn member(o: &Value, name: &str) -> Option<Server> {
    let stream = &o["streamSettings"];
    let reality = &stream["realitySettings"];
    let endpoint = &o["settings"]["vnext"][0];
    let user = &endpoint["users"][0];
    if o["protocol"] != "vless"
        || stream["security"] != "reality"
        || !o["proxySettings"].is_null()
        || !stream["sockopt"]["dialerProxy"].is_null()
        || !matches!(user["encryption"].as_str(), None | Some("none"))
    {
        return None;
    }
    let transport = match stream["network"].as_str()? {
        "tcp" | "raw" => Value::Null,
        "grpc" => json!({"type":"grpc","service_name":stream["grpcSettings"]["serviceName"]}),
        _ => return None,
    };
    server(&json!({
        "tag":name,"type":"vless","server":endpoint["address"],"server_port":endpoint["port"],
        "uuid":user["id"],"flow":user["flow"],"transport":transport,
        "tls":{"enabled":true,"server_name":text(reality,&["serverName"])?,
            "utls":{"enabled":true,"fingerprint":text(reality,&["fingerprint"]).unwrap_or("chrome")},
            "reality":{"enabled":true,"public_key":text(reality,&["publicKey","password"])?,
                "short_id":reality["shortId"].as_str().unwrap_or("")}}
    })).ok()
}

fn candidates(profile: &Value, name: &str) -> Vec<Server> {
    let Some(outbounds) = profile["outbounds"].as_array() else {
        return vec![];
    };
    let selectors = profile["routing"]["balancers"][0]["selector"].as_array();
    let mut seen = HashSet::new();
    outbounds
        .iter()
        .filter(|o| {
            let tag = o["tag"].as_str().unwrap_or("");
            selectors.is_some_and(|list| {
                list.iter()
                    .filter_map(Value::as_str)
                    .any(|prefix| !prefix.is_empty() && tag.starts_with(prefix))
            })
        })
        .filter_map(|o| member(o, name))
        .filter(|s| seen.insert(s.id.clone()))
        .take(64)
        .collect()
}

pub(super) fn merge(servers: &mut [Server], json: &Value) -> Result<(), String> {
    let profiles = json.as_array().ok_or(UNAVAILABLE)?;
    let markers: Vec<_> = servers
        .iter()
        .filter(|s| {
            marker(s)
                && servers
                    .iter()
                    .any(|v| v.name != s.name && v.outbound == s.outbound)
        })
        .map(|s| s.outbound.clone())
        .collect();
    let mut total = 0;
    for s in servers {
        if !markers.contains(&s.outbound) {
            continue;
        }
        let mut matches = profiles.iter().filter(|p| p["remarks"] == s.name);
        s.members = Some(Vec::new());
        let Some(profile) = matches.next() else {
            continue;
        };
        if matches.next().is_some() {
            continue;
        }
        let nodes = candidates(profile, &s.name);
        total += nodes.len();
        if total > MAX_SERVERS {
            return Err("Слишком много узлов в группах подписки".into());
        }
        if let Some(first) = nodes.first() {
            let id = s.id.clone();
            *s = first.clone();
            s.id = id;
        }
        s.members = Some(nodes);
    }
    if total == 0 {
        return Err(UNAVAILABLE.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_only_the_matching_group_and_keeps_the_selection() {
        let mut feed=super::super::parse_payload(
            "ss://chacha20-ietf-poly1305:test@example.org:1234#Germany%20АВТОВЫБОР\nss://chacha20-ietf-poly1305:test@example.org:1234#Other\ntrojan://test@example.org:443#Manual"
        ).unwrap();
        assert!(has_placeholders(&feed));
        let id = feed[0].id.clone();
        let mut node = json!({
            "tag":"de-1","protocol":"vless",
            "settings":{"vnext":[{"address":"demo.example.org","port":443,
                "users":[{"id":"01234567-89ab-cdef-0123-456789abcdef","encryption":"none","flow":"xtls-rprx-vision"}]}]},
            "streamSettings":{"network":"tcp","security":"reality","realitySettings":{
                "serverName":"example.org","publicKey":"A".repeat(43),"shortId":"01","fingerprint":"firefox"
            }}
        });
        let first = node.clone();
        node["tag"] = json!("other");
        node["settings"]["vnext"][0]["port"] = json!(123);
        let json = json!([{"remarks":feed[0].name,"outbounds":[node,first,first],
            "routing":{"balancers":[{"selector":["de-"]}]}}]);
        merge(&mut feed, &json).unwrap();
        assert_eq!(feed[0].id, id);
        assert_eq!(feed[0].protocol, "vless");
        assert_eq!(feed[0].members.as_ref().unwrap().len(), 1);
        assert_eq!(feed[0].port, 443);
        assert_eq!(feed[0].outbound["tls"]["utls"]["fingerprint"], "firefox");
        assert!(feed[1].unsupported());
        assert!(feed[2].members.is_none());
    }
}
