//! One sing-box process per active session. Configuration, including all
//! credentials, goes to `-c stdin` instead of a persistent plaintext file.
use crate::{parser::Server, rules};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    net::{IpAddr, TcpListener},
    path::Path,
    process::Stdio,
    time::Duration,
};
use tauri::{AppHandle, Emitter};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader},
    process::{Child, Command},
    task::JoinSet,
    time::{sleep, timeout},
};
use uuid::Uuid;

pub const PROXY_PORT: u16 = 2080;
const LOOPBACK: &str = "127.0.0.1";

pub(crate) fn build_config(
    server: &Server,
    routing: &str,
    tun: bool,
    api_port: u16,
    secret: &str,
) -> Result<Value, String> {
    if server.unsupported() {
        return Err("Профиль не поддерживается ядром".into());
    }
    if !matches!(routing, "global" | "smart" | "proxy") || (tun && routing == "proxy") {
        return Err("Несовместимые режимы маршрутизации и подключения".into());
    }
    if !server.outbound.is_object() || secret.is_empty() {
        return Err("Отсутствуют параметры подключения".into());
    }
    let mut outbound = server.outbound.clone();
    outbound["tag"] = json!("vpn");
    let mut inbounds = vec![json!({
        "type":"mixed", "tag":"proxy-in", "listen":LOOPBACK, "listen_port":PROXY_PORT
    })];
    let mut rules = Vec::new();
    let mut dns_rules = Vec::new();
    let endpoint = server
        .host
        .parse::<IpAddr>()
        .ok()
        .map(|ip| format!("{ip}/{}", if ip.is_ipv4() { 32 } else { 128 }));
    if tun {
        inbounds.push(json!({
            "type":"tun", "tag":"tun-in", "stack":"mixed", "mtu":1400,
            "address":["172.19.0.1/30","fdfe:dcba:9876::1/126"],
            "auto_route":true, "strict_route":true, "dns_mode":"hijack"
        }));
        if let Some(cidr) = &endpoint {
            inbounds[1]["route_exclude_address"] = json!([cidr]);
        }
    }

    // Never use the tunnel to reach its own endpoint. Interface detection
    // also covers changing A/AAAA answers for a hostname in TUN mode.
    if let Some(cidr) = endpoint {
        rules.push(json!({"ip_cidr":[cidr], "action":"route", "outbound":"direct"}));
    } else {
        outbound["domain_resolver"] = json!("bootstrap");
        dns_rules.push(json!({"domain":[server.host], "action":"route", "server":"bootstrap"}));
        rules.push(json!({"domain":[server.host], "action":"route", "outbound":"direct"}));
    }
    rules.push(json!({"port":53, "action":"hijack-dns"}));
    if tun {
        rules.push(json!({"action":"sniff"}));
        rules.push(json!({"protocol":"dns", "action":"hijack-dns"}));
    }

    // Windows strict_route blocks port 53 outside TUN. Bootstrap with
    // direct DoH in that case, avoiding a loop when the VPN host is a name.
    let bootstrap = if tun {
        json!({"type":"https", "tag":"bootstrap", "server":"77.88.8.8",
               "tls":{"enabled":true, "server_name":"common.dot.dns.yandex.net"}})
    } else {
        json!({"type":"local", "tag":"bootstrap", "prefer_go":true})
    };
    let local = ["localhost", "local", "lan", "home.arpa"];
    dns_rules.push(json!({"domain_suffix":local, "action":"route", "server":"lan-dns"}));
    rules.push(json!({"domain_suffix":local, "action":"route", "outbound":"lan"}));
    let private = json!({"ip_is_private":true, "action":"route", "outbound":"direct"});
    rules.push(private.clone());
    let mut sets = Vec::new();
    if routing == "smart" {
        // .ru, .su, .рф, .рус, .москва and .moscow (ASCII IDNA spelling).
        let suffixes = [
            "ru",
            "su",
            "xn--p1ai",
            "xn--p1acf",
            "xn--80adxhks",
            "moscow",
        ];
        for set in rules::SETS {
            sets.push(json!({
                "type":"local", "tag":set.tag, "format":"binary", "path":set.filename()
            }));
        }
        dns_rules.push(json!({"domain_suffix":suffixes, "action":"route", "server":"bootstrap"}));
        dns_rules.push(
            json!({"rule_set":"geosite-category-ru", "action":"route", "server":"bootstrap"}),
        );
        rules.push(json!({"domain_suffix":suffixes, "action":"route", "outbound":"direct"}));
        rules
            .push(json!({"rule_set":"geosite-category-ru", "action":"route", "outbound":"direct"}));
    }
    // Unknown names, including HTTP CONNECT requests, are resolved only
    // through the VPN before matching IP ranges. Never fall back to local DNS.
    rules.push(json!({"action":"resolve", "server":"remote"}));
    rules.push(private);
    if routing == "smart" {
        rules.push(json!({"rule_set":"geoip-ru", "action":"route", "outbound":"direct"}));
    }
    Ok(json!({
        "log":{"level":"info", "timestamp":false},
        "inbounds":inbounds,
        "outbounds":[outbound, {"type":"direct", "tag":"direct", "domain_resolver":"bootstrap"},
                     {"type":"direct", "tag":"lan", "domain_resolver":"lan-dns"}],
        "dns":{
            "servers":[
                bootstrap,
                {"type":"local", "tag":"lan-dns"},
                {"type":"https", "tag":"remote", "server":"1.1.1.1", "detour":"vpn"}
            ],
            "rules":dns_rules, "final":"remote"
        },
        "route":{
            "default_domain_resolver":"remote", "auto_detect_interface":tun,
            "rules":rules, "rule_set":sets, "final":"vpn"
        },
        "experimental":{"clash_api":{
            "external_controller":format!("{LOOPBACK}:{api_port}"), "secret":secret
        }}
    }))
}

