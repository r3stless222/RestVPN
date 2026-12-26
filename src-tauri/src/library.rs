//! Persist the complete library locally, expose only display data to React.
use crate::{
    parser::{self, Server},
    vault,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager, State};
use uuid::Uuid;

const UPDATE_AFTER: u64 = 6 * 3600;

#[derive(Clone, Serialize, Deserialize)]
struct Subscription {
    #[serde(default)]
    metadata: Option<crate::provider::Metadata>,
    id: String,
    url: String,
    updated: u64,
    servers: Vec<Server>,
}

impl Subscription {
    fn due(&self, first_run: bool) -> bool {
        first_run || now().saturating_sub(self.updated) >= UPDATE_AFTER
    }
}

// Only match a server when its key is unique on both sides. A provider can
// reorder named aliases, rename a single endpoint or rotate its credentials.
// The webview persists ids, never array indexes or secret connection fields.
fn reconcile(previous: &[Server], next: &mut [Server], shared: &HashSet<String>) {
    type Key = fn(&Server) -> String;
    fn unique(items: &[Server], key: Key) -> HashMap<String, Option<usize>> {
        let mut index = HashMap::new();
        for (i, server) in items.iter().enumerate() {
            index
                .entry(key(server))
                .and_modify(|v| *v = None)
                .or_insert(Some(i));
        }
        index
    }
    let keys: [Key; 3] = [
        |s| format!("{}\0{}", s.outbound, s.name),
        |s| s.outbound.to_string(),
        |s| format!("{}\0{}\0{}\0{}", s.protocol, s.host, s.port, s.name),
    ];
    let mut matched = vec![false; next.len()];
    let mut used = HashSet::new();
    // Keep the selected group across the initial placeholder migration and
    // provider changes to the first node, even if it is also listed separately.
    for (i, server) in next.iter().enumerate() {
        if server.members.is_some() && previous.iter().any(|old| old.id == server.id) {
            used.insert(server.id.clone());
            matched[i] = true;
        }
    }
    for key in keys {
        let old = unique(previous, key);
        for (key, new_index) in unique(next, key) {
            let (Some(i), Some(&Some(j))) = (new_index, old.get(&key)) else {
                continue;
            };
            let prior = &previous[j];
            if matched[i] || shared.contains(&prior.id) && prior.outbound != next[i].outbound {
                continue;
            }
            if used.insert(prior.id.clone()) {
                next[i].id.clone_from(&prior.id);
                matched[i] = true;
            }
        }
    }
    // A new alias must never take an old selection just because it came first.
    used.extend(previous.iter().map(|s| s.id.clone()));
    for (server, matched) in next.iter_mut().zip(matched) {
        if !matched && !used.insert(server.id.clone()) {
            server.id = Uuid::new_v4().to_string();
        }
    }
}

#[derive(Default, Clone, Serialize, Deserialize)]
struct Data {
    manual: Vec<Server>,
    feeds: Vec<Subscription>,
}

pub struct Library {
    path: PathBuf,
    data: Mutex<Result<Data, String>>,
}

#[derive(Serialize)]
pub struct Catalog {
    servers: Vec<Summary>,
    subscriptions: Vec<Source>,
}

#[derive(Serialize)]
struct Summary {
    unsupported: bool,
    id: String,
    name: String,
    protocol: String,
    insecure: bool,
    reality: bool,
}

#[derive(Serialize)]
struct Source {
    metadata: Option<crate::provider::Metadata>,
    id: String,
    name: String,
    updated: u64,
    count: usize,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

impl Data {
    fn update_feed(
        &mut self,
        index: usize,
        mut servers: Vec<Server>,
        metadata: crate::provider::Metadata,
    ) {
        let shared = self
            .manual
            .iter()
            .chain(
                self.feeds
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != index)
                    .flat_map(|(_, f)| f.servers.iter()),
            )
            .map(|s| s.id.clone())
            .collect();
        let feed = &mut self.feeds[index];
        reconcile(&feed.servers, &mut servers, &shared);
        feed.servers = servers;
        feed.metadata = Some(metadata);
        feed.updated = now();
    }

    fn servers(&self) -> impl Iterator<Item = &Server> {
        let mut ids = HashSet::new();
        self.manual
            .iter()
            .chain(self.feeds.iter().flat_map(|f| f.servers.iter()))
            .filter(move |s| !parser::hwid_notice(s) && ids.insert(s.id.as_str()))
    }

