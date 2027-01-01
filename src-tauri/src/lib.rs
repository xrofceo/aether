pub mod commands;
pub mod elevation;
pub mod sidecar;
pub mod sysproxy;
pub mod system_features;
pub mod tray;
pub mod updater;

use commands::RuntimeTracker;
use sidecar::SidecarManager;
use sysproxy::SysProxyManager;
use tauri::{Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_deep_link::DeepLinkExt;

const DEEP_LINK_EVENT: &str = "aether://deep-link";
const DEEP_LINK_SCHEMES: &[&str] = &[
    "aether://",
    "throne://",
    "vless://",
    "vmess://",
    "trojan://",
    "ss://",
    "hysteria2://",
    "hy2://",
    "tuic://",
    "wg://",
];

fn extract_deep_link(args: &[String]) -> Option<String> {
    args.iter().skip(1).find_map(|arg| {
        let lower = arg.to_ascii_lowercase();
        if DEEP_LINK_SCHEMES.iter().any(|scheme| lower.starts_with(scheme)) {
            Some(arg.clone())
        } else {
            None
        }
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    sysproxy::install_panic_cleanup_hook();

    let is_elevated_relaunch = std::env::args().any(|a| a == "--elevated-relaunch");
    if is_elevated_relaunch {
        // Wait briefly for the previous non-elevated instance to release the single-instance
        // lock and shut down the Headless Throne sidecar cleanly.
        std::thread::sleep(std::time::Duration::from_millis(1200));
    }

    let mut builder = tauri::Builder::default();

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if !is_elevated_relaunch {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if let Some(uri) = extract_deep_link(&argv) {
                let _ = app.emit(DEEP_LINK_EVENT, uri);
            }
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }));
    }

    let app = builder
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_shell::init())
        .manage(SidecarManager::new())
        .manage(SysProxyManager::new())
        .manage(RuntimeTracker::new())
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                if let Some(webview) = window.app_handle().get_webview_window(window.label()) {
                    tray::handle_window_close(&webview);
                }
            }
        })
        .setup(|app| {
            tray::init_tray(app.handle())?;

            let dl_handle = app.handle().clone();
            app.deep_link().on_open_url(move |event| {
                for url in event.urls() {
                    let _ = dl_handle.emit(DEEP_LINK_EVENT, url.to_string());
                }
                if let Some(window) = dl_handle.get_webview_window("main") {
                    let _ = window.unminimize();
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            });

            if !system_features::should_start_minimized() {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                }
            }

            // Detect OS sleep/resume transitions and listen for global hotkeys.
            system_features::spawn_sleep_resume_detector(app.handle().clone());
            system_features::spawn_global_hotkeys(app.handle().clone());

            // Start Headless Throne sidecar and streaming tasks off the main thread.
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let sidecar = app_handle.state::<SidecarManager>().inner().clone();
                match sidecar.start(&app_handle).await {
                    Ok(status) => {
                        let _ = app_handle.emit(commands::EVENT_CORE_STATUS, &status);
                        if let Some(tracker) = app_handle.try_state::<RuntimeTracker>() {
                            commands::spawn_streams(app_handle.clone(), sidecar, &tracker);
                        }
                    }
                    Err(_) => {
                        let status = sidecar.status();
                        let _ = app_handle.emit(commands::EVENT_CORE_STATUS, &status);
                    }
                }
            });

            // Quietly check GitHub Releases for a newer version shortly after startup.
            updater::spawn_background_check(app.handle().clone());

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::set_window_mode,
            commands::hide_to_tray,
            commands::get_sidecar_status,
            commands::is_elevated,
            commands::relaunch_as_admin,
            system_features::get_autostart,
            system_features::set_autostart,
            system_features::get_current_wifi_ssid,
            system_features::list_running_apps,
            system_features::check_ip_diagnostics,
            system_features::run_quick_speedtest,
            system_features::fetch_subscription_info,
            system_features::set_window_backdrop,
            tray::update_tray_state,
            commands::throne_get_status,
            commands::throne_connect,
            commands::throne_disconnect,
            commands::throne_set_modes,
            commands::throne_list_groups,
            commands::throne_list_profiles,
            commands::throne_import_profile,
            commands::throne_delete_profile,
            commands::throne_update_subscription,
            commands::throne_add_group,
            commands::throne_delete_group,
            commands::throne_list_route_profiles,
            commands::throne_set_active_route_profile,
            commands::throne_create_route_profile,
            commands::throne_update_route_simple,
            commands::throne_delete_route_profile,
            commands::throne_save_route_rule,
            commands::throne_update_rule_sets,
            commands::throne_update_geo_assets,
            commands::throne_start_url_test,
            commands::throne_cancel_url_test,
            commands::throne_get_live_stats,
            commands::throne_list_connections,
            commands::throne_close_connection,
            commands::throne_get_logs,
            commands::throne_clear_logs,
            commands::throne_get_settings,
            commands::throne_update_settings,
            commands::throne_register_warp,
            commands::throne_restart_core,
            commands::throne_export_backup,
            commands::throne_restore_backup,
            updater::check_for_updates,
            updater::download_and_install_update,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Aether Tauri application");

    app.run(|app_handle, event| {
        if matches!(event, RunEvent::Exit | RunEvent::ExitRequested { .. }) {
            if matches!(event, RunEvent::Exit) {
                if let Some(tracker) = app_handle.try_state::<RuntimeTracker>() {
                    tracker.cancel_streams();
                }
                if let Some(sysproxy) = app_handle.try_state::<SysProxyManager>() {
                    let _ = sysproxy.disable();
                } else {
                    sysproxy::emergency_disable_sync();
                }
                if let Some(sidecar) = app_handle.try_state::<SidecarManager>() {
                    let manager = sidecar.inner().clone();
                    tauri::async_runtime::block_on(manager.shutdown());
                }
            }
        }
    });
}