// Use a fresh loopback port and credential for every session. Never send
// controller traffic through a Windows system proxy or follow redirects.
struct Controller {
    client: reqwest::Client,
    port: u16,
    secret: String,
}

impl Controller {
    fn new() -> Result<Self, String> {
        let port = TcpListener::bind((LOOPBACK, 0))
            .and_then(|socket| socket.local_addr())
            .map_err(|_| "Не удалось выделить порт управления sing-box")?
            .port();
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_millis(500))
            .read_timeout(Duration::from_secs(5))
            .build()
            .map_err(|_| "Не удалось создать клиент управления sing-box")?;
        Ok(Self {
            client,
            port,
            secret: Uuid::new_v4().to_string(),
        })
    }

    async fn get(&self, path: &str) -> Result<reqwest::Response, reqwest::Error> {
        self.client
            .get(format!("http://{LOOPBACK}:{}/{path}", self.port))
            .bearer_auth(&self.secret)
            .send()
            .await?
            .error_for_status()
    }

    async fn wait_ready(&self, child: &mut Child) -> Result<(), String> {
        timeout(Duration::from_secs(10), async {
            loop {
                if child
                    .try_wait()
                    .map_err(|_| "Ошибка проверки sing-box")?
                    .is_some()
                {
                    return Err("Ядро не запустилось. Проверьте параметры сервера и журнал".into());
                }
                if self.get("version").await.is_ok() {
                    return Ok(());
                }
                sleep(Duration::from_millis(100)).await;
            }
        })
        .await
        .map_err(|_| "Ядро не ответило за 10 секунд. Проверьте поддержку Clash API")?
    }

    async fn monitor(self, app: AppHandle) {
        loop {
            if let Ok(mut response) = self.get("traffic").await {
                // /traffic is newline-delimited JSON, with byte counts for
                // each second. HTTP chunk boundaries may split a record.
                let mut pending = Vec::new();
                while let Ok(Some(chunk)) = response.chunk().await {
                    for byte in chunk {
                        if byte == b'\n' {
                            if let Ok(rate) = serde_json::from_slice::<Traffic>(&pending) {
                                let _ = app.emit(
                                    "core-speed",
                                    json!({
                                        "upload":rate.up, "download":rate.down
                                    }),
                                );
                            }
                            pending.clear();
                        } else if pending.len() < 1024 {
                            pending.push(byte);
                        }
                    }
                }
            }
            let _ = app.emit("core-speed", json!({"upload":0,"download":0}));
            sleep(Duration::from_secs(1)).await;
        }
    }
}

