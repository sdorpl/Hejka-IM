//! Hejka IM – aplikacja (Tauri 2). Wejście wspólne dla komputerów i Androida.

mod addons;
mod archive;
mod auto;
mod commands;
pub mod model;
pub mod net;
mod rooms;
mod services;
pub mod state;
mod tray;

use std::path::PathBuf;

use hejka_core::DataDir;
use tauri::{DragDropEvent, Manager, PhysicalPosition, PhysicalSize, WindowEvent};

use state::AppState;

/// Zmienna środowiska wskazująca katalog danych – do testów (nigdy dane użytkownika).
pub const DATA_DIR_ENV: &str = "HEJKA_DATA_DIR";

/// Katalog danych: `HEJKA_DATA_DIR` (ścieżka bezwzględna) albo katalog danych systemu.
fn data_dir_path(app: &tauri::App) -> Result<PathBuf, String> {
    if let Some(dir) = std::env::var_os(DATA_DIR_ENV).filter(|d| !d.is_empty()) {
        let dir = PathBuf::from(dir);
        if !dir.is_absolute() {
            return Err(format!("{DATA_DIR_ENV} musi być ścieżką bezwzględną"));
        }
        return Ok(dir);
    }
    #[cfg(desktop)]
    let dir = app.path().data_dir().map(|d| d.join("hejka-im"));
    #[cfg(mobile)]
    let dir = app.path().app_data_dir();
    dir.map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let path = data_dir_path(app)?;
            let data = DataDir::open(&path).map_err(|e| e.to_string())?;
            let addons = addons::Addons::new(hejka_theme::Library::new(data.path("addons")));
            let state = AppState::load(data);
            app.manage(addons);
            app.manage(auto::Idle::default());
            let geometry = state.settings().main_window;
            app.manage(state);
            app.manage(net::Net::default());
            app.manage(services::Services::default());

            if let Some(win) = app.get_webview_window("main") {
                #[cfg(desktop)]
                {
                    let scale = win.scale_factor().unwrap_or(1.0);
                    let size = PhysicalSize::new(
                        (f64::from(geometry.width) * scale).round() as u32,
                        (f64::from(geometry.height) * scale).round() as u32,
                    );
                    let _ = win.set_size(size);
                    if let (Some(x), Some(y)) = (geometry.x, geometry.y) {
                        let _ = win.set_position(PhysicalPosition::new(x, y));
                    }
                }
                let _ = win.show();
            }
            tray::create(app.handle());
            net::connect_on_start(app.handle());
            auto::start(app.handle());
            // Paczka dodatku podana przy uruchomieniu (np. otwarcie pliku .hjk).
            for arg in std::env::args_os().skip(1) {
                let path = PathBuf::from(arg);
                if addons::is_package_path(&path) {
                    // Okno instalatora – po starcie pętli zdarzeń (utworzone w `setup` zostaje puste).
                    let app = app.handle().clone();
                    tauri::async_runtime::spawn(async move {
                        addons::open_package_file(&app, &path);
                    });
                    break;
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main"
                && let WindowEvent::CloseRequested { api, .. } = event
            {
                remember_main_window(window);
                // Z zasobnikiem (gdy tak ustawiono) – okno chowa się, program działa dalej.
                if tray::hide_on_close(window.app_handle()) {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
            // Zamknięcie okna rozmów zamyka wszystkie zakładki (jak we wzorze).
            if window.label() == "chat" && matches!(event, WindowEvent::Destroyed) {
                net::close_all_chats(window.app_handle());
            }
            // Paczka dodatku upuszczona na okno – instalator.
            if let WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) = event
                && let Some(path) = paths.iter().find(|p| addons::is_package_path(p))
            {
                addons::open_package_file(window.app_handle(), path);
            }
            if window.label() == "addon-install" && matches!(event, WindowEvent::Destroyed) {
                addons::cancel_pending(window.app_handle());
            }
            if window.label() == "console" && matches!(event, WindowEvent::Destroyed) {
                net::set_console(window.app_handle(), false);
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::settings_get,
            commands::settings_update,
            commands::accounts_list,
            commands::account_add,
            commands::account_update,
            commands::account_move,
            commands::account_remove,
            commands::account_connect,
            commands::notices_take,
            net::roster_view,
            net::overview,
            net::presence_set,
            net::contact_add,
            net::contact_update,
            net::contact_remove,
            net::contact_request_auth,
            net::auth_answer,
            net::group_add,
            net::group_collapse,
            net::group_rename,
            net::group_remove,
            net::group_message,
            net::chat_open,
            net::chat_list,
            net::chat_send,
            net::chat_typing,
            net::chat_read,
            net::chat_close,
            net::open_settings,
            net::open_console,
            net::open_vcard,
            net::blocked_list,
            net::blocked_set,
            net::open_blocked,
            rooms::open_room_join,
            rooms::room_join_target,
            rooms::open_room_create,
            rooms::open_room_config,
            rooms::room_config_target,
            rooms::room_defaults,
            rooms::room_join,
            rooms::room_create,
            rooms::room_subject,
            rooms::room_rejoin,
            rooms::room_config_request,
            rooms::room_config_submit,
            rooms::room_affiliation_set,
            rooms::room_destroy,
            rooms::room_invite,
            net::vcard_target,
            net::vcard_request,
            net::vcard_publish,
            net::console_send,
            archive::archive_peers,
            archive::archive_days,
            archive::archive_day,
            archive::archive_search,
            archive::archive_delete,
            archive::open_archive,
            archive::archive_take_target,
            addons::addon_open_bytes,
            addons::addon_pending,
            addons::addon_cancel,
            addons::addon_install,
            addons::addon_list,
            addons::addon_remove,
            addons::skin_style,
            addons::emoticons_view,
            addons::sounds_view,
            addons::sound_test,
            addons::open_addons,
            auto::activity,
            services::proxy_status,
            services::proxy_password_set,
            services::cert_pending,
            services::cert_answer,
            services::account_password_change,
            services::service_query,
            services::service_submit,
            services::contact_query,
            services::open_service,
            services::service_target,
            services::online_accounts,
            services::contacts_find,
            services::contact_tip,
            services::popup_view,
            services::popup_open,
            services::open_url,
            services::web_engines,
            services::web_search,
            services::notes_list,
            services::notes_save,
            tray::app_quit,
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        eprintln!("Hejka IM: nie udało się uruchomić aplikacji: {e}");
        std::process::exit(1);
    }
}

/// Zapisuje rozmiar (w pikselach CSS) i położenie okna listy przed zamknięciem.
pub(crate) fn remember_main_window(window: &tauri::Window) {
    #[cfg(desktop)]
    {
        let (Ok(size), Ok(pos), Ok(scale)) = (
            window.inner_size(),
            window.outer_position(),
            window.scale_factor(),
        ) else {
            return;
        };
        let logical = size.to_logical::<f64>(scale);
        let state = window.state::<AppState>();
        if let Err(e) = state.save_main_window(
            logical.width.round() as u32,
            logical.height.round() as u32,
            pos.x,
            pos.y,
        ) {
            eprintln!("Hejka IM: nie zapisano położenia okna: {e}");
        }
    }
    #[cfg(mobile)]
    let _ = window;
}
