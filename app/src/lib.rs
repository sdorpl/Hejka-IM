//! Hejka IM – aplikacja (Tauri 2). Wejście wspólne dla komputerów i Androida.

#[macro_use]
extern crate hejka_core;

mod account_windows;
mod addons;
#[cfg(any(target_os = "android", test))]
mod android_texts;
mod archive;
mod archive_writer;
mod auto;
mod batch;
#[cfg(target_os = "linux")]
mod blur;
mod bookmarks;
mod calls;
mod chat_state;
mod commands;
mod devices;
mod emoji;
mod files;
mod filetype;
mod gifs;
mod group_calls;
mod i18n;
mod impexp;
#[cfg(target_os = "linux")]
mod layer_shell;
mod links;
mod location;
#[cfg(target_os = "linux")]
mod media;
mod mic;
pub mod model;
pub mod net;
mod news;
mod omemo;
mod pinned;
mod platform;
mod plugins;
mod prompts;
mod protocols;
mod push;
mod recent;
mod register;
mod room_list;
mod rooms;
mod services;
mod share;
mod skin_icons;
mod splash;
pub mod state;
mod stickers;
#[cfg(desktop)]
mod sysnotify;
mod system_colors;
mod tray;
mod userfile;

use std::path::PathBuf;

use hejka_core::DataDir;
use tauri::{DragDropEvent, Manager, WindowEvent};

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