#[derive(Deserialize)]
struct Traffic {
    up: u64,
    down: u64,
}

// Test a provider group without changing Windows proxy settings or opening
// multiple TUN interfaces. Only the winning node is used for the real session.
async fn probe_member(exe: &Path, folder: &Path, node: &Server) -> Result<(), String> {
    let listener = TcpListener::bind((LOOPBACK, 0)).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let api = Controller::new()?;
    let mut config = build_config(node, "proxy", false, api.port, &api.secret)?;
    config["inbounds"][0]["listen_port"] = json!(port);
    config["log"]["disabled"] = json!(true);
    drop(listener);
    let mut probe = launch(exe, folder, &config).await?;
    api.wait_ready(&mut probe.child).await?;
    let result = crate::check_tunnel(port).await;
    let _ = probe.child.kill().await;
    result
}

pub async fn select_member<'a>(
    exe: &Path,
    folder: &Path,
    group: &'a Server,
) -> Result<&'a Server, String> {
    use futures_util::{stream, StreamExt};
    let Some(nodes) = &group.members else {
        return Ok(group);
    };
    tokio::fs::create_dir_all(folder)
        .await
        .map_err(|e| e.to_string())?;
    let mut probes = stream::iter(0..nodes.len())
        .map(|index| async move {
            probe_member(exe, folder, &nodes[index])
                .await
                .map(|_| index)
        })
        .buffer_unordered(3);
    while let Some(result) = probes.next().await {
        if let Ok(index) = result {
            return Ok(&nodes[index]);
        }
    }
    Err(crate::TUNNEL_ERROR.into())
}

async fn launch(exe: &Path, folder: &Path, config: &Value) -> Result<Session, String> {
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    cmd.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    let mut child = cmd
        .args(["run", "--disable-color", "-c", "stdin"])
        .current_dir(folder)
        .kill_on_drop(true)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Не удалось запустить sing-box.exe ({e})"))?;
    #[cfg(windows)]
    let job = crate::lifecycle::supervise(&child)
        .map_err(|e| format!("Не удалось включить защиту процесса sing-box: {e}"))?;
    let mut input = child.stdin.take().ok_or("Недоступен ввод sing-box")?;
    let payload = config.to_string();
    timeout(Duration::from_secs(5), input.write_all(payload.as_bytes()))
        .await
        .map_err(|_| "Ядро не прочитало конфигурацию за 5 секунд")?
        .map_err(|_| "Не удалось передать config.json в sing-box")?;
    drop(input); // EOF tells sing-box that the entire configuration arrived.
    Ok(Session {
        child,
        jobs: JoinSet::new(),
        #[cfg(windows)]
        _job: job,
    })
}

fn log_secrets(outbound: &Value, secret: &str) -> Vec<String> {
    let mut secrets = vec![secret.to_owned()];
    for path in [
        "/password",
        "/uuid",
        "/obfs/password",
        "/tls/reality/public_key",
        "/tls/reality/short_id",
        "/transport/service_name",
    ] {
        if let Some(s) = outbound
            .pointer(path)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            secrets.push(s.to_owned());
        }
    }
    if let Some(path) = outbound.pointer("/transport/path").and_then(Value::as_str) {
        if path.len() > 1 {
            secrets.push(path.to_owned());
        }
    }
    if let Some(headers) = outbound
        .pointer("/transport/headers")
        .and_then(Value::as_object)
    {
        for (key, value) in headers {
            if matches!(
                key.to_ascii_lowercase().as_str(),
                "authorization" | "proxy-authorization" | "cookie" | "x-api-key"
            ) {
                let values = value
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or(std::slice::from_ref(value));
                for value in values
                    .iter()
                    .filter_map(Value::as_str)
                    .filter(|s| !s.is_empty())
                {
                    secrets.push(value.to_owned());
                }
            }
        }
    }
    secrets.sort_unstable_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    secrets.dedup();
    secrets
}

