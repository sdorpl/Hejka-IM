//! Zasobnik systemowy (wzór `frmTray`, tylko komputery): ikona z podpowiedzią stanu, menu –
//! pokaż/ukryj listę, stany, „Zmień opis…”, „Zakończ”; klik lewym przyciskiem pokazuje albo
//! chowa okno listy. Zamknięcie okna listy chowa je do zasobnika, gdy tak ustawiono
//! (Ustawienia → Ogólne). Brak zasobnika (np. pulpit bez obsługi ikon) – program działa jak
//! bez niego.
// Na Androidzie zasobnika nie ma – zostają tylko `create`/`refresh`/`hide_on_close`/`quit` bez działania.
#![cfg_attr(mobile, allow(dead_code))]

use std::sync::atomic::{AtomicBool, Ordering};

use hejka_core::contact::Availability;
use tauri::{AppHandle, Emitter, Manager};

use crate::net::Net;
use crate::state::AppState;

/// Program kończy działanie – zamknięcie okna listy nie chowa go do zasobnika.
static QUITTING: AtomicBool = AtomicBool::new(false);
/// Ikona w zasobniku istnieje.
static TRAY: AtomicBool = AtomicBool::new(false);

const TRAY_ID: &str = "main";

/// Stany w menu zasobnika (kolejność jak w menu stanów okna listy).
const STATES: &[(&str, Availability, &str)] = &[
    ("state-available", Availability::Available, "Połączony"),
    ("state-chatty", Availability::Chatty, "Wolny"),
    ("state-away", Availability::Away, "Oddalony"),
    ("state-xa", Availability::ExtendedAway, "Nieobecny"),
    ("state-busy", Availability::Busy, "Nie przeszkadzać"),
    ("state-offline", Availability::Unavailable, "Rozłączony"),
];

fn state_name(a: Availability) -> &'static str {
    STATES
        .iter()
        .find(|(_, s, _)| *s == a)
        .map_or("Rozłączony", |(_, _, n)| n)
}

/// Tworzy ikonę w zasobniku; błąd – komunikat, program działa dalej.
pub fn create(app: &AppHandle) {
    #[cfg(desktop)]
    if let Err(e) = build(app) {
        app.state::<AppState>()
            .push_notice(format!("Nie można utworzyć ikony w zasobniku: {e}"));
    }
    #[cfg(not(desktop))]
    let _ = app;
}

#[cfg(desktop)]
fn build(app: &AppHandle) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    let states: Vec<MenuItem<tauri::Wry>> = STATES
        .iter()
        .map(|(id, _, name)| MenuItem::with_id(app, *id, *name, true, None::<&str>))
        .collect::<tauri::Result<_>>()?;
    let state_refs: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> = states
        .iter()
        .map(|i| i as &dyn tauri::menu::IsMenuItem<tauri::Wry>)
        .collect();
    let state_menu = Submenu::with_items(app, "Stan", true, &state_refs)?;
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(
                app,
                "toggle",
                "Pokaż/ukryj listę kontaktów",
                true,
                None::<&str>,
            )?,
            &PredefinedMenuItem::separator(app)?,
            &state_menu,
            &MenuItem::with_id(app, "status", "Zmień opis…", true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", "Zakończ", true, None::<&str>)?,
        ],
    )?;
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("Hejka IM")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| menu_event(app, ev.id().as_ref()))
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = ev
            {
                toggle(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    TRAY.store(true, Ordering::Relaxed);
    refresh(app);
    Ok(())
}

fn menu_event(app: &AppHandle, id: &str) {
    match id {
        "toggle" => toggle(app),
        "status" => {
            show(app);
            let _ = app.emit_to("main", "change-status", ());
        }
        // Aktywne transfery – pytanie w oknie listy (wzór `ExitWithTransfers`).
        "quit" if crate::files::active_transfers(app) > 0 => {
            show(app);
            let _ = app.emit_to("main", "quit-request", ());
        }
        "quit" => quit(app),
        _ => {
            if let Some((_, a, _)) = STATES.iter().find(|(sid, _, _)| *sid == id) {
                let status = app.state::<Net>().model().own.1.clone();
                crate::net::presence_set(app.clone(), *a, status);
            }
        }
    }
}

fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        crate::platform::bring_to_front(&w);
    }
}

/// Pokazuje albo chowa okno listy.
fn toggle(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else {
        return;
    };
    if w.is_visible().unwrap_or(false) {
        let _ = w.hide();
    } else {
        show(app);
    }
}

/// Podpowiedź ikony: stan własny („Hejka IM – Połączony”).
pub fn refresh(app: &AppHandle) {
    if !TRAY.load(Ordering::Relaxed) {
        return;
    }
    let own = app.state::<Net>().model().combined_own();
    #[cfg(desktop)]
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(format!("Hejka IM – {}", state_name(own))));
    }
    #[cfg(mobile)]
    let _ = own;
}

/// Czy zamknięcie okna listy ma je schować do zasobnika (zamiast kończyć program).
pub fn hide_on_close(app: &AppHandle) -> bool {
    TRAY.load(Ordering::Relaxed)
        && !QUITTING.load(Ordering::Relaxed)
        && app.state::<AppState>().settings().hide_on_close
}

/// Zakończenie programu (menu zasobnika, Program → Zakończ): zapamiętuje okno listy i wychodzi.
pub fn quit(app: &AppHandle) {
    QUITTING.store(true, Ordering::Relaxed);
    crate::files::cancel_all(app);
    if let Some(w) = app.get_webview_window("main") {
        crate::remember_main_window(&w.as_ref().window());
    }
    app.exit(0);
}

#[tauri::command]
pub fn app_quit(app: AppHandle) {
    quit(&app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_names() {
        assert_eq!(state_name(Availability::Busy), "Nie przeszkadzać");
        assert_eq!(STATES.len(), 6);
    }
}
