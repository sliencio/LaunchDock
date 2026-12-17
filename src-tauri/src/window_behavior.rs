use std::sync::Mutex;
use tauri::{Manager, State, Window, WindowEvent};

#[derive(Default)]
pub struct CloseBehavior(Mutex<Option<TrayLabels>>);

#[derive(Clone)]
struct TrayLabels {
    #[cfg(target_os = "windows")]
    open: String,
    #[cfg(target_os = "windows")]
    quit: String,
}

#[tauri::command]
pub fn set_close_behavior(
    state: State<'_, CloseBehavior>,
    minimize: bool,
    open_label: String,
    quit_label: String,
) -> Result<(), String> {
    #[cfg(not(target_os = "windows"))]
    let _ = (open_label, quit_label);

    let mut behavior = state.0.lock().map_err(|_| "无法更新关闭行为")?;
    *behavior = minimize.then(|| TrayLabels {
        #[cfg(target_os = "windows")]
        open: open_label,
        #[cfg(target_os = "windows")]
        quit: quit_label,
    });
    Ok(())
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    if window.label() != "main" {
        return;
    }

    let state = window.state::<CloseBehavior>();
    let labels = state.0.lock().ok().and_then(|behavior| behavior.clone());
    let Some(labels) = labels else {
        return;
    };

    #[cfg(target_os = "windows")]
    if windows_tray::park(window, labels).is_ok() {
        api.prevent_close();
        return;
    }
    #[cfg(not(target_os = "windows"))]
    let _ = labels;

    if window.minimize().is_ok() {
        api.prevent_close();
    }
}

#[cfg(target_os = "windows")]
mod windows_tray {
    use super::TrayLabels;
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use tauri::{AppHandle, Manager, Window};

    const TRAY_ID: &str = "launchdock-tray";

    pub(super) fn park(window: &Window, labels: TrayLabels) -> tauri::Result<()> {
        let app = window.app_handle();
        let open = MenuItem::with_id(app, "open", labels.open, true, None::<&str>)?;
        let quit = MenuItem::with_id(app, "quit", labels.quit, true, None::<&str>)?;
        let menu = Menu::with_items(app, &[&open, &quit])?;

        let tray = if let Some(tray) = app.tray_by_id(TRAY_ID) {
            tray.set_menu(Some(menu))?;
            tray
        } else {
            let mut builder = TrayIconBuilder::with_id(TRAY_ID)
                .menu(&menu)
                .tooltip("LaunchDock")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => restore(app),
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
                        restore(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                builder = builder.icon(icon.clone());
            }
            builder.build(app)?
        };

        tray.set_visible(true)?;
        if let Err(error) = window.hide() {
            let _ = tray.set_visible(false);
            return Err(error);
        }
        Ok(())
    }

    fn restore(app: &AppHandle) {
        if let Some(window) = app.get_webview_window("main") {
            if window.show().is_ok() {
                let _ = window.unminimize();
                let _ = window.set_focus();
                if let Some(tray) = app.tray_by_id(TRAY_ID) {
                    let _ = tray.set_visible(false);
                }
            }
        }
    }
}