//! Komendy Tauri wywoływane z okna. Argumenty pochodzą z WebView, więc są danymi obcymi:
//! deserializacja odrzuca nieznane pola, a walidacja jest w [`AppState`] i `hejka-core`.

use hejka_core::account::AccountDraft;
use hejka_core::settings::Settings;
use tauri::State;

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
pub fn settings_update(
    state: State<'_, AppState>,
    patch: SettingsPatch,
) -> Result<Settings, String> {
    state.update_settings(patch)
}

#[tauri::command]
pub fn accounts_list(state: State<'_, AppState>) -> Vec<AccountView> {
    state.accounts()
}

#[tauri::command]
pub fn account_add(
    state: State<'_, AppState>,
    account: AccountDraft,
    password: String,
) -> Result<u32, String> {
    state.add_account(account, password)
}

#[tauri::command]
pub fn account_remove(state: State<'_, AppState>, id: u32) -> Result<(), String> {
    state.remove_account(id)
}

#[tauri::command]
pub fn notices_take(state: State<'_, AppState>) -> Vec<String> {
    state.take_notices()
}