    fn view(&self) -> Catalog {
        Catalog {
            servers: self
                .servers()
                .map(|s| Summary {
                    unsupported: s.unsupported(),
                    id: s.id.clone(),
                    name: s.name.clone(),
                    protocol: s.protocol.clone(),
                    insecure: s
                        .outbound
                        .pointer("/tls/insecure")
                        .is_some_and(|v| v == true),
                    reality: s
                        .outbound
                        .pointer("/tls/reality/enabled")
                        .is_some_and(|v| v == true),
                })
                .collect(),
            subscriptions: self
                .feeds
                .iter()
                .map(|f| Source {
                    metadata: f.metadata.clone(),
                    id: f.id.clone(),
                    updated: f.updated,
                    count: f.servers.iter().filter(|s| !parser::hwid_notice(s)).count(),
                    name: f
                        .metadata
                        .as_ref()
                        .and_then(|m| m.title.clone())
                        .or_else(|| {
                            url::Url::parse(&f.url)
                                .ok()
                                .and_then(|u| u.host_str().map(String::from))
                        })
                        .unwrap_or_default(),
                })
                .collect(),
        }
    }
}

impl Library {
    pub fn open(path: PathBuf) -> Self {
        let data = vault::load(&path).and_then(|bytes| match bytes {
            None => Ok(Data::default()),
            Some(bytes) => serde_json::from_slice(&bytes)
                .map_err(|_| "Не удалось прочитать сохранённые серверы".into()),
        });
        Self {
            path,
            data: Mutex::new(data),
        }
    }

    fn read<T>(&self, f: impl FnOnce(&Data) -> T) -> Result<T, String> {
        let guard = self.data.lock().map_err(|_| "Хранилище недоступно")?;
        guard.as_ref().map(f).map_err(Clone::clone)
    }

    // Commit a copy only after atomic persistence succeeds. Failed/empty
    // downloads and failed decryption never overwrite the last working data.
    fn change(
        &self,
        edit: impl FnOnce(&mut Data) -> Result<(), String>,
    ) -> Result<Catalog, String> {
        let mut guard = self.data.lock().map_err(|_| "Хранилище недоступно")?;
        let mut data = guard.clone()?;
        edit(&mut data)?;
        let bytes = serde_json::to_vec(&data).map_err(|_| "Ошибка сохранения серверов")?;
        vault::save(&self.path, &bytes)?;
        let result = data.view();
        *guard = Ok(data);
        Ok(result)
    }

    pub fn find(&self, id: &str) -> Result<Server, String> {
        self.read(|data| data.servers().find(|s| s.id == id).cloned())?
            .ok_or("Сервер не найден".into())
    }

    pub fn all(&self) -> Result<Vec<Server>, String> {
        self.read(|data| {
            data.servers()
                .filter(|s| !s.unsupported())
                .cloned()
                .collect()
        })
    }

    async fn refresh(&self, id: &str) -> Result<Catalog, String> {
        let url = self
            .read(|data| {
                data.feeds
                    .iter()
                    .find(|f| f.id == id)
                    .map(|f| f.url.clone())
            })?
            .ok_or("Подписка не найдена")?;
        let (servers, metadata) = parser::fetch_subscription(&url).await?;
        self.change(|data| {
            let index = data
                .feeds
                .iter()
                .position(|f| f.id == id)
                .ok_or("Подписка удалена")?;
            data.update_feed(index, servers, metadata);
            Ok(())
        })
    }
}

#[tauri::command]
pub fn catalog(library: State<'_, Library>) -> Result<Catalog, String> {
    library.read(Data::view)
}

#[tauri::command]
pub async fn import_servers(
    library: State<'_, Library>,
    text: Option<String>,
) -> Result<Catalog, String> {
    let input = match text {
        Some(text) => text,
        None => arboard::Clipboard::new()
            .and_then(|mut c| c.get_text())
            .map_err(|_| "Буфер обмена пуст или недоступен")?,
    };
    let input = input.trim();
    if input.starts_with("https://") || input.starts_with("http://") {
        let (servers, metadata) = parser::fetch_subscription(input).await?;
        return library.change(|data| {
            if let Some(index) = data.feeds.iter().position(|f| f.url == input) {
                data.update_feed(index, servers, metadata);
            } else {
                data.feeds.push(Subscription {
                    metadata: Some(metadata),
                    id: Uuid::new_v4().to_string(),
                    url: input.into(),
                    updated: now(),
                    servers,
                });
            }
            Ok(())
        });
    }
    let servers = parser::parse_payload(input)?;
    library.change(|data| {
        let mut known: HashSet<_> = data.manual.iter().map(|s| s.id.clone()).collect();
        let initial = known.len();
        data.manual
            .extend(servers.into_iter().filter(|s| known.insert(s.id.clone())));
        if initial == known.len() {
            return Err("Эти серверы уже добавлены".into());
        }
        Ok(())
    })
}

#[tauri::command]
pub async fn refresh_subscription(
    library: State<'_, Library>,
    id: String,
) -> Result<Catalog, String> {
    library.refresh(&id).await
}

