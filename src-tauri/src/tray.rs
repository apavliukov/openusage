use std::sync::Mutex;
use tauri::image::Image;

use serde::Deserialize;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::path::BaseDirectory;
use tauri::tray::{MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};
use tauri_plugin_store::StoreExt;

use crate::panel::{show_panel, toggle_panel_at_tray_icon};

// Linux top bars are dark by default, so use a white gauge there.
#[cfg(target_os = "linux")]
pub const TRAY_ICON_RESOURCE: &str = "icons/tray-icon-white.png";
#[cfg(not(target_os = "linux"))]
pub const TRAY_ICON_RESOURCE: &str = "icons/tray-icon.png";

const LOG_LEVEL_STORE_KEY: &str = "logLevel";

fn get_stored_log_level(app_handle: &AppHandle) -> log::LevelFilter {
    let store = match app_handle.store("settings.json") {
        Ok(s) => s,
        Err(_) => return log::LevelFilter::Error,
    };
    let value = store.get(LOG_LEVEL_STORE_KEY);
    let level_str = value.and_then(|v| v.as_str().map(|s| s.to_string()));
    match level_str.as_deref() {
        Some("error") => log::LevelFilter::Error,
        Some("warn") => log::LevelFilter::Warn,
        Some("info") => log::LevelFilter::Info,
        Some("debug") => log::LevelFilter::Debug,
        Some("trace") => log::LevelFilter::Trace,
        _ => log::LevelFilter::Error, // Default: least verbose
    }
}

fn set_stored_log_level(app_handle: &AppHandle, level: log::LevelFilter) {
    let level_str = match level {
        log::LevelFilter::Error => "error",
        log::LevelFilter::Warn => "warn",
        log::LevelFilter::Info => "info",
        log::LevelFilter::Debug => "debug",
        log::LevelFilter::Trace => "trace",
        log::LevelFilter::Off => "off",
    };
    log::info!("Log level changing to {:?}", level);
    if let Ok(store) = app_handle.store("settings.json") {
        store.set(LOG_LEVEL_STORE_KEY, serde_json::json!(level_str));
        let _ = store.save();
    }
    log::set_max_level(level);
}

const TRAY_ID: &str = "tray";
const USAGE_ITEM_PREFIX: &str = "usage:";

/// One usage row shown at the top of the tray menu. Click opens that provider.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayUsageItem {
    pub plugin_id: String,
    pub text: String,
}

/// Latest usage rows, so the menu can be rebuilt (e.g. after log level change).
#[derive(Default)]
pub struct TrayUsageState(pub Mutex<Vec<TrayUsageItem>>);

const LOG_LEVELS: [(&str, &str, log::LevelFilter); 5] = [
    ("log_error", "Error", log::LevelFilter::Error),
    ("log_warn", "Warn", log::LevelFilter::Warn),
    ("log_info", "Info", log::LevelFilter::Info),
    ("log_debug", "Debug", log::LevelFilter::Debug),
    ("log_trace", "Trace", log::LevelFilter::Trace),
];

fn build_menu(app_handle: &AppHandle, usage: &[TrayUsageItem]) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app_handle)?;

    // Usage rows first: one click on the tray icon shows all limits.
    for (i, item) in usage.iter().enumerate() {
        let id = format!("{USAGE_ITEM_PREFIX}{}:{i}", item.plugin_id);
        menu.append(&MenuItem::with_id(
            app_handle,
            id,
            &item.text,
            true,
            None::<&str>,
        )?)?;
    }
    if !usage.is_empty() {
        menu.append(&PredefinedMenuItem::separator(app_handle)?)?;
    }

    menu.append(&MenuItem::with_id(
        app_handle,
        "show_stats",
        "Show Stats",
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app_handle,
        "go_to_settings",
        "Go to Settings",
        true,
        None::<&str>,
    )?)?;

    let current_level = get_stored_log_level(app_handle);
    let log_level_submenu = Submenu::new(app_handle, "Debug Level", true)?;
    for (id, label, level) in LOG_LEVELS {
        log_level_submenu.append(&CheckMenuItem::with_id(
            app_handle,
            id,
            label,
            true,
            current_level == level,
            None::<&str>,
        )?)?;
    }
    menu.append(&log_level_submenu)?;

    menu.append(&PredefinedMenuItem::separator(app_handle)?)?;
    menu.append(&MenuItem::with_id(
        app_handle,
        "about",
        "About OpenUsage",
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app_handle,
        "quit",
        "Quit",
        true,
        None::<&str>,
    )?)?;
    Ok(menu)
}

