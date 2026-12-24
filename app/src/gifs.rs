//! GIF-y kont: wyszukiwarka sieci (popularne, szukanie, ulubione) i podglądy do okna wyboru.
//! Wybrany GIF okno wysyła jako zwykłą wiadomość z adresem (`chat_send`). Podglądy żyją w pamięci
//! programu – do limitu i do jego zamknięcia.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use hejka_core::account::AccountId;
use hejka_core::{gif, sticker, tr};
use hejka_xmpp::{Command, Event};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager};

use crate::net::{Net, lock};

/// Podglądy w pamięci (bajty).
const MAX_BYTES: usize = 40 * 1024 * 1024;
const MAX_ASKED: usize = 2000;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GifSupport {
    name: String,
    favorites: bool,
}

/// Podglądy od najdawniejszego.
#[derive(Default)]
struct Previews {
    files: VecDeque<((u32, String), Vec<u8>)>,
    bytes: usize,
}

impl Previews {
    fn put(&mut self, key: (u32, String), data: Vec<u8>) {
        if self.get(&key).is_some() {
            return;
        }
        self.bytes += data.len();
        self.files.push_back((key, data));
        while self.bytes > MAX_BYTES {
            let Some((_, old)) = self.files.pop_front() else {
                break;
            };
            self.bytes -= old.len();
        }
    }

    fn get(&self, key: &(u32, String)) -> Option<&[u8]> {
        let found = self.files.iter().find(|(k, _)| k == key);
        found.map(|(_, d)| d.as_slice())
    }
}

#[derive(Default)]
pub struct Gifs {
    support: Mutex<HashMap<u32, GifSupport>>,
    previews: Mutex<Previews>,
    asked: Mutex<HashSet<(u32, String)>>,
    request: AtomicU64,
}

/// Zdarzenia `GifSupport`, `GifResults` i `GifFile` z sesji konta.
pub fn on_event(app: &AppHandle, account: u32, ev: &Event) {
    let state = app.state::<Gifs>();
    match ev {
        Event::GifSupport { name, favorites } => {
            let new = GifSupport {
                name: name.clone(),
                favorites: *favorites,
            };
            lock(&state.support).insert(account, new);
            // Sesja zaczyna od nowa – wcześniejsze prośby przepadły.
            lock(&state.asked).retain(|(a, _)| *a != account);
            let _ = app.emit("gif-support", json!({ "account": account }));
        }
        Event::GifResults { request, result } => {
            let mut data = json!({ "account": account, "request": request });
            match result {
                Ok(items) => data["items"] = json!(items),
                Err(e) => data["error"] = json!(e),
            }
            let _ = app.emit("gif-results", data);
        }
        Event::GifFile { id, data } => {
            let key = (account, id.clone());
            lock(&state.asked).remove(&key);
            if let Some(d) = data {
                lock(&state.previews).put(key, d.clone());
            }
            let ok = data.is_some();
            let _ = app.emit(
                "gif-file",
                json!({ "account": account, "id": id, "ok": ok }),
            );
        }
        _ => {}
    }
}

fn ask(app: &AppHandle, account: u32, name: &str, data: Value) -> Result<(), String> {
    app.state::<Net>().send(
        AccountId(account),
        Command::Plugin {
            name: name.into(),
            data,
        },
    )
}

fn check_id(id: &str) -> Result<(), String> {
    if sticker::valid_id(id) {
        Ok(())
    } else {
        Err(tr!("Nieprawidłowy GIF"))
    }
}

/// Sprawdza prośbę okna: rodzaj listy i szukane słowa.
fn check_search(support: Option<&GifSupport>, list: &str, query: &str) -> Result<(), String> {
    let support = support.ok_or_else(|| tr!("To konto nie ma wyszukiwarki GIF-ów"))?;
    let ok = match list {
        "trending" => true,
        "favorites" => support.favorites,
        "search" => !query.trim().is_empty() && query.chars().count() <= 100,
        _ => false,
    };
    ok.then_some(())
        .ok_or_else(|| tr!("Nieprawidłowe szukanie GIF-ów"))
}

/// Wyszukiwarka GIF-ów konta; `None` – konto jej nie ma.
#[tauri::command]
pub fn gif_support(app: AppHandle, account: u32) -> Option<GifSupport> {
    lock(&app.state::<Gifs>().support).get(&account).cloned()
}

/// Szuka GIF-ów; wynik zgłosi zdarzenie `gif-results` ze zwróconym numerem.
#[tauri::command]
pub fn gif_search(
    app: AppHandle,
    account: u32,
    list: String,
    query: String,
) -> Result<u64, String> {
    let state = app.state::<Gifs>();
    check_search(lock(&state.support).get(&account), &list, &query)?;
    let request = state.request.fetch_add(1, Ordering::Relaxed) + 1;
    let query = if list == "search" { query.trim() } else { "" };
    let data = json!({ "request": request, "list": list, "query": query });
    ask(&app, account, "gif-search", data)?;
    Ok(request)
}

/// Podgląd jako `data:`; `None` – program prosi o niego sieć, koniec zgłosi zdarzenie `gif-file`.
#[tauri::command(async)]
pub fn gif_file(app: AppHandle, account: u32, id: String) -> Result<Option<String>, String> {
    check_id(&id)?;
    let state = app.state::<Gifs>();
    let key = (account, id);
    if let Some(d) = lock(&state.previews).get(&key) {
        let kind = gif::check_preview(d);
        return Ok(kind.map(|k| hejka_theme::data_uri(k.mime(), d)));
    }
    {
        let mut asked = lock(&state.asked);
        if asked.len() >= MAX_ASKED {
            asked.clear();
        }
        if !asked.insert(key.clone()) {
            return Ok(None);
        }
    }
    if let Err(e) = ask(&app, account, "gif-get", json!({ "id": key.1 })) {
        lock(&state.asked).remove(&key);
        return Err(e);
    }
    Ok(None)
}

/// Dodaje GIF do ulubionych konta albo go usuwa.
#[tauri::command]
pub fn gif_favorite(app: AppHandle, account: u32, id: String, on: bool) -> Result<(), String> {
    check_id(&id)?;
    let favorites = lock(&app.state::<Gifs>().support)
        .get(&account)
        .is_some_and(|s| s.favorites);
    if !favorites {
        return Err(tr!("To konto nie ma ulubionych GIF-ów"));
    }
    ask(&app, account, "gif-favorite", json!({ "id": id, "on": on }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searches_are_checked() {
        let s = GifSupport {
            name: "Test".into(),
            favorites: false,
        };
        assert!(check_search(Some(&s), "trending", "").is_ok());
        assert!(check_search(Some(&s), "search", "kot").is_ok());
        for (list, q) in [("search", " "), ("favorites", ""), ("inne", "x")] {
            assert!(check_search(Some(&s), list, q).is_err());
        }
        assert!(check_search(Some(&s), "search", &"x".repeat(101)).is_err());
        assert!(check_search(None, "trending", "").is_err());
        assert!(check_id("../x").is_err());
    }

    #[test]
    fn previews_have_a_limit() {
        let mut p = Previews::default();
        for i in 0..5 {
            p.put((1, i.to_string()), vec![0; MAX_BYTES / 4]);
            p.put((1, i.to_string()), vec![0; MAX_BYTES / 4]);
        }
        assert_eq!((p.files.len(), p.bytes), (4, MAX_BYTES));
        assert!(p.get(&(1, "0".into())).is_none() && p.get(&(1, "4".into())).is_some());
    }
}
