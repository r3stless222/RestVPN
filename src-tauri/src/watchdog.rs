//! Single owner for connect, disconnect and crash recovery. A cancellation
//! signal interrupts a pending startup or HTTPS check before stop takes the lock.
use crate::{
    check_tunnel,
    core_manager::{CoreManager, PROXY_PORT},
    executable,
    library::Library,
    parser::Server,
    system_proxy::{self, ProxyGuard},
};
use std::{
    future::Future,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager};
use tokio::{
    sync::{watch, Mutex},
    time::sleep,
};

#[derive(Clone)]
pub struct Profile {
    pub server: Server,
    pub routing: String,
    pub tun: bool,
}

impl Profile {
    pub async fn start(&self, app: &AppHandle) -> Result<CoreManager, String> {
        if self.tun && !system_proxy::is_admin() {
            return Err("Для TUN нужны права администратора".into());
        }
        let exe = executable(app)?;
        if !exe.is_file() {
            return Err("Установите sing-box.exe и перезапустите приложение".into());
        }
        let folder = app
            .path()
            .app_local_data_dir()
            .map_err(|e| e.to_string())?
            .join("run");
        if let Some(nodes) = &self.server.members {
            let _ = app.emit(
                "core-log",
                format!(
                    "Автовыбор провайдера. Проверяем узлы через HTTPS ({})",
                    nodes.len()
                ),
            );
        }
        let node = crate::core_manager::select_member(&exe, &folder, &self.server).await?;
        let mut core = CoreManager::default();
        core.start(app, &exe, &folder, node, &self.routing, self.tun)
            .await?;
        if let Err(message) = check_tunnel(PROXY_PORT).await {
            core.stop().await?;
            return Err(message);
        }
        Ok(core)
    }
}

#[derive(Default)]
pub struct Connection {
    pub active: Option<Profile>,
    pub recovering: bool,
    core: CoreManager,
    proxy: Option<ProxyGuard>,
    retries: Retries,
}

impl Connection {
    pub fn activate(&mut self, profile: Profile, mut core: CoreManager) -> Result<(), String> {
        if !core.is_running() {
            return Err("Ядро завершило работу при подключении".into());
        }
        // Only install the registry override after the replacement has been
        // verified. Dropping a failed/cancelled core closes its Windows job.
        if !profile.tun && profile.routing != "proxy" {
            self.proxy = Some(ProxyGuard::enable(PROXY_PORT)?);
        }
        self.core = core;
        self.active = Some(profile);
        self.recovering = false;
        self.retries.connected = Some(Instant::now());
        Ok(())
    }

    fn restore_proxy(&mut self) -> Result<(), String> {
        if let Some(mut proxy) = self.proxy.take() {
            proxy.restore()?;
        }
        Ok(())
    }

    async fn stop(&mut self) -> Result<(), String> {
        self.active = None;
        self.recovering = false;
        self.retries = Retries::default();
        let restore = self.restore_proxy();
        std::mem::take(&mut self.core).stop().await?;
        restore
    }
}

pub struct Session {
    pub connection: Mutex<Connection>,
    cancel: watch::Sender<()>,
    exiting: AtomicBool,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            connection: Mutex::default(),
            cancel: watch::channel(()).0,
            exiting: AtomicBool::new(false),
        }
    }
}

impl Session {
    pub async fn start(&self, profile: &Profile, app: &AppHandle) -> Result<CoreManager, String> {
        let mut cancelled = self.cancel.subscribe();
        if self.exiting.load(Ordering::Acquire) {
            return Err("RestVPN завершает работу".into());
        }
        interruptible(&mut cancelled, profile.start(app))
            .await
            .ok_or_else(|| "Подключение отменено".to_owned())?
    }

    pub async fn stop(&self, exiting: bool) -> Result<(), String> {
        if exiting {
            self.exiting.store(true, Ordering::Release);
        }
        self.cancel.send_replace(());
        self.connection.lock().await.stop().await
    }
}

async fn interruptible<T>(
    signal: &mut watch::Receiver<()>,
    work: impl Future<Output = T>,
) -> Option<T> {
    tokio::select! {
        biased;
        _ = signal.changed() => None,
        result = work => Some(result),
    }
}

// Bound a crash loop even when a faulty core briefly answers the HTTPS probe.
#[derive(Default)]
struct Retries {
    attempts: usize,
    connected: Option<Instant>,
}

impl Retries {
    const DELAYS: [u64; 5] = [1, 2, 4, 8, 16];

    fn next(&mut self) -> Option<Duration> {
        if self
            .connected
            .take()
            .is_some_and(|t| t.elapsed() >= Duration::from_secs(60))
        {
            self.attempts = 0;
        }
        let delay = *Self::DELAYS.get(self.attempts)?;
        self.attempts += 1;
        Some(Duration::from_secs(delay))
    }
}

pub async fn monitor(app: AppHandle) {
    let state = app.state::<Session>();
    loop {
        sleep(Duration::from_millis(650)).await;
        let mut connection = state.connection.lock().await;
        if connection.active.is_none() || connection.core.is_running() {
            continue;
        }
        if !connection.recovering {
            connection.recovering = true;
            if let Err(e) = connection.restore_proxy() {
                let _ = app.emit("core-log", e);
            }
            let _ = app.emit("core-recovering", ());
        }
        let Some(delay) = connection.retries.next() else {
            let _ = connection.stop().await;
            let _ = app.emit("core-exit", ());
            continue;
        };
        let attempt = connection.retries.attempts;
        let mut cancelled = state.cancel.subscribe();
        drop(connection);
        if interruptible(&mut cancelled, sleep(delay)).await.is_none() {
            continue;
        }
        let mut connection = state.connection.lock().await;
        if !connection.recovering || cancelled.has_changed().unwrap_or(true) {
            continue;
        }
        let Some(mut profile) = connection.active.clone() else {
            continue;
        };
        let _ = app.emit(
            "core-log",
            format!("Повторное подключение {attempt}/{}", Retries::DELAYS.len()),
        );
        // Use the refreshed credentials for the same selected server only.
        let result = async {
            profile.server = app.state::<Library>().find(&profile.server.id)?;
            let core = profile.start(&app).await?;
            connection.activate(profile, core)
        };
        match interruptible(&mut cancelled, result).await {
            Some(Ok(())) => {
                let _ = app.emit("core-restored", ());
            }
            Some(Err(error)) => {
                let _ = app.emit("core-log", error);
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_lived_restarts_are_bounded_and_stable_sessions_reset_the_limit() {
        let mut retries = Retries::default();
        for delay in Retries::DELAYS {
            retries.connected = Some(Instant::now());
            assert_eq!(retries.next(), Some(Duration::from_secs(delay)));
        }
        assert_eq!(retries.next(), None);
        retries.connected = Some(Instant::now() - Duration::from_secs(61));
        assert_eq!(retries.next(), Some(Duration::from_secs(1)));
    }

    #[tokio::test]
    async fn manual_disconnect_cancels_pending_recovery_and_prevents_restart() {
        let state = Session::default();
        let mut cancelled = state.cancel.subscribe();
        let lock = state.connection.lock().await;
        let stop = state.stop(false);
        let work = async {
            let result = interruptible(&mut cancelled, std::future::pending::<()>()).await;
            assert!(result.is_none());
            drop(lock);
        };
        let (stopped, ()) =
            tokio::time::timeout(Duration::from_secs(1), async { tokio::join!(stop, work) })
                .await
                .unwrap();
        stopped.unwrap();
        let session = state.connection.lock().await;
        assert!(session.active.is_none() && !session.recovering);
    }
}
