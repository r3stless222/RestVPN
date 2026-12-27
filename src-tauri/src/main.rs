#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apps;
mod core_manager;
mod hwid;
mod instance;
mod library;
#[cfg(windows)]
mod lifecycle;
mod parser;
mod ping;
mod provider;
mod rules;
mod system_proxy;
mod tray;
mod vault;
mod watchdog;

use core_manager::PROXY_PORT;
use library::Library;
use serde::Serialize;
use std::{net::IpAddr, path::PathBuf, time::Duration};
use tauri::{AppHandle, Emitter, Manager, State};
use watchdog::{Profile, Session};

fn executable(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = if cfg!(debug_assertions) {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    } else {
        app.path().resource_dir().map_err(|e| e.to_string())?
    };
    Ok(dir.join("binaries").join("sing-box.exe"))
}

#[derive(Serialize)]
struct Environment {
    demo: bool,
    admin: bool,
    autostart: bool,
    minimized: bool,
    recovering: bool,
    active: Option<String>,
    port: u16,
}

#[tauri::command]
async fn environment(app: AppHandle, state: State<'_, Session>) -> Result<Environment, String> {
    let missing = !executable(&app)?.is_file();
    if missing && !cfg!(debug_assertions) {
        return Err("Не найден binaries/sing-box.exe. Распакуйте архив RestVPN целиком или запустите binaries/download-sing-box.ps1 и откройте приложение снова.".into());
    }
    let startup = system_proxy::autostart();
    let session = state.connection.lock().await;
    Ok(Environment {
        demo: missing,
        admin: system_proxy::is_admin(),
        autostart: startup.is_some(),
        minimized: startup.unwrap_or(false),
        recovering: session.recovering,
        active: session.active.as_ref().map(|p| p.server.id.clone()),
        port: PROXY_PORT,
    })
}

#[tauri::command]
async fn connect(
    app: AppHandle,
    state: State<'_, Session>,
    library: State<'_, Library>,
    id: String,
    alternatives: Vec<String>,
    mode: apps::Mode,
) -> Result<String, String> {
    if mode.tun && !system_proxy::is_admin() {
        return Err("Для TUN нужны права администратора".into());
    }
    let mut session = state.connection.lock().await;
    if session.active.is_some() {
        return Err("Сначала отключите соединение".into());
    }
    let mut candidates = std::iter::once(id)
        .chain(alternatives.into_iter().take(4))
        .peekable();
    loop {
        let candidate = candidates.next().ok_or("Нет доступных серверов")?;
        let profile = Profile {
            server: library.find(&candidate)?,
            mode: mode.clone(),
        };
        match state.start(&profile, &app).await {
            Ok(core) => {
                session.activate(profile, core)?;
                return Ok(candidate);
            }
            Err(message) => {
                if candidates.peek().is_none() || message != TUNNEL_ERROR {
                    return Err(message);
                }
                let _ = app.emit("core-log", "Нет ответа HTTPS. Пробуем следующий сервер.");
            }
        }
    }
}

#[tauri::command]
async fn disconnect(state: State<'_, Session>) -> Result<(), String> {
    state.stop(false).await
}

#[tauri::command]
async fn probe(
    library: State<'_, Library>,
    http: bool,
    id: Option<String>,
) -> Result<Vec<ping::Probe>, String> {
    let servers = match id {
        Some(id) => vec![library.find(&id)?],
        None => library.all()?,
    };
    Ok(ping::measure(servers, http).await)
}

fn ip_client(port: Option<u16>) -> Result<reqwest::Client, String> {
    let mut client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(6))
        .redirect(reqwest::redirect::Policy::none());
    if let Some(port) = port {
        let proxy =
            reqwest::Proxy::all(format!("http://127.0.0.1:{port}")).map_err(|e| e.to_string())?;
        client = client.proxy(proxy);
    }
    client.build().map_err(|_| "Недоступен HTTP-клиент".into())
}

const TUNNEL_ERROR: &str = "Нет ответа через VPN. Проверьте сервер, параметры и журнал.";

