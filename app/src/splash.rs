//! Ekran powitalny (wzór: ekran powitalny AQQ 3.0 – obrazek kompozycji z napisem wersji, zamyka się sam
//! po chwili albo kliknięciem). Na podstawie AQQ-RS (`app/src/theme_options.rs`: `open_splash`,
//! `splash_get`, `splash_close`), MIT. Obrazek i napis daje skórka (`skin.splash`); pokazywany przy
//! starcie, gdy włączono „Pokazuj ekran powitalny”, skórka go ma i nie ma wyglądu systemowego. Tylko
//! na komputerze (na telefonie program startuje od razu w widoku listy).

use hejka_theme::splash::{SplashText, SplashView};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::addons::Addons;
use crate::state::AppState;

pub const LABEL: &str = "splash";
/// Największy rozmiar okna (piksele logiczne) – obrazek większy jest pomniejszany przez okno.
pub const MAX_SIZE: (f64, f64) = (800.0, 600.0);

/// Ekran powitalny dla okna: obrazek, napis i jego treść.
#[derive(Serialize)]
pub struct SplashPage {
    image: String,
    text: SplashText,
    label: String,
}

/// Ekran powitalny bieżącej skórki, jeśli ma być pokazany.
fn current(app: &AppHandle) -> Option<SplashView> {
    let s = app.state::<AppState>().settings();
    if !s.show_splash || s.appearance.system {
        return None;
    }
    match app.state::<Addons>().lib.skin_splash(&s.skin) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("Hejka IM: ekran powitalny skórki „{}”: {e}", s.skin);
            None
        }
    }
}

/// Otwiera ekran powitalny przy starcie (okno ukryte do czasu wczytania obrazka – `splash_ready`).
pub fn open_on_start(app: &AppHandle) {
    #[cfg(desktop)]
    {
        if current(app).is_none() {
            return;
        }
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let b = tauri::WebviewWindowBuilder::new(
                &app,
                LABEL,
                tauri::WebviewUrl::App("splash.html".into()),
            )
            .title(tr!("Ekran powitalny – Hejka IM"))
            .inner_size(400.0, 300.0)
            .resizable(false)
            .decorations(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .focused(false)
            .visible(false)
            .center();
            if let Err(e) = crate::i18n::with_language(b).build() {
                eprintln!("Hejka IM: ekran powitalny: {e}");
            }
        });
    }
    #[cfg(mobile)]
    let _ = app;
}

#[tauri::command]
pub fn splash_get(app: AppHandle) -> Result<SplashPage, String> {
    let v = current(&app).ok_or_else(|| tr!("Brak ekranu powitalnego"))?;
    Ok(SplashPage {
        image: v.image,
        text: v.text,
        label: format!("Hejka IM {}", env!("CARGO_PKG_VERSION")),
    })
}

/// Rozmiar okna dla obrazka (z okna, po wczytaniu): w granicach 1…`MAX_SIZE`.
fn window_size(width: f64, height: f64) -> Option<(f64, f64)> {
    let ok = |v: f64| v.is_finite() && (1.0..=10_000.0).contains(&v);
    if !ok(width) || !ok(height) {
        return None;
    }
    // Zachowanie proporcji przy pomniejszeniu.
    let scale = (MAX_SIZE.0 / width).min(MAX_SIZE.1 / height).min(1.0);
    Some(((width * scale).round(), (height * scale).round()))
}

/// Obrazek wczytany: okno dostaje jego rozmiar, staje na środku i się pokazuje.
#[tauri::command]
pub fn splash_ready(app: AppHandle, width: f64, height: f64) -> Result<(), String> {
    let (w, h) = window_size(width, height).ok_or_else(|| tr!("Nieprawidłowy rozmiar obrazka"))?;
    let win = app
        .get_webview_window(LABEL)
        .ok_or_else(|| tr!("Brak okna ekranu powitalnego"))?;
    #[cfg(desktop)]
    {
        let _ = win.set_size(tauri::LogicalSize::new(w, h));
        let _ = win.center();
        win.show().map_err(|e| e.to_string())
    }
    // Na telefonie ekranu powitalnego nie ma (`open_on_start`), okna też.
    #[cfg(mobile)]
    {
        let _ = (win, w, h);
        Ok(())
    }
}

#[tauri::command]
pub fn splash_close(app: AppHandle) {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_size_is_checked_and_scaled() {
        assert_eq!(window_size(400.0, 300.0), Some((400.0, 300.0)));
        assert_eq!(window_size(1600.0, 600.0), Some((800.0, 300.0)));
        for (w, h) in [
            (0.0, 10.0),
            (10.0, -1.0),
            (f64::NAN, 10.0),
            (10.0, f64::INFINITY),
            (20_000.0, 10.0),
        ] {
            assert_eq!(window_size(w, h), None, "{w}×{h}");
        }
    }
}
