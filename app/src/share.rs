//! „Udostępnij do Hejki” (etap 12b H, Android): tekst, obrazy i pliki z innych aplikacji (intencja
//! `ACTION_SEND` / `ACTION_SEND_MULTIPLE` – `ConnectionPlugin.kt`). Okno listy pyta, do kogo; wybrana
//! rozmowa dostaje tekst w polu pisania (nie wysyła) i pliki jak z wyboru pliku (obrazki – okno „Forma
//! doręczenia”). Granica danych: tekst jak wiadomość (do 64 KiB), do [`MAX_FILES`] plików, tylko adresy
//! `content://` od systemu, pliki do limitu wysyłki. Udostępnienie przychodzi tylko z Androida
//! (`platform.rs`); na komputerze są same komendy okna.
#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::files::{Files, Staged};
use crate::net::lock;

/// Najwięcej plików w jednym udostępnieniu (jak wysyłka naraz w oknie rozmowy).
pub const MAX_FILES: usize = 10;

/// Udostępnienie czekające na wybór rozmowy.
#[derive(Default)]
pub struct Shares {
    pending: Mutex<Option<Share>>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Share {
    pub text: String,
    pub files: Vec<Staged>,
}

/// Dane od systemu: tekst (oczyszczony jak wiadomość) i adresy plików (`content://`, do [`MAX_FILES`]).
/// Puste udostępnienie – błąd.
pub fn clean(text: Option<&str>, uris: &[String]) -> Result<(String, Vec<String>), String> {
    let (text, _) = hejka_core::contact::clean_message(text.unwrap_or_default());
    if uris.len() > MAX_FILES {
        return Err(tr!("Najwięcej {max} plików naraz", max = MAX_FILES));
    }
    let mut out = Vec::new();
    for u in uris {
        crate::platform::check_content_uri(u)?;
        if !out.contains(u) {
            out.push(u.clone());
        }
    }
    if text.trim().is_empty() && out.is_empty() {
        return Err(tr!("Nic do udostępnienia"));
    }
    Ok((text, out))
}

/// Udostępnienie od systemu: pliki do przygotowanych (jak z okna), okno listy pyta o rozmowę.
pub fn received(app: &AppHandle, text: Option<String>, uris: Vec<String>) {
    let (text, uris) = match clean(text.as_deref(), &uris) {
        Ok(x) => x,
        Err(e) => return crate::links::notice(app, e),
    };
    let mut files = Vec::new();
    for uri in uris {
        match crate::platform::read_content_uri(app, &uri, crate::files::MAX_SEND as usize)
            .and_then(|(name, data)| {
                use base64::Engine;
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(data)
                    .map_err(|_| tr!("uszkodzony plik"))?;
                crate::files::stage_bytes(app, &name, &bytes)
            }) {
            Ok(s) => files.push(s),
            Err(e) => crate::links::notice(app, tr!("Udostępniony plik: {error}", error = e)),
        }
    }
    if text.trim().is_empty() && files.is_empty() {
        return;
    }
    let old = lock(&app.state::<Shares>().pending).replace(Share { text, files });
    if let Some(old) = old {
        unstage(app, &old);
    }
    let _ = app.emit("share-received", ());
}

fn unstage(app: &AppHandle, s: &Share) {
    crate::files::file_unstage(app.state::<Files>(), s.files.iter().map(|f| f.id).collect());
}

/// Opis czekającego udostępnienia dla okna listy (początek tekstu, liczba plików).
#[derive(Serialize)]
pub struct SharePending {
    text: String,
    files: usize,
}

#[tauri::command]
pub fn share_pending(shares: State<'_, Shares>) -> Option<SharePending> {
    lock(&shares.pending).as_ref().map(|s| SharePending {
        text: s.text.chars().take(200).collect(),
        files: s.files.len(),
    })
}

/// Udostępnienie do rozmowy z kontaktem: tekst w polu pisania, pliki do wysyłki w oknie rozmowy.
#[tauri::command]
pub fn share_deliver(
    app: AppHandle,
    shares: State<'_, Shares>,
    account: u32,
    jid: String,
) -> Result<(), String> {
    let account = crate::net::account_id(&app.state::<crate::state::AppState>(), account)?;
    let jid = crate::net::bare_jid(&jid)?;
    let Some(share) = lock(&shares.pending).take() else {
        return Err(tr!("Udostępnienie już wygasło"));
    };
    crate::links::share_to_chat(&app, account.0, &jid, share.text, share.files);
    Ok(())
}

#[tauri::command]
pub fn share_cancel(app: AppHandle, shares: State<'_, Shares>) {
    if let Some(s) = lock(&shares.pending).take() {
        unstage(&app, &s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_data_is_checked() {
        let (t, u) = clean(
            Some("Zobacz \u{0}to"),
            &["content://media/1".into(), "content://media/1".into()],
        )
        .unwrap();
        assert_eq!(t, "Zobacz to");
        assert_eq!(u, ["content://media/1"]);
        assert!(clean(Some("  "), &[]).is_err());
        assert!(clean(None, &["file:///data/x".into()]).is_err());
        let many: Vec<String> = (0..=MAX_FILES)
            .map(|i| format!("content://m/{i}"))
            .collect();
        assert!(clean(None, &many).is_err());
        let long = "x".repeat(70_000);
        let (t, _) = clean(Some(&long), &[]).unwrap();
        assert!(t.len() < long.len());
    }
}
