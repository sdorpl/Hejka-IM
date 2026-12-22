//! Dymki systemu na komputerze (ponad wzór, decyzja użytkownika 2026-12-19): zamiast własnego okienka
//! w rogu – powiadomienie pulpitu, które system pokazuje tam, gdzie ma swoje (KDE Plasma – prawy dolny
//! róg, GNOME – u góry, Windows – prawy dolny róg i Centrum akcji), z historią i trybem „Nie przeszkadzać”.
//!
//! - Linux i inne Uniksy: `org.freedesktop.Notifications` przez D-Bus (`notify-rust`), działanie
//!   „default” (kliknięcie dymka) otwiera rozmowę; nazwa pliku `.desktop` i ikona – `hejka-im`.
//! - Windows: powiadomienie WinRT (`tauri-winrt-notification`), kliknięcie otwiera rozmowę.
//! - macOS: Centrum powiadomień (`notify-rust`), bez obsługi kliknięcia.
//!
//! Brak usługi powiadomień (np. Linux bez serwera powiadomień) – `false`, wołający pokazuje własny dymek.
//! Obie biblioteki są już w drzewie zależności (wtyczka powiadomień Tauri).

use tauri::AppHandle;

/// Nazwa programu w powiadomieniach i plik `.desktop`/ikona paczek Linuksa.
#[cfg_attr(any(target_os = "windows", target_os = "macos"), allow(dead_code))]
const DESKTOP_ENTRY: &str = "hejka-im";

/// Treść dla serwera powiadomień: część z nich (KDE Plasma, GNOME) rozumie znaczniki HTML w treści –
/// obcy tekst (wiadomość) nie może ich wstawić.
#[cfg_attr(any(target_os = "windows", target_os = "macos"), allow(dead_code))]
pub(crate) fn escape_markup(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
    out
}

/// Kliknięcie dymka: rozmowa (gdy jest) albo okno listy.
fn activated(app: &AppHandle, chat: Option<(u32, String)>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Some((account, jid)) = chat {
            if let Err(e) = crate::net::chat_open(app.clone(), account, jid).await {
                use tauri::Emitter;
                let _ = app.emit("notice", e);
            }
            return;
        }
        use tauri::Manager;
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.show();
            let _ = w.set_focus();
        }
    });
}

/// Pokazuje dymek systemu; `false` – system go nie przyjął (wołający pokazuje własny).
#[cfg(all(
    unix,
    not(target_os = "macos"),
    not(target_os = "android"),
    not(target_os = "ios")
))]
pub fn show(
    app: &AppHandle,
    title: &str,
    text: &str,
    seconds: u32,
    chat: Option<(u32, String)>,
) -> bool {
    let mut n = notify_rust::Notification::new();
    n.appname("Hejka IM")
        .summary(title)
        .body(&escape_markup(text))
        .icon(DESKTOP_ENTRY)
        .hint(notify_rust::Hint::DesktopEntry(DESKTOP_ENTRY.into()))
        .hint(notify_rust::Hint::Category(
            if chat.is_some() { "im.received" } else { "im" }.into(),
        ))
        .timeout(notify_rust::Timeout::Milliseconds(
            seconds.clamp(1, 60) * 1000,
        ))
        // Kliknięcie dymka (działanie „default”) – bez przycisku na dymku.
        .action("default", &tr!("Otwórz"));
    let Ok(handle) = n.show() else {
        return false;
    };
    let app = app.clone();
    // Czekanie na kliknięcie albo zamknięcie dymka – osobny wątek (blokuje do końca dymka).
    let _ = std::thread::Builder::new()
        .name("dymek".into())
        .spawn(move || {
            handle.wait_for_action(|action| {
                if action == "default" {
                    activated(&app, chat);
                }
            });
        });
    true
}

#[cfg(target_os = "windows")]
pub fn show(
    app: &AppHandle,
    title: &str,
    text: &str,
    seconds: u32,
    chat: Option<(u32, String)>,
) -> bool {
    use tauri_winrt_notification::{Duration, Toast};
    // Identyfikator programu (AppUserModelID) – tylko zainstalowany program ma skrót z nim; wersja
    // z katalogu budowania – identyfikator PowerShella (jak wtyczka powiadomień Tauri).
    let installed = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_string_lossy().into_owned()))
        .is_some_and(|d| !(d.ends_with("\\target\\debug") || d.ends_with("\\target\\release")));
    let identifier = app.config().identifier.clone();
    let id = if installed {
        identifier.as_str()
    } else {
        Toast::POWERSHELL_APP_ID
    };
    let app2 = app.clone();
    Toast::new(id)
        .title(title)
        .text1(text)
        .duration(if seconds > 10 {
            Duration::Long
        } else {
            Duration::Short
        })
        .on_activated(move |_| {
            activated(&app2, chat.clone());
            Ok(())
        })
        .show()
        .is_ok()
}

#[cfg(target_os = "macos")]
pub fn show(
    app: &AppHandle,
    title: &str,
    text: &str,
    _seconds: u32,
    chat: Option<(u32, String)>,
) -> bool {
    let _ = (app, chat);
    let _ = notify_rust::set_application(&app.config().identifier);
    notify_rust::Notification::new()
        .summary(title)
        .body(text)
        .show()
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_in_foreign_text_is_escaped() {
        assert_eq!(
            escape_markup("<b>x</b> & <a href='y'>"),
            "&lt;b&gt;x&lt;/b&gt; &amp; &lt;a href='y'&gt;"
        );
        assert_eq!(escape_markup("zwykły tekst 🙂"), "zwykły tekst 🙂");
    }
}
