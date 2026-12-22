//! Zasobnik systemowy (wzór `frmTray`, tylko komputery): ikona z podpowiedzią stanu, menu –
//! pokaż/ukryj listę, stany, „Zmień opis…”, „Zakończ”; klik lewym przyciskiem pokazuje albo
//! chowa okno listy. Zamknięcie okna listy chowa je do zasobnika, gdy tak ustawiono
//! (Ustawienia → Ogólne). Brak zasobnika (np. pulpit bez obsługi ikon) – program działa jak
//! bez niego.
// Na Androidzie zasobnika nie ma – zostają tylko `create`/`refresh`/`hide_on_close`/`quit` bez działania.
#![cfg_attr(mobile, allow(dead_code))]

use std::sync::atomic::{AtomicBool, Ordering};

use hejka_core::contact::Availability;
use hejka_core::i18n::tr;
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
    (
        "state-available",
        Availability::Available,
        tr_mark!("Połączony"),
    ),
    ("state-chatty", Availability::Chatty, tr_mark!("Wolny")),
    ("state-away", Availability::Away, tr_mark!("Oddalony")),
    (
        "state-xa",
        Availability::ExtendedAway,
        tr_mark!("Nieobecny"),
    ),
    (
        "state-busy",
        Availability::Busy,
        tr_mark!("Nie przeszkadzać"),
    ),
    (
        "state-offline",
        Availability::Unavailable,
        tr_mark!("Rozłączony"),
    ),
];

fn state_name(a: Availability) -> String {
    // „Niewidoczny” – tylko stan jednego konta sieci z wtyczki, nie ma go w menu zasobnika.
    if a == Availability::Invisible {
        return tr!("Niewidoczny");
    }
    STATES
        .iter()
        .find(|(_, s, _)| *s == a)
        .map_or_else(|| tr!("Rozłączony"), |(_, _, n)| tr(n))
}

/// Tworzy ikonę w zasobniku; błąd – komunikat, program działa dalej.
pub fn create(app: &AppHandle) {
    #[cfg(desktop)]
    if let Err(e) = build(app) {
        app.state::<AppState>()
            .push_notice(tr!("Nie można utworzyć ikony w zasobniku: {e}", e = e));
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
        .map(|(id, _, name)| MenuItem::with_id(app, *id, tr(name), true, None::<&str>))
        .collect::<tauri::Result<_>>()?;
    let state_refs: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> = states
        .iter()
        .map(|i| i as &dyn tauri::menu::IsMenuItem<tauri::Wry>)
        .collect();
    let state_menu = Submenu::with_items(app, tr!("Stan"), true, &state_refs)?;
    // Wzór: panel zasobnika „Ostatnio zamknięte zakładki” – zasobnik Hejki to menu systemu.
    let closed = Submenu::with_id(app, "closed", tr!("Ostatnio zamknięte zakładki"), false)?;
    app.manage(ClosedMenu(closed.clone()));
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(
                app,
                "toggle",
                tr!("Pokaż/ukryj listę kontaktów"),
                true,
                None::<&str>,
            )?,
            &PredefinedMenuItem::separator(app)?,
            &state_menu,
            &MenuItem::with_id(app, "status", tr!("Zmień opis…"), true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &closed,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", tr!("Zakończ"), true, None::<&str>)?,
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
    if let Some(icon) = crate::skin_icons::tray(app) {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    TRAY.store(true, Ordering::Relaxed);
    refresh(app);
    refresh_closed(app);
    Ok(())
}

/// Podmenu „Ostatnio zamknięte zakładki”.
#[cfg(desktop)]
struct ClosedMenu(tauri::menu::Submenu<tauri::Wry>);

/// Odświeża podmenu ostatnio zamkniętych zakładek (pozycje `closed-<n>`).
pub fn refresh_closed(app: &AppHandle) {
    if !TRAY.load(Ordering::Relaxed) {
        return;
    }
    #[cfg(desktop)]
    {
        use tauri::menu::MenuItem;
        let Some(menu) = app.try_state::<ClosedMenu>() else {
            return;
        };
        let names = crate::recent::closed_names(app);
        if let Ok(items) = menu.0.items() {
            for i in items {
                let _ = menu.0.remove(&i);
            }
        }
        for (n, name) in names.iter().enumerate() {
            if let Ok(item) =
                MenuItem::with_id(app, format!("closed-{n}"), name, true, None::<&str>)
            {
                let _ = menu.0.append(&item);
            }
        }
        let _ = menu.0.set_enabled(!names.is_empty());
    }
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
        _ if id.starts_with("closed-") => {
            if let Some(n) = id
                .strip_prefix("closed-")
                .and_then(|n| n.parse::<usize>().ok())
            {
                crate::recent::open_closed(app, n);
            }
        }
        _ => {
            if let Some((_, a, _)) = STATES.iter().find(|(sid, _, _)| *sid == id) {
                let status = app.state::<Net>().model().own.1.clone();
                let (app, a) = (app.clone(), *a);
                tauri::async_runtime::spawn(crate::net::presence_set(app, a, status));
            }
        }
    }
}

/// Pokazuje okno listy na wierzchu (zasobnik, ponowne uruchomienie programu).
pub fn show(app: &AppHandle) {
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

/// Podpowiedź ikony: stan własny i nieprzeczytane („Hejka IM – Połączony – 3 nieprzeczytane”);
/// z nieprzeczytanymi ikona ma znak (kropkę).
pub fn refresh(app: &AppHandle) {
    if !TRAY.load(Ordering::Relaxed) {
        return;
    }
    let (own, unread) = {
        let net = app.state::<Net>();
        let m = net.model();
        (m.combined_own(), m.recent.total_unread(None))
    };
    #[cfg(desktop)]
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(tooltip(own, unread)));
        let marked = unread > 0;
        if MARKED.swap(marked, Ordering::Relaxed) != marked {
            set_icon(app, &tray, marked);
        }
    }
    #[cfg(mobile)]
    let _ = (own, unread);
}

/// Ikona programu (ze skórki albo wbudowana), z `marked` – ze znakiem nieprzeczytanych.
#[cfg(desktop)]
fn set_icon(app: &AppHandle, tray: &tauri::tray::TrayIcon, marked: bool) {
    if let Some(icon) = crate::skin_icons::tray(app) {
        let image = if marked { marked_icon(&icon) } else { icon };
        let _ = tray.set_icon(Some(image));
    }
}

/// Skórka zmieniła ikonę zasobnika.
#[cfg(desktop)]
pub fn icon_changed(app: &AppHandle) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        set_icon(app, &tray, MARKED.load(Ordering::Relaxed));
    }
}

