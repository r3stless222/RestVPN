//! Direct endpoint latency, including DNS. UDP-only endpoints can be reachable
//! through sing-box even when neither TCP nor HTTP answers on their port.

use crate::parser::Server;
use futures_util::{stream, StreamExt};
use reqwest::{redirect::Policy, Client, Url};
use serde::Serialize;
use std::net::Ipv6Addr;
use tokio::{
    net::TcpStream,
    time::{timeout, Duration, Instant},
};

const TIMEOUT: Duration = Duration::from_secs(3);
const CONCURRENCY: usize = 16;

#[derive(Debug, Serialize)]
pub struct Probe {
    pub id: String,
    pub ms: Option<u32>,
}

fn endpoint(server: &Server) -> Option<Url> {
    let tls = server.port == 443
        || server
            .outbound
            .pointer("/tls/enabled")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
    let scheme = if tls { "https" } else { "http" };
    let host = server.host.trim_matches(['[', ']']);
    let authority = if host.parse::<Ipv6Addr>().is_ok() {
        format!("[{host}]")
    } else {
        if host.contains(['/', '\\', '?', '#', '@', ':', '%'])
            || host.chars().any(char::is_whitespace)
        {
            return None;
        }
        host.to_owned()
    };
    Url::parse(&format!("{scheme}://{authority}:{}/", server.port)).ok()
}

async fn probe(server: Server, http: bool, client: Option<Client>) -> Probe {
    let started = Instant::now();
    let attempt = async {
        if http {
            // Any HTTP status, including 403/405, proves the server answered.
            client?.head(endpoint(&server)?).send().await.ok()?;
        } else {
            let host = server.host.trim_matches(['[', ']']);
            TcpStream::connect((host, server.port)).await.ok()?;
        }
        Some(started.elapsed().as_millis().max(1) as u32)
    };
    let ms = timeout(TIMEOUT, attempt).await.ok().flatten();
    Probe { id: server.id, ms }
}

pub async fn measure(servers: Vec<Server>, http: bool) -> Vec<Probe> {
    let client = if http {
        Client::builder()
            .no_proxy()
            .redirect(Policy::none())
            .pool_max_idle_per_host(0)
            .timeout(TIMEOUT)
            .build()
            .ok()
    } else {
        None
    };
    let mut results: Vec<_> = stream::iter(servers)
        .map(|server| probe(server, http, client.clone()))
        .buffer_unordered(CONCURRENCY)
        .collect()
        .await;
    results.sort_by(|a, b| {
        a.ms.unwrap_or(u32::MAX)
            .cmp(&b.ms.unwrap_or(u32::MAX))
            .then_with(|| a.id.cmp(&b.id))
    });
    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
        net::TcpListener,
    };

    fn server(id: &str, host: &str, port: u16) -> Server {
        Server {
            id: id.into(),
            name: id.into(),
            protocol: "vless".into(),
            host: host.into(),
            port,
            outbound: serde_json::json!({}),
            members: None,
        }
    }

    #[test]
    fn http_urls_accept_ipv6_and_reject_userinfo() {
        let url = endpoint(&server("a", "::1", 443)).unwrap();
        assert_eq!(url.as_str(), "https://[::1]/");
        assert!(endpoint(&server("b", "foo@127.0.0.1", 443)).is_none());
    }

    #[tokio::test]
    async fn successful_tcp_probes_sort_before_unreachable_servers() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let servers = vec![
            server("bad", "127.0.0.1", 0),
            server("ok", "127.0.0.1", port),
        ];
        let results = measure(servers, false).await;
        assert_eq!(results[0].id, "ok");
        assert!(results[0].ms.is_some());
        assert_eq!(results[1].ms, None);
    }

    #[tokio::test]
    async fn http_head_does_not_follow_redirects() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let responder = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = BufReader::new(&mut socket).lines();
            assert_eq!(
                request.next_line().await.unwrap().unwrap(),
                "HEAD / HTTP/1.1"
            );
            while let Some(header) = request.next_line().await.unwrap() {
                if header.is_empty() {
                    break;
                }
            }
            socket
                .write_all(b"HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:0/\r\n\r\n")
                .await
                .unwrap();
        });
        let results = measure(vec![server("ok", "127.0.0.1", port)], true).await;
        assert!(results[0].ms.is_some());
        responder.await.unwrap();
    }
}