fn rebuild_menu(app_handle: &AppHandle) {
    let usage = app_handle
        .try_state::<TrayUsageState>()
        .map(|state| state.0.lock().map(|v| v.clone()).unwrap_or_default())
        .unwrap_or_default();
    let Some(tray) = app_handle.tray_by_id(TRAY_ID) else {
        log::error!("tray not found; cannot rebuild menu");
        return;
    };
    match build_menu(app_handle, &usage) {
        Ok(menu) => {
            if let Err(e) = tray.set_menu(Some(menu)) {
                log::error!("failed to set tray menu: {e}");
            }
        }
        Err(e) => log::error!("failed to build tray menu: {e}"),
    }
}

/// Called by the frontend whenever usage data changes.
#[tauri::command]
pub fn set_tray_usage_items(app_handle: AppHandle, items: Vec<TrayUsageItem>) {
    if let Some(state) = app_handle.try_state::<TrayUsageState>() {
        if let Ok(mut current) = state.0.lock() {
            *current = items;
        }
    }
    rebuild_menu(&app_handle);
}

/// Extracts the plugin id from a usage row id ("usage:<plugin>:<index>").
fn usage_plugin_id(menu_id: &str) -> Option<&str> {
    let rest = menu_id.strip_prefix(USAGE_ITEM_PREFIX)?;
    rest.rsplit_once(':').map(|(plugin_id, _)| plugin_id)
}

pub fn create(app_handle: &AppHandle) -> tauri::Result<()> {
    let tray_icon_path = app_handle
        .path()
        .resolve(TRAY_ICON_RESOURCE, BaseDirectory::Resource)?;
    let icon = Image::from_path(tray_icon_path)?;

    // Load persisted log level
    log::set_max_level(get_stored_log_level(app_handle));

    app_handle.manage(TrayUsageState::default());
    let menu = build_menu(app_handle, &[])?;

    let tray_builder = TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip("OpenUsage")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app_handle, event| {
            let id = event.id.as_ref();
            log::debug!("tray menu: {}", id);
            if let Some(plugin_id) = usage_plugin_id(id) {
                show_panel(app_handle);
                let _ = app_handle.emit("tray:navigate", plugin_id);
                return;
            }
            match id {
                "show_stats" => {
                    show_panel(app_handle);
                    let _ = app_handle.emit("tray:navigate", "home");
                }
                "go_to_settings" => {
                    show_panel(app_handle);
                    let _ = app_handle.emit("tray:navigate", "settings");
                }
                "about" => {
                    show_panel(app_handle);
                    let _ = app_handle.emit("tray:show-about", ());
                }
                "quit" => {
                    log::info!("quit requested via tray");
                    app_handle.exit(0);
                }
                _ => {
                    if let Some((_, _, level)) = LOG_LEVELS.iter().find(|(lid, _, _)| *lid == id) {
                        set_stored_log_level(app_handle, *level);
                        // Rebuild so only the selected level is checked.
                        rebuild_menu(app_handle);
                    }
                }
            }
        })
        .on_tray_icon_event(|tray, event| {
            let app_handle = tray.app_handle();

            if let TrayIconEvent::Click {
                button_state,
                position,
                rect,
                ..
            } = event
            {
                if button_state == MouseButtonState::Up {
                    log::debug!(
                        "tray click event: position={:?} rect_position={:?} rect_size={:?}",
                        position,
                        rect.position,
                        rect.size
                    );
                    // toggle_panel shows/hides and positions under the tray icon.
                    // Note: on some Linux desktops without AppIndicator click
                    // support, left-click does not emit this event; use the
                    // "Show Stats" menu item or global shortcut.
                    toggle_panel_at_tray_icon(
                        app_handle,
                        position,
                        rect.position.into(),
                        rect.size.into(),
                    );
                }
            }
        });

    #[cfg(target_os = "macos")]
    let tray_builder = tray_builder.icon_as_template(true);

    tray_builder.build(app_handle)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::usage_plugin_id;

    #[test]
    fn parses_usage_menu_ids() {
        assert_eq!(usage_plugin_id("usage:claude:0"), Some("claude"));
        assert_eq!(
            usage_plugin_id("usage:jetbrains-ai-assistant:12"),
            Some("jetbrains-ai-assistant")
        );
        assert_eq!(usage_plugin_id("show_stats"), None);
    }
}