fn redact(mut line: String, secrets: &[String]) -> String {
    for secret in secrets {
        if line.contains(secret) {
            line = line.replace(secret, "█");
        }
    }
    line.chars().take(1024).collect()
}

async fn forward_log(reader: impl AsyncRead + Unpin, app: AppHandle, secrets: Vec<String>) {
    let mut lines = BufReader::new(reader).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let _ = app.emit("core-log", redact(line, &secrets));
    }
}

// Dropping the session aborts log/stat readers and kills the owned child,
// including on cancellation or a failed startup.
struct Session {
    child: Child,
    jobs: JoinSet<()>,
    #[cfg(windows)]
    _job: std::os::windows::io::OwnedHandle,
}

#[derive(Default)]
pub struct CoreManager {
    session: Option<Session>,
}

impl CoreManager {
    pub fn is_running(&mut self) -> bool {
        let Some(session) = self.session.as_mut() else {
            return false;
        };
        if matches!(session.child.try_wait(), Ok(None)) {
            return true;
        }
        self.session = None;
        false
    }

    pub async fn start(
        &mut self,
        app: &AppHandle,
        exe: &Path,
        folder: &Path,
        server: &Server,
        mode: &crate::apps::Mode,
    ) -> Result<(), String> {
        if self.is_running() {
            return Err("Сначала отключите текущее соединение".into());
        }
        let probe = TcpListener::bind((LOOPBACK, PROXY_PORT))
            .map_err(|_| format!("Локальный порт {PROXY_PORT} уже занят"))?;
        let api = Controller::new()?;
        let mut config = session_config(server, mode, api.port, &api.secret)?;
        if mode.routing == "smart" {
            let paths = rules::paths(exe, folder).await?;
            for (item, path) in config["route"]["rule_set"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .zip(paths)
            {
                item["path"] = json!(path);
            }
        }
        tokio::fs::create_dir_all(folder)
            .await
            .map_err(|_| "Не удалось создать рабочую папку ядра")?;
        drop(probe);
        let mut session = launch(exe, folder, &config).await?;
        let secrets = log_secrets(&server.outbound, &api.secret);
        if let Some(reader) = session.child.stdout.take() {
            session
                .jobs
                .spawn(forward_log(reader, app.clone(), secrets.clone()));
        }
        if let Some(reader) = session.child.stderr.take() {
            session
                .jobs
                .spawn(forward_log(reader, app.clone(), secrets));
        }
        api.wait_ready(&mut session.child).await?;
        session.jobs.spawn(api.monitor(app.clone()));
        self.session = Some(session);
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<(), String> {
        if let Some(session) = self.session.as_mut() {
            if session.child.kill().await.is_err() && self.is_running() {
                return Err("Не удалось остановить sing-box".into());
            }
        }
        self.session = None;
        Ok(())
    }
}

fn session_config(
    server: &Server,
    mode: &crate::apps::Mode,
    port: u16,
    secret: &str,
) -> Result<Value, String> {
    let mut config = build_config(server, &mode.routing, mode.tun, port, secret)?;
    if let Some(rule) = mode.bypass()? {
        let rules = config["route"]["rules"].as_array_mut().unwrap();
        let position = rules
            .iter()
            .position(|r| r["ip_is_private"] == true)
            .unwrap();
        rules.insert(position + 1, rule);
    }
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn sample() -> Server {
        crate::parser::parse_payload("hy2://test-password@example.org:443?sni=example.org")
            .unwrap()
            .remove(0)
    }

    #[test]
    fn redacts_secrets_before_emitting_events() {
        let outbound = json!({
            "password":"opaque",
            "tls":{"reality":{"short_id":"beef"}},
            "transport":{"path":"/","headers":{"Authorization":["Bearer opaque"]}}
        });
        let secrets = log_secrets(&outbound, "control-key");
        let line = "host/path: Bearer opaque, opaque, beef, control-key".to_owned();
        assert_eq!(redact(line, &secrets), "host/path: █, █, █, █");
    }

    #[test]
    fn modes_are_explicit_and_never_expose_listeners_to_the_lan() {
        let server = sample();
        let smart = build_config(&server, "smart", true, 9988, "credential").unwrap();
        assert_eq!(smart["route"]["rule_set"][0]["path"], "geoip-ru.srs");
        assert_eq!(
            smart["route"]["rule_set"][1]["path"],
            "geosite-category-ru.srs"
        );
        assert_eq!(smart["route"]["final"], "vpn");
        assert_eq!(smart["route"]["auto_detect_interface"], true);
        assert_eq!(smart["inbounds"][1]["type"], "tun");
        assert_eq!(smart["dns"]["servers"][0]["type"], "https");
        assert_eq!(smart["outbounds"][0]["tag"], "vpn");
        assert_eq!(smart["outbounds"][0]["password"], "test-password");
        assert_eq!(
            smart["experimental"]["clash_api"]["external_controller"],
            "127.0.0.1:9988"
        );
        for mode in ["global", "proxy"] {
            let config = build_config(&server, mode, false, 9988, "credential").unwrap();
            assert_eq!(config["inbounds"].as_array().unwrap().len(), 1);
            assert_eq!(config["inbounds"][0]["listen"], LOOPBACK);
            assert_eq!(config["route"]["rule_set"], json!([]));
        }
        assert!(build_config(&server, "proxy", true, 9988, "credential").is_err());
        assert!(build_config(&server, "unknown", false, 9988, "credential").is_err());
        assert!(build_config(&server, "global", false, 9988, "").is_err());
    }

    #[tokio::test]
    #[ignore = "Requires SING_BOX_EXE and both RU rule sets next to it"]
    async fn integration_sing_box_modes() {
        let exe = PathBuf::from(std::env::var_os("SING_BOX_EXE").expect("SING_BOX_EXE"));
        let folder = exe.parent().unwrap();
        let file = std::env::temp_dir().join(format!("restvpn-{}.json", Uuid::new_v4()));
        for (routing, tun) in [
            ("global", false),
            ("global", true),
            ("smart", false),
            ("smart", true),
            ("proxy", false),
        ] {
            for host in ["example.org", "203.0.113.1", "[2001:db8::1]"] {
                let server =
                    crate::parser::parse_payload(&format!("hy2://test@{host}:443?sni=example.org"))
                        .unwrap()
                        .remove(0);
                use crate::apps::{Mode, Split};
                let apps = vec!["chrome.exe".into(), "Example App.exe".into()];
                let split = match host {
                    "example.org" => Split::Include { apps },
                    "203.0.113.1" => Split::Exclude { apps },
                    _ => Split::Off,
                };
                let mode = Mode {
                    routing: routing.into(),
                    tun,
                    split: Some(split),
                };
                let config = session_config(&server, &mode, 9988, "test").unwrap();
                let filter = config["route"]["rules"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|r| r["type"] == "logical");
                assert_eq!(filter.is_some(), tun && host != "[2001:db8::1]");
                if let Some(r) = filter {
                    assert_eq!(r["rules"][0]["inbound"][0], "tun-in");
                    assert_eq!(r["rules"][1]["invert"], host == "example.org");
                }
                // Only synthetic profiles are written to disk by this test.
                tokio::fs::write(&file, config.to_string()).await.unwrap();
                let out = Command::new(&exe)
                    .args(["check", "--disable-color", "-c"])
                    .arg(&file)
                    .current_dir(folder)
                    .output()
                    .await
                    .unwrap();
                tokio::fs::remove_file(&file).await.unwrap();
                let messages = format!(
                    "{}{}",
                    String::from_utf8_lossy(&out.stdout),
                    String::from_utf8_lossy(&out.stderr)
                );
                assert!(
                    out.status.success() && !messages.contains("WARN"),
                    "{routing}, tun={tun}, {host}: {messages}"
                );
                println!("sing-box check passed: {routing}, tun={tun}, {host}");
            }
        }
    }

    #[test]
    fn split_dns_and_endpoint_exceptions_precede_the_default_route() {
        let config = build_config(&sample(), "smart", true, 9988, "test").unwrap();
        let route = &config["route"];
        assert_eq!(route["rules"][0]["domain"][0], "example.org");
        assert_eq!(route["rules"][0]["outbound"], "direct");
        assert_eq!(config["outbounds"][0]["domain_resolver"], "bootstrap");
        let dns = &config["dns"];
        assert_eq!(dns["final"], "remote");
        assert_eq!(dns["servers"][2]["type"], "https");
        assert_eq!(dns["servers"][2]["detour"], "vpn");
        assert_eq!(dns["servers"][0]["server"], "77.88.8.8");
        assert!(dns["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["rule_set"] == "geosite-category-ru" && r["server"] == "bootstrap"));
        let rules = route["rules"].as_array().unwrap();
        let index =
            |field: &str, value: &str| rules.iter().position(|r| r[field] == value).unwrap();
        assert!(index("rule_set", "geosite-category-ru") < index("action", "resolve"));
        assert!(index("action", "resolve") < index("rule_set", "geoip-ru"));
        assert!(rules
            .iter()
            .any(|r| r["ip_is_private"] == true && r["outbound"] == "direct"));
        for (host, cidr) in [
            ("203.0.113.1", "203.0.113.1/32"),
            ("[2001:db8::1]", "2001:db8::1/128"),
        ] {
            let server = crate::parser::parse_payload(&format!("trojan://test@{host}:443"))
                .unwrap()
                .remove(0);
            let config = build_config(&server, "global", true, 9988, "test").unwrap();
            assert_eq!(config["inbounds"][1]["route_exclude_address"][0], cidr);
            assert_eq!(config["route"]["rules"][0]["ip_cidr"][0], cidr);
            assert_eq!(config["route"]["rules"][0]["outbound"], "direct");
        }
    }

    #[cfg(windows)]
    #[tokio::test]
    #[ignore = "Requires SING_BOX_EXE"]
    async fn job_handle_loss_terminates_only_the_assigned_core() {
        let exe = PathBuf::from(std::env::var_os("SING_BOX_EXE").unwrap());
        let api = Controller::new().unwrap();
        let mut config = build_config(&sample(), "proxy", false, api.port, &api.secret).unwrap();
        let port = TcpListener::bind((LOOPBACK, 0))
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        config["inbounds"][0]["listen_port"] = json!(port);
        let mut session = launch(&exe, exe.parent().unwrap(), &config).await.unwrap();
        api.wait_ready(&mut session.child).await.unwrap();
        // Keep the child handle alive so kill_on_drop cannot mask a broken job.
        drop(session._job);
        timeout(Duration::from_secs(3), session.child.wait())
            .await
            .unwrap()
            .unwrap();
        let _released = TcpListener::bind((LOOPBACK, port)).unwrap();
    }

    // Only loopback sockets on ephemeral ports. Neither system proxy nor TUN
    // is enabled, and no user credentials or external endpoints are needed.
    #[tokio::test]
    #[ignore = "Requires SING_BOX_EXE"]
    async fn integration_sing_box_lifecycle() {
        let exe = PathBuf::from(std::env::var_os("SING_BOX_EXE").expect("SING_BOX_EXE"));
        let proxy = TcpListener::bind((LOOPBACK, 0)).unwrap();
        let address = proxy.local_addr().unwrap();
        let api = Controller::new().unwrap();
        let mut config = build_config(&sample(), "proxy", false, api.port, &api.secret).unwrap();
        config["inbounds"][0]["listen_port"] = json!(address.port());
        drop(proxy);
        let mut session = launch(&exe, exe.parent().unwrap(), &config).await.unwrap();
        api.wait_ready(&mut session.child).await.unwrap();
        let stream = tokio::net::TcpStream::connect(address).await.unwrap();
        drop(stream);
        let mut events = api.get("traffic").await.unwrap();
        let packet = events.chunk().await.unwrap().unwrap();
        let rate: Traffic = serde_json::from_slice(&packet).unwrap();
        assert_eq!((rate.up, rate.down), (0, 0));
        let mut manager = CoreManager {
            session: Some(session),
        };
        assert!(manager.is_running());
        manager.stop().await.unwrap();
        assert!(!manager.is_running());
        manager.stop().await.unwrap();
    }
}