/// Ikona zasobnika ma znak nieprzeczytanych.
static MARKED: AtomicBool = AtomicBool::new(false);

fn tooltip(own: Availability, unread: u32) -> String {
    let base = format!("Hejka IM – {}", state_name(own));
    if unread == 0 {
        return base;
    }
    let unread = trn!(
        unread,
        "{n} nieprzeczytana",
        "{n} nieprzeczytane",
        "{n} nieprzeczytanych"
    );
    format!("{base} – {unread}")
}

/// Ikona programu z czerwoną kropką w prawym górnym rogu (znak nieprzeczytanych).
fn marked_icon(icon: &tauri::image::Image<'_>) -> tauri::image::Image<'static> {
    let (w, h) = (icon.width(), icon.height());
    let mut rgba = icon.rgba().to_vec();
    let r = (w.min(h) as f32) * 0.22;
    let (cx, cy) = (w as f32 - r - 1.0, r + 1.0);
    for y in 0..h {
        for x in 0..w {
            let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
            let i = ((y * w + x) * 4) as usize;
            if d <= r {
                rgba[i..i + 4].copy_from_slice(&[0xd9, 0x2d, 0x20, 0xff]);
            } else if d <= r + 1.2 {
                rgba[i..i + 4].copy_from_slice(&[0xff, 0xff, 0xff, 0xff]);
            }
        }
    }
    tauri::image::Image::new_owned(rgba, w, h)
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
    crate::recent::save(app);
    app.state::<crate::net::Net>().close_archive();
    if let Some(w) = app.get_webview_window("main") {
        crate::remember_main_window(&w.as_ref().window());
    }
    #[cfg(desktop)]
    crate::platform::remember_all_windows(app);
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
        let t = |n| tooltip(Availability::Available, n);
        assert_eq!(t(0), "Hejka IM – Połączony");
        assert_eq!(t(1), "Hejka IM – Połączony – 1 nieprzeczytana");
        assert_eq!(t(3), "Hejka IM – Połączony – 3 nieprzeczytane");
        assert_eq!(t(12), "Hejka IM – Połączony – 12 nieprzeczytanych");
        assert_eq!(t(22), "Hejka IM – Połączony – 22 nieprzeczytane");
        let icon = tauri::image::Image::new_owned(vec![0; 16 * 16 * 4], 16, 16);
        let marked = marked_icon(&icon);
        assert_eq!(
            &marked.rgba()[(2 * 16 + 13) * 4..(2 * 16 + 13) * 4 + 4],
            &[0xd9, 0x2d, 0x20, 0xff]
        );
    }
}