/// Okno (na Androidzie – widok) zamknięte: sprzątanie po nim.
pub(crate) fn window_closed(app: &tauri::AppHandle, label: &str) {
    match label {
        // Zamknięcie okna rozmów zamyka wszystkie zakładki (jak we wzorze).
        "chat" => {
            devices::photo_stop(app);
            net::chat_window_closed(app);
        }
        "addon-install" => addons::cancel_pending(app),
        "console" => net::set_console(app, false),
        "transfers" => files::transfers_closed(app),
        "call" => calls::window_closed(app),
        group_calls::WINDOW => group_calls::window_closed(app),
        location::WINDOW => location::window_closed(app),
        "plugin-dialog" => protocols::dialog_window_closed(app),
        l if protocols::is_view_window(l) => protocols::view_window_closed(app, l),
        prompts::OFFERS | prompts::INVITATION | prompts::AUTH => prompts::window_closed(app, label),
        // Próby kamery i mikrofonu kończą się z oknem ustawień.
        "settings" => devices::stop(app),
        // Podgląd kolorystyki bez OK/Zastosuj – okna wracają do zapisanej.
        "appearance" => addons::preview_closed(app),
        _ => {}
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    platform::init_process();
    #[cfg_attr(mobile, allow(unused_mut))]
    let mut builder = tauri::Builder::default();
    // Jeden program na katalog danych: drugie uruchomienie przekazuje argumenty (adres xmpp:, paczka)
    // pierwszemu oknu. Z osobnym katalogiem danych (`HEJKA_DATA_DIR`, testy) – osobny program.
    // Uruchomienie bez argumentów (ikona programu, AppImage) pokazuje okno listy – także schowane
    // do zasobnika; inaczej program „nie startuje”, bo działa w tle bez widocznego okna.
    #[cfg(desktop)]
    if std::env::var_os(DATA_DIR_ENV).is_none_or(|d| d.is_empty()) {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, argv, cwd| {
            let args: Vec<std::ffi::OsString> = argv.into_iter().skip(1).map(Into::into).collect();
            if args.is_empty() {
                tray::show(app);
            }
            links::handle_args(app, args, std::path::Path::new(&cwd));
        }));
    }
    #[cfg(target_os = "android")]
    {
        builder = builder.plugin(platform::connection_plugin());
    }
    // Linux: klatki obrazu rozmowy wideo (GStreamer) dla okna rozmowy – `hejkaframe://localhost/…`.
    #[cfg(target_os = "linux")]
    {
        builder = builder.register_uri_scheme_protocol(calls::FRAME_SCHEME, |ctx, req| {
            calls::frame_response(ctx.app_handle(), ctx.webview_label(), req.uri().path())
        });
    }
    let result = builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let path = data_dir_path(app)?;
            let data = DataDir::open(&path).map_err(|e| e.to_string())?;
            let addons = addons::Addons::new(hejka_theme::Library::new(data.path("addons")));
            // Tryb awaryjny: `--bez-wtyczek` albo przerwane poprzednie uruchomienie wtyczek.
            let safe_arg = std::env::args_os().any(|a| a == plugins::SAFE_MODE_ARG);
            app.manage(plugins::Plugins::load(
                addons.lib.clone(),
                data.path("plugins.json"),
                data.path("plugins-start.json"),
                safe_arg,
            ));
            let state = AppState::load(data);
            i18n::init(&state.settings().language);
            app.manage(addons);
            app.manage(system_colors::State::default());
            system_colors::refresh(app.handle());
            app.manage(auto::Idle::default());
            app.manage(state);
            app.manage(net::Net::default());
            app.manage(omemo::Omemo::default());
            app.manage(push::Push::default());
            app.manage(services::Services::default());
            app.manage(protocols::Dialogs::default());
            app.manage(protocols::Views::default());
            app.manage(account_windows::AccountWindows::default());
            app.manage(register::Registrations::default());
            app.manage(calls::Calls::default());
            app.manage(group_calls::GroupCalls::default());
            app.manage(prompts::Prompts::default());
            app.manage(devices::DeviceTests::default());
            app.manage(share::Shares::default());
            app.manage(news::News::default());
            news::start(app.handle());
            app.manage(links::Links::default());
            app.manage(location::Locations::default());
            app.manage(platform::Views::default());
            platform::ask_notifications(app.handle());
            platform::init_dns();
            platform::android_texts(app.handle());
            push::init(app.handle());
            app.manage(impexp::Tasks::default());
            app.manage(files::Files::default());
            app.manage(emoji::Emoji::default());
            app.manage(stickers::Stickers::default());
            app.manage(gifs::Gifs::default());
            files::clean_temp(app.handle());

            // Okno główne z konfiguracji (`create: false`) – tworzone tutaj, żeby w teście okna mogło
            // dostać znacznik trybu telefonu (`platform::test_phone`) przed skryptami strony.
            let main_conf = app
                .config()
                .app
                .windows
                .iter()
                .find(|w| w.label == "main")
                .cloned()
                .ok_or("brak okna „main” w konfiguracji")?;
            let main = tauri::WebviewWindowBuilder::from_config(app.handle(), &main_conf)?;
            let main = i18n::with_language(main);
            #[cfg(desktop)]
            let main = if platform::test_phone() {
                main.initialization_script(platform::TEST_PHONE_SCRIPT)
            } else {
                main
            };
            let main = main.build()?;
            // Pomiar położenia przy stałej zgodzie dla wtyczki (`location.rs`) działa w oknie głównym.
            #[cfg(desktop)]
            mic::allow_microphone(&main);
            #[cfg(mobile)]
            let _ = main;

            if let Some(win) = app.get_webview_window("main") {
                #[cfg(desktop)]
                if platform::test_phone() {
                    let (w, h) = platform::TEST_PHONE_SIZE;
                    let _ = win.set_size(tauri::LogicalSize::new(w, h));
                    platform::sync_frames_keep(app.handle(), false);
                } else {
                    use tauri::{PhysicalPosition, PhysicalSize};
                    let geometry = app.state::<AppState>().settings().main_window;
                    let scale = win.scale_factor().unwrap_or(1.0);
                    // Pierwsze uruchomienie (bez zapisanego położenia): rozmiar wzoru razy skala okien
                    // w granicach ekranu; zapisany rozmiar użytkownika – bez zmian.
                    let (w, h) = (f64::from(geometry.width), f64::from(geometry.height));
                    let (w, h) = if geometry.x.is_none() {
                        platform::opening_size(
                            (w, h),
                            (
                                f64::from(hejka_core::settings::MAIN_WIDTH.0),
                                f64::from(hejka_core::settings::MAIN_HEIGHT.0),
                            ),
                            platform::window_scale(),
                            platform::screen_size(app.handle()),
                        )
                    } else {
                        (w, h)
                    };
                    let size =
                        PhysicalSize::new((w * scale).round() as u32, (h * scale).round() as u32);
                    let _ = win.set_size(size);
                    if let (Some(x), Some(y)) = (geometry.x, geometry.y) {
                        let _ = win.set_position(PhysicalPosition::new(x, y));
                    }
                    // Własna ramka skórki: bez ramki systemu, okno większe o pasek tytułu i cień
                    // (zapisane położenie to położenie widocznej ramki – okno przesuwa się o cień).
                    platform::sync_frames_keep(app.handle(), geometry.x.is_some());
                    // Linux podaje rozmiar sprzed `set_size`, dopóki okna nie widać, więc ramka doliczyłaby się
                    // do rozmiaru z konfiguracji – jeszcze raz rozmiar treści z ramką.
                    let (ew, eh) = platform::frame_extra();
                    let _ = win.set_size(PhysicalSize::new(
                        ((w + ew) * scale).round() as u32,
                        ((h + eh) * scale).round() as u32,
                    ));
                }
                #[cfg(mobile)]
                platform::sync_frames(app.handle());
                platform::apply_fluent(&win, platform::current_fluent(app.handle()));
                #[cfg(target_os = "linux")]
                platform::watch_window(app.handle(), &win);
                let _ = win.show();
            }
            splash::open_on_start(app.handle());
            recent::init(app.handle());
            skin_icons::refresh(app.handle());
            tray::create(app.handle());
            net::connect_on_start(app.handle());
            auto::start(app.handle());
            // Paczka dodatku albo adres xmpp: podane przy uruchomieniu (otwarcie pliku, odnośnik).
            let cwd = std::env::current_dir().unwrap_or_default();
            links::handle_args(app.handle(), std::env::args_os().skip(1), &cwd);
            // Adresy xmpp: z systemu na Androidzie (intencja). Na komputerach schemat nie jest
            // w konfiguracji wtyczki – adres przychodzi jako argument (pierwszego albo drugiego
            // uruchomienia) i obsługuje go `links::handle_args`, więc nie jest otwierany dwa razy.
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                let handle = app.handle().clone();
                app.deep_link().on_open_url(move |event| {
                    for url in event.urls() {
                        links::open_or_wait(&handle, url.as_str());
                    }
                });
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main"
                && let WindowEvent::CloseRequested { api, .. } = event
            {
                remember_main_window(window);
                recent::save(window.app_handle());
                // Z zasobnikiem (gdy tak ustawiono) – okno chowa się, program działa dalej.
                if tray::hide_on_close(window.app_handle()) {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    window.state::<net::Net>().close_archive();
                }
            }
            // Inne okna: rozmiar i położenie do następnego otwarcia.
            #[cfg(desktop)]
            if window.label() != "main" && matches!(event, WindowEvent::CloseRequested { .. }) {
                platform::remember_window(window.app_handle(), window);
            }
            // Barwy systemu mogły się zmienić, gdy program był w tle albo razem z motywem.
            if matches!(
                event,
                WindowEvent::Focused(true) | WindowEvent::ThemeChanged(_)
            ) {
                system_colors::refresh(window.app_handle());
            }
            // Zmiana motywu systemu – zabarwienie Acrylic na Windows 10 idzie za motywem.
            if matches!(event, WindowEvent::ThemeChanged(_))
                && let Some(w) = window.app_handle().get_webview_window(window.label())
            {
                platform::apply_fluent(&w, platform::current_fluent(window.app_handle()));
            }
            if matches!(event, WindowEvent::Destroyed) {
                window_closed(window.app_handle(), window.label());
            }
            // Paczka dodatku upuszczona na okno – instalator; inne pliki na okno rozmów – wysyłka.
            if let WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) = event {
                if let Some(path) = paths.iter().find(|p| addons::is_package_path(p)) {
                    addons::open_package_file(window.app_handle(), path);
                } else if window.label() == "chat" {
                    files::dropped(window.app_handle(), paths);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            register::account_register_open,
            register::account_register_refresh,
            register::account_register_submit,
            register::account_register_close,
            register::account_register_servers,
            prompts::prompt_show,
            prompts::prompt_close,
            prompts::invitations_list,
            prompts::invitation_done,
            calls::call_start,
            calls::call_accept,
            calls::call_hangup,
            calls::call_ready,
            calls::call_sdp,
            calls::call_candidate,
            calls::call_current,
            calls::call_ring,
            calls::call_native_available,
            calls::call_native_start,
            calls::call_native_offer,
            calls::call_native_remote,
            calls::call_native_candidate,
            calls::call_native_controls,
            group_calls::group_call_start,
            group_calls::group_call_state,
            group_calls::group_call_ready,
            group_calls::group_call_leave,
            group_calls::group_call_link,
            group_calls::group_call_controls,
            devices::media_devices,
            devices::media_test_start,
            devices::media_test_stop,
            devices::camera_photo_start,
            devices::camera_photo_take,
            devices::camera_photo_stop,
            news::news_sources,
            news::news_source_save,
            news::news_source_enable,
            news::news_source_remove,
            news::news_refresh,
            news::open_news_sources,
            i18n::languages,
            commands::settings_get,
            commands::settings_update,
            commands::chat_font_set,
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
            net::group_online_only,
            net::group_rename,
            net::group_remove,
            net::group_message,
            net::chat_open,
            net::chat_list,
            net::chat_heads,
            net::room_state,
            net::contacts_message,
            batch::contacts_batch,
            share::share_pending,
            share::share_deliver,
            share::share_cancel,
            net::channels_get,
            net::chat_send,
            net::chat_suggest,
            net::chat_typing,
            net::chat_attention,
            net::chat_encryption,
            net::chat_encryption_open,
            net::chat_read,
            net::chat_load_previous,
            net::chat_history_older,
            net::chat_history_latest,
            net::chat_archive_older,
            net::chat_quote,
            net::chat_correct,
            net::chat_retract,
            net::chat_react,
            net::chat_poll_vote,
            net::chat_goto_take,
            net::chat_message_at,
            net::chat_close,
            net::chat_window_leave,
            net::open_settings,
            net::open_console,
            net::open_vcard,
            net::blocked_list,
            net::blocked_set,
            net::open_blocked,
            platform::frame_failed,
            files::file_stage,
            files::file_staged_preview,
            files::file_unstage,
            files::file_send,
            files::file_send_plugin,
            files::file_send_images,
            files::file_upload_info,
            files::open_delivery,
            files::delivery_target,
            files::file_download,
            files::transfers_list,
            files::transfers_active,
            files::transfer_remove,
            files::transfer_retry,
            files::audio_preview,
            files::chat_video,
            files::video_preview,
            files::transfers_clear_done,
            files::transfer_open,
            files::transfer_reveal,
            files::incoming_folder_open,
            files::open_transfers,
            omemo::omemo_chat_get,
            omemo::omemo_chat_set,
            omemo::omemo_devices,
            omemo::omemo_trust,
            omemo::open_omemo,
            location::open_location,
            location::location_target,
            location::location_read,
            location::location_share,
            location::location_measured,
            location::plugin_location_forget,
            omemo::omemo_target,
            files::image_preview,
            files::image_thumb,
            files::avatars_map,
            files::avatar_image,
            files::avatar_set,
            files::avatar_remove,
            files::open_profile_avatars,
            files::open_avatar_editor,
            rooms::open_room_join,
            rooms::room_join_target,
            rooms::room_create_target,
            room_list::room_list_info,
            room_list::room_filter_set,
            room_list::chat_servers_get,
            room_list::chat_servers_save,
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
            rooms::room_moderate,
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
            addons::skin_colors_preview,
            addons::emoticons_view,
            addons::sounds_view,
            addons::sound_test,
            addons::open_addons,
            addons::open_plugin_settings,
            addons::skin_preview,
            addons::skin_options_set,
            addons::skin_suggests,
            addons::skin_suggests_apply,
            splash::splash_get,
            splash::splash_ready,
            splash::splash_close,
            addons::open_appearance,
            plugins::plugin_host_start,
            plugins::plugin_report,
            plugins::plugin_action,
            plugins::plugin_filter_reply,
            plugins::plugin_command,
            plugins::plugin_ui,
            plugins::plugin_tab_badges,
            plugins::plugin_contact_badges,
            plugins::plugin_links,
            plugins::plugin_upload_forms,
            plugins::plugin_list,
            plugins::plugin_log,
            plugins::plugin_log_clear,
            plugins::plugin_trace_read,
            plugins::plugin_trace_set,
            plugins::plugin_trace_clear,
            plugins::plugin_console,
            plugins::plugin_restart,
            protocols::protocol_list,
            protocols::protocol_link_open,
            protocols::protocol_room_create,
            protocols::chat_add_contact,
            protocols::protocol_room_answer,
            files::chat_image,
            emoji::emoji_sets,
            emoji::emoji_image,
            stickers::sticker_sets,
            stickers::sticker_file,
            stickers::sticker_send,
            stickers::sticker_favorite,
            gifs::gif_support,
            gifs::gif_search,
            gifs::gif_file,
            gifs::gif_favorite,
            files::chat_media,
            files::chat_media_load,
            files::chat_file_save,
            files::plugin_file_answer,
            files::plugin_file_answer_many,
            plugins::plugin_set_enabled,
            plugins::plugin_news_set,
            plugins::news_fetch,
            plugins::plugin_grant,
            plugins::plugin_settings_set,
            plugins::plugin_fix,
            plugins::plugin_contact_selected,
            plugins::plugin_tab_activated,
            auto::activity,
            services::proxy_status,
            services::proxy_password_set,
            calls::turn_providers,
            calls::turn_secret_set,
            calls::turn_check,
            services::cert_pending,
            services::cert_answer,
            protocols::plugin_dialog,
            protocols::plugin_dialog_reply,
            protocols::plugin_views,
            protocols::plugin_view_event,
            protocols::plugin_view_close,
            account_windows::account_window,
            account_windows::account_delete_answer,
            addons::plugin_view_style,
            addons::plugin_contract_save,
            skin_icons::skin_icons_template,
            services::account_password_change,
            services::service_query,
            services::service_submit,
            services::adhoc_run,
            services::contact_adhoc,
            services::contact_query,
            services::open_service,
            services::service_target,
            services::online_accounts,
            services::contacts_find,
            services::contact_tip,
            services::contact_chat_targets,
            services::popup_view,
            services::popup_open,
            services::open_url,
            services::web_engines,
            services::web_search,
            services::notes_list,
            services::notes_save,
            tray::app_quit,
            pinned::pinned_list,
            pinned::pinned_set,
            pinned::pinned_move,
            pinned::pinned_collapse,
            chat_state::chat_flags,
            chat_state::chat_mute,
            chat_state::chat_archive,
            chat_state::chats_hidden,
            chat_state::chat_hide_line,
            recent::recent_list,
            recent::unread_summary,
            recent::unread_mark_read,
            recent::unread_mark_unread,
            recent::unread_mark_all_read,
            recent::recent_remove,
            recent::recent_clear,
            recent::events_list,
            recent::event_mark_read,
            recent::notice_add,
            recent::event_remove,
            recent::event_open,
            recent::closed_tabs_list,
            recent::recent_open,
            platform::view_closed,
            platform::views_reset,
            platform::back_state,
            platform::system_bars,
            platform::app_visible,
            platform::background_status,
            platform::background_request,
            net::account_presence_set,
            services::account_unregister,
            links::uri_open,
            links::chat_prefill_take,
            links::associations,
            links::associations_set,
            impexp::open_impexp,
            impexp::impexp_network,
            impexp::impexp_network_run,
            impexp::impexp_import_bytes,
            impexp::impexp_copy,
            impexp::impexp_cleanup,
            impexp::impexp_export,
            impexp::tasks_view,
            impexp::tasks_run,
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        platform::fatal_error(&tr!(
            "nie udało się uruchomić aplikacji: {error}",
            error = e
        ));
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
        // Rozmiar treści – bez własnej ramki (przy starcie okno znów rośnie o ramkę).
        let (ew, eh) = crate::platform::frame_extra();
        // Położenie widocznej ramki – bez marginesu cienia (przy starcie okno znów się o niego przesuwa).
        let sh = (f64::from(crate::platform::frame_shadow()) * scale).round() as i32;
        let state = window.state::<AppState>();
        if let Err(e) = state.save_main_window(
            (logical.width - ew).max(1.0).round() as u32,
            (logical.height - eh).max(1.0).round() as u32,
            pos.x + sh,
            pos.y + sh,
        ) {
            eprintln!("Hejka IM: nie zapisano położenia okna: {e}");
        }
    }
    #[cfg(mobile)]
    let _ = window;
}
