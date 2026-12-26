//! The webview owns the selected server, auto-select and routing preferences.
//! Tray and dashboard therefore dispatch exactly the same connection action.
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    App, AppHandle, Emitter, Manager, State, Wry,
};

pub struct PowerItem(MenuItem<Wry>);

#[tauri::command]
pub fn sync_tray(item: State<'_, PowerItem>, active: bool, busy: bool) -> tauri::Result<()> {
    item.0.set_text(if active {
        "Отключить"
    } else {
        "Подключить"
    })?;
    item.0.set_enabled(!busy)
}

#[tauri::command]
pub fn show_main(app: AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("main") {
        window.show()?;
        window.unminimize()?;
        window.set_focus()?;
    }
    Ok(())
}

pub fn install(app: &App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Открыть RestVPN", true, None::<&str>)?;
    let power = MenuItem::with_id(app, "power", "Подключить", false, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &power, &separator, &quit])?;
    let icon = app.default_window_icon().expect("RestVPN icon").clone();
    app.manage(PowerItem(power));
    TrayIconBuilder::with_id("restvpn")
        .icon(icon.clone())
        .tooltip("RestVPN")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => {
                let _ = show_main(app.clone());
            }
            "power" => {
                let _ = app.emit("tray-toggle", ());
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                let _ = show_main(tray.app_handle().clone());
            }
        })
        .build(app)?;
    if let Some(window) = app.get_webview_window("main") {
        window.set_icon(icon)?;
        if !std::env::args_os().any(|arg| arg == "--minimized") {
            window.show()?;
        }
    }
    Ok(())
}