async fn check_tunnel(port: u16) -> Result<(), String> {
    let client = ip_client(Some(port))?;
    let ip = async {
        let response = client.get("https://api64.ipify.org").send().await.ok()?;
        response
            .text()
            .await
            .ok()?
            .trim()
            .parse::<IpAddr>()
            .ok()
            .map(|_| ())
    };
    let empty = async {
        let response = client
            .get("https://www.gstatic.com/generate_204")
            .send()
            .await
            .ok()?;
        (response.status() == 204).then_some(())
    };
    tokio::select! {
        Some(())=ip=>Ok(()),
        Some(())=empty=>Ok(()),
        else=>Err(TUNNEL_ERROR.into())
    }
}

#[tauri::command]
async fn current_ip(state: State<'_, Session>) -> Result<String, String> {
    let connected = state.connection.lock().await.active.is_some();
    let ip = ip_client(connected.then_some(PROXY_PORT))?
        .get("https://api64.ipify.org")
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|_| "Не удалось определить IP")?
        .text()
        .await
        .map_err(|_| "Ошибка получения IP")?;
    ip.trim()
        .parse::<IpAddr>()
        .map(|ip| ip.to_string())
        .map_err(|_| "Неизвестный IP".into())
}

#[tauri::command]
fn set_autostart(enabled: bool, minimized: bool) -> Result<(), String> {
    system_proxy::set_autostart(enabled, minimized)
}

#[tauri::command]
async fn elevate(app: AppHandle, state: State<'_, Session>) -> Result<(), String> {
    if state.connection.lock().await.active.is_some() {
        return Err("Сначала отключите соединение".into());
    }
    system_proxy::restart_elevated()?;
    app.exit(0);
    Ok(())
}

fn main() {
    #[cfg(windows)]
    if lifecycle::run_helper() {
        return;
    }
    let _instance = match instance::acquire() {
        Ok(guard) => guard,
        Err(e) => {
            eprintln!("{e}");
            return;
        }
    };
    #[cfg(windows)]
    {
        lifecycle::install_handlers();
        if let Err(e) = lifecycle::reap_orphans() {
            eprintln!("Не удалось очистить процессы RestVPN: {e}");
        }
    }
    if let Err(e) = system_proxy::recover_proxy(PROXY_PORT) {
        eprintln!("{e}");
    }
    tauri::Builder::default()
        .manage(Session::default())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .setup(|app| {
            #[cfg(windows)]
            if let Some(window) = app.get_webview_window("main") {
                let _ = window_vibrancy::apply_acrylic(&window, Some((16, 11, 27, 165)))
                    .or_else(|_| window_vibrancy::apply_mica(&window, Some(true)));
            }
            let data = app.path().app_local_data_dir()?;
            let path = data.join("servers.dat");
            app.manage(Library::open(path));
            tray::install(app)?;
            let exe = executable(app.handle())?;
            if exe.is_file() {
                tauri::async_runtime::spawn(rules::schedule(
                    app.handle().clone(),
                    exe,
                    data.join("run"),
                ));
            }
            tauri::async_runtime::spawn(watchdog::monitor(app.handle().clone()));
            tauri::async_runtime::spawn(library::schedule(app.handle().clone()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            environment,
            apps::running_apps,
            connect,
            disconnect,
            probe,
            current_ip,
            elevate,
            set_autostart,
            tray::sync_tray,
            tray::show_main,
            library::catalog,
            library::import_servers,
            library::refresh_subscription,
            provider::open_provider_link,
            library::remove_item
        ])
        .build(tauri::generate_context!())
        .expect("Не удалось запустить RestVPN")
        .run(|app, event| {
            if matches!(
                event,
                tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit
            ) {
                tauri::async_runtime::block_on(async {
                    let session = app.state::<Session>();
                    if let Err(e) = session.stop(true).await {
                        eprintln!("{e}");
                    };
                });
                if let Err(e) = system_proxy::recover_proxy(PROXY_PORT) {
                    eprintln!("{e}");
                }
            }
        });
}