#[tauri::command]
pub fn remove_item(
    library: State<'_, Library>,
    id: String,
    subscription: bool,
) -> Result<Catalog, String> {
    library.change(|data| {
        if subscription {
            data.feeds.retain(|f| f.id != id);
        } else {
            data.manual.retain(|s| s.id != id);
            for f in &mut data.feeds {
                f.servers.retain(|s| s.id != id)
            }
        }
        Ok(())
    })
}

pub async fn schedule(app: AppHandle) {
    let mut first_run = true;
    loop {
        let library = app.state::<Library>();
        let due = library
            .read(|data| {
                data.feeds
                    .iter()
                    .filter(|f| f.due(first_run))
                    .map(|f| f.id.clone())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        first_run = false;
        for id in due {
            match library.refresh(&id).await {
                Ok(data) => {
                    let _ = app.emit("catalog-changed", &data);
                }
                Err(e) => {
                    let _ = app.emit("core-log", format!("Ошибка автообновления: {e}"));
                }
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(900)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_survives_reordered_aliases_and_rotated_passwords() {
        let old = parser::parse_payload(
            "trojan://one@example.org:443#First\ntrojan://one@example.org:443#Second",
        )
        .unwrap();
        let mut new = parser::parse_payload(
            "trojan://one@example.org:443#Second\ntrojan://one@example.org:443#First",
        )
        .unwrap();
        reconcile(&old, &mut new, &HashSet::new());
        assert_eq!(new[0].id, old[1].id);
        assert_eq!(new[1].id, old[0].id);
        let mut rotated = parser::parse_payload("trojan://two@example.org:443#Second").unwrap();
        reconcile(&new, &mut rotated, &HashSet::new());
        assert_eq!(rotated[0].id, old[1].id);
        assert_eq!(rotated[0].outbound["password"], "two");
        let mut unrelated =
            parser::parse_payload("trojan://two@other.example.org:443#Second").unwrap();
        reconcile(&rotated, &mut unrelated, &HashSet::new());
        assert_ne!(unrelated[0].id, old[1].id);
    }

    #[test]
    fn refreshes_recent_feeds_on_startup_then_every_six_hours() {
        let mut feed = Subscription {
            metadata: None,
            id: "1".into(),
            url: "https://example.org".into(),
            updated: now(),
            servers: Vec::new(),
        };
        assert!(feed.due(true));
        assert!(!feed.due(false));
        feed.updated -= UPDATE_AFTER;
        assert!(feed.due(false));
    }

    #[test]
    fn old_hwid_placeholder_is_hidden_and_retried_on_startup() {
        let feed = Subscription {
            metadata: None,
            id: "1".into(),
            url: "https://example.org/sub".into(),
            updated: now(),
            servers: parser::parse_payload("trojan://demo@127.0.0.1:443#Включите передачу HWID")
                .unwrap(),
        };
        assert!(feed.due(true));
        assert!(!feed.due(false));
        let data = Data {
            manual: vec![],
            feeds: vec![feed],
        };
        assert_eq!(data.view().subscriptions[0].count, 0);
        assert_eq!(data.servers().count(), 0);
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn failed_refresh_keeps_the_last_working_subscription_after_restart() {
        use tokio::{
            io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/sub", listener.local_addr().unwrap());
        let provider = tokio::spawn(async move {
            for body in ["trojan://test@example.org:443#First", "[]"] {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut lines = BufReader::new(&mut socket).lines();
                while let Some(line) = lines.next_line().await.unwrap() {
                    if line.is_empty() {
                        break;
                    }
                }
                socket.write_all(format!(
                    "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",body.len()
                ).as_bytes()).await.unwrap();
            }
        });
        let path = std::env::temp_dir().join(format!("restvpn-{}.dat", Uuid::new_v4()));
        let library = Library::open(path.clone());
        library
            .change(|data| {
                data.feeds.push(Subscription {
                    metadata: None,
                    id: "feed".into(),
                    url,
                    updated: 0,
                    servers: vec![],
                });
                Ok(())
            })
            .unwrap();
        assert_eq!(
            library.refresh("feed").await.unwrap().servers[0].name,
            "First"
        );
        let before = std::fs::read(&path).unwrap();
        assert!(library.refresh("feed").await.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert_eq!(Library::open(path.clone()).all().unwrap()[0].name, "First");
        provider.await.unwrap();
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn catalog_deduplicates_and_hides_credentials() {
        let manual =
            parser::parse_payload("trojan://private-password@example.org:443#Amsterdam").unwrap();
        let mut data = Data {
            manual: manual.clone(),
            feeds: vec![Subscription {
                metadata: None,
                id: "1".into(),
                url: "https://provider.org/token-123".into(),
                updated: 1,
                servers: manual,
            }],
        };
        let view = data.view();
        assert_eq!(view.servers.len(), 1);
        let wire = serde_json::to_string(&view).unwrap();
        assert!(!wire.contains("token-123") && !wire.contains("private-password"));
        data.feeds.clear();
        assert_eq!(data.view().servers.len(), 1);
    }
}
