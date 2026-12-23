//! Komendy Tauri wywoływane z okna. Argumenty pochodzą z WebView, więc są danymi obcymi:
//! deserializacja odrzuca nieznane pola, a walidacja jest w [`AppState`] i `hejka-core`.

use hejka_core::account::AccountDraft;
use hejka_core::account::AccountId;
use hejka_core::settings::Settings;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::net;
use crate::state::{APP_INFO, AccountView, AppInfo, AppState, SettingsPatch};

#[tauri::command]
pub fn app_info() -> AppInfo {
    APP_INFO
}

#[tauri::command]
pub fn settings_get(state: State<'_, AppState>) -> Settings {
    state.settings()
}

#[tauri::command]
pub fn settings_update(app: AppHandle, patch: SettingsPatch) -> Result<Settings, String> {
    crate::addons::check_patch(&app.state::<crate::addons::Addons>(), &patch)?;
    let skin = patch.skin.is_some() || patch.appearance.is_some();
    let chat = patch.chat.is_some();
    let gateway_before = app.state::<AppState>().settings().network.push_gateway;
    let notify = patch.notify.is_some();
    let touch_before = app.state::<AppState>().settings().touch;
    let tune_before = app.state::<AppState>().settings().statuses.publish_tune;
    let favorites = patch
        .favorite_rooms
        .is_some()
        .then(|| app.state::<AppState>().settings().favorite_rooms);
    let appearance = patch.appearance.is_some();
    let mut settings = app.state::<AppState>().update_settings(patch)?;
    // Zapisany wygląd zastępuje podgląd kolorystyki z okna „Dostosuj wygląd”.
    if appearance {
        app.state::<crate::addons::Addons>().clear_preview();
    }
    if let Some(old) = favorites {
        settings = crate::bookmarks::favorites_edited(&app, &old)?;
    }
    if chat {
        net::apply_extras(&app);
    }
    if settings.network.push_gateway != gateway_before {
        crate::push::apply(&app);
    }
    if chat || notify {
        crate::recent::settings_changed(&app);
    }
    if settings.statuses.publish_tune != tune_before {
        crate::plugins::tune_setting_changed(&app, settings.statuses.publish_tune);
    }
    let _ = app.emit("settings-changed", ());
    // Interfejs telefonu (klasy na <html>) idzie razem ze skórką (`skin_style`); sama czcionka rozmowy –
    // bez przebudowy okien.
    let t = settings.touch;
    let touch = (t.modern, t.swipes, t.bottom_bar)
        != (
            touch_before.modern,
            touch_before.swipes,
            touch_before.bottom_bar,
        );
    if skin || touch {
        crate::platform::apply_appearance(&app);
        crate::platform::sync_frames(&app);
        crate::addons::skin_changed(&app);
    }
    Ok(settings)
}

/// Wielkość czcionki wiadomości w rozmowie na telefonie (szczypanie, etap 13 D): procent przycięty do
/// zakresu 80–160 % (`sanitize`). Bez zdarzenia „skin-changed” – okna rozmów zmieniają czcionkę same.
#[tauri::command]
pub fn chat_font_set(app: AppHandle, percent: u32) -> Result<u32, String> {
    let state = app.state::<AppState>();
    let mut touch = state.settings().touch;
    touch.chat_font = percent;
    let s = state.update_settings(SettingsPatch {
        touch: Some(touch),
        ..SettingsPatch::default()
    })?;
    let _ = app.emit("chat-font-changed", s.touch.chat_font);
    Ok(s.touch.chat_font)
}

#[tauri::command]
pub fn accounts_list(state: State<'_, AppState>) -> Vec<AccountView> {
    state.accounts()
}

#[tauri::command]
pub fn account_add(app: AppHandle, account: AccountDraft, password: String) -> Result<u32, String> {
    let account = crate::protocols::prepare_draft(&app, account)?;
    app.state::<AppState>().add_account(account, password)
}

/// Zmiana konta. Połączone konto jest rozłączane – nowe dane obowiązują od kolejnego połączenia.
#[tauri::command]
pub fn account_update(
    app: AppHandle,
    id: u32,
    account: AccountDraft,
    password: Option<String>,
) -> Result<(), String> {
    let account = crate::protocols::prepare_draft(&app, account)?;
    app.state::<AppState>()
        .update_account(id, account, password)?;
    net::disconnect(&app, AccountId(id));
    // Inne konto albo serwer – zapamiętana lista kontaktów nieaktualna.
    let _ = std::fs::remove_file(net::roster_cache_path(
        &app.state::<AppState>(),
        AccountId(id),
    ));
    crate::protocols::remove_account_store(&app, id);
    let _ = app.emit("accounts-changed", ());
    Ok(())
}

#[tauri::command]
pub fn account_move(app: AppHandle, id: u32, up: bool) -> Result<bool, String> {
    let moved = app.state::<AppState>().move_account(id, up)?;
    let _ = app.emit("accounts-changed", ());
    Ok(moved)
}

#[tauri::command]
pub fn account_remove(app: AppHandle, id: u32) -> Result<(), String> {
    // Sieć z wtyczki dostaje `account-removed` (od 0.9.14) – może się wylogować, np. unieważnić
    // token; sesja kończy się sama po chwili. Jabber – zwykłe rozłączenie.
    let plugin = app
        .state::<AppState>()
        .account_with_password(AccountId(id))
        .is_some_and(|(a, _)| a.protocol.is_some());
    app.state::<AppState>().remove_account(id)?;
    crate::omemo::remove_account(&app, AccountId(id));
    match app.state::<net::Net>().handle(AccountId(id)) {
        Some(h) if plugin => {
            let _ = h.send(hejka_xmpp::Command::Plugin {
                name: "account-removed".into(),
                data: serde_json::json!({}),
            });
        }
        _ => net::disconnect(&app, AccountId(id)),
    }
    let _ = std::fs::remove_file(net::roster_cache_path(
        &app.state::<AppState>(),
        AccountId(id),
    ));
    app.state::<net::Net>()
        .model()
        .forget_account(AccountId(id));
    crate::pinned::forget_account(&app, id);
    let _ = app.emit("accounts-changed", ());
    let _ = app.emit("roster-changed", ());
    Ok(())
}

/// Połączenie albo rozłączenie jednego konta.
#[tauri::command]
pub fn account_connect(app: AppHandle, id: u32, online: bool) -> Result<(), String> {
    let id = AccountId(id);
    if app.state::<AppState>().account_with_password(id).is_none() {
        return Err(tr!("Nie ma takiego konta"));
    }
    if online {
        net::connect(&app, id);
    } else {
        net::disconnect(&app, id);
    }
    Ok(())
}

#[tauri::command]
pub fn notices_take(state: State<'_, AppState>) -> Vec<String> {
    state.take_notices()
}
