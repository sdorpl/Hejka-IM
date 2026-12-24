//! Naklejki kont: zestawy do okna wyboru, pliki z pamięci programu (`naklejki/<źródło>/<id>`),
//! wysyłanie i ulubione. Zestawy i pliki podaje sesja konta zdarzeniami `StickerSet`
//! i `StickerFile`; dziś robią to sieci wtyczek (API 3). Następne źródło (np. XMPP, XEP-0449)
//! dokłada swój przypadek w [`source`] i obsługę próśb `sticker-get` i `sticker-favorite`.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use hejka_core::account::AccountId;
use hejka_core::sticker::{self, StickerKind, StickerStore};
use hejka_core::tr;
use hejka_xmpp::{Command, Event, StickerItem};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager};

use crate::model::ChatLine;
use crate::net::{Net, lock};
use crate::state::AppState;

/// Najwięcej zestawów i naklejek we wszystkich zestawach konta.
const MAX_SETS: usize = 200;
const MAX_TOTAL: usize = 20_000;
/// Ponowna prośba o ten sam plik najwcześniej po tym czasie (także, gdy sieć go nie ma).
const ASK_AGAIN: Duration = Duration::from_secs(60);
const MAX_ASKED: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StickerSet {
    pub set: String,
    pub name: String,
    pub favorites: bool,
    pub items: Vec<StickerItem>,
}

/// Plik dla okna: obrazek (`data:`) albo treść animacji Lottie.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "lowercase", tag = "kind", content = "data")]
pub enum StickerFile {
    Image(String),
    Lottie(String),
}

#[derive(Default)]
pub struct Stickers {
    /// Zestawy kont w kolejności zgłoszenia.
    sets: Mutex<HashMap<u32, Vec<StickerSet>>>,
    /// Prośby o pliki: (konto, naklejka) → kiedy.
    asked: Mutex<HashMap<(u32, String), Instant>>,
    /// Źródła, których pamięć plików była już przycięta w tym uruchomieniu.
    pruned: Mutex<HashSet<String>>,
}

/// Zastępuje zestaw o tym samym identyfikatorze (bez pozycji – usuwa, poza ulubionymi); `false` –
/// ponad limit.
fn put_set(sets: &mut Vec<StickerSet>, new: StickerSet) -> bool {
    let at = sets.iter().position(|s| s.set == new.set);
    if new.items.is_empty() && !new.favorites {
        if let Some(i) = at {
            sets.remove(i);
        }
        return true;
    }
    let others: usize = sets
        .iter()
        .filter(|s| s.set != new.set)
        .map(|s| s.items.len())
        .sum();
    if others + new.items.len() > MAX_TOTAL {
        return false;
    }
    match at {
        Some(i) => sets[i] = new,
        None if sets.len() >= MAX_SETS => return false,
        None => sets.push(new),
    }
    true
}

/// Podkatalog pamięci plików konta; `None` – konto nie ma źródła naklejek.
fn source(app: &AppHandle, account: u32) -> Option<String> {
    crate::protocols::protocol_of(app, account).map(|(plugin, _)| plugin)
}

fn store(app: &AppHandle, account: u32) -> Option<(String, StickerStore)> {
    let source = source(app, account)?;
    let dir = app.state::<AppState>().data_path(sticker::STICKER_DIR);
    let store = StickerStore::new(&dir, &source);
    Some((source, store))
}

/// Zdarzenia `StickerSet` i `StickerFile` z sesji konta.
pub fn on_event(app: &AppHandle, account: u32, ev: &Event) {
    let state = app.state::<Stickers>();
    match ev {
        Event::StickerSet {
            set,
            name,
            favorites,
            items,
        } => {
            let kept = put_set(
                lock(&state.sets).entry(account).or_default(),
                StickerSet {
                    set: set.clone(),
                    name: name.clone(),
                    favorites: *favorites,
                    items: items.clone(),
                },
            );
            if kept {
                let _ = app.emit("sticker-sets-changed", json!({ "account": account }));
            } else {
                eprintln!("naklejki: zestaw {set} konta {account} ponad limit – pominięty");
            }
        }
        Event::StickerFile { id, data } => {
            let mut ok = false;
            if let (Some(data), Some((source, store))) = (data, store(app, account)) {
                if lock(&state.pruned).insert(source) {
                    store.prune(sticker::MAX_STICKER_FILES, sticker::MAX_STICKER_BYTES);
                }
                match store.put(id, data) {
                    Ok(()) => ok = true,
                    Err(e) => eprintln!("naklejka {id}: {e}"),
                }
            }
            if ok {
                lock(&state.asked).remove(&(account, id.clone()));
            }
            let _ = app.emit(
                "sticker-file",
                json!({ "account": account, "id": id, "ok": ok }),
            );
        }
        _ => {}
    }
}

/// Zestawy naklejek konta do okna wyboru.
#[tauri::command]
pub fn sticker_sets(app: AppHandle, account: u32) -> Vec<StickerSet> {
    lock(&app.state::<Stickers>().sets)
        .get(&account)
        .cloned()
        .unwrap_or_default()
}

fn file_view(kind: StickerKind, data: Vec<u8>) -> Option<StickerFile> {
    Some(match kind {
        StickerKind::Image(k) => StickerFile::Image(hejka_theme::data_uri(k.mime(), &data)),
        StickerKind::Lottie => StickerFile::Lottie(String::from_utf8(data).ok()?),
    })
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

/// Plik naklejki; `None` – program prosi o niego sieć, koniec zgłosi zdarzenie `sticker-file`.
/// Błąd – konto bez naklejek albo bez połączenia.
#[tauri::command(async)]
pub fn sticker_file(
    app: AppHandle,
    account: u32,
    id: String,
) -> Result<Option<StickerFile>, String> {
    if !sticker::valid_id(&id) {
        return Err(tr!("Nieprawidłowa naklejka"));
    }
    let (_, store) = store(&app, account).ok_or_else(|| tr!("To konto nie ma naklejek"))?;
    if let Some(f) = store
        .get(&id)
        .and_then(|(kind, data)| file_view(kind, data))
    {
        return Ok(Some(f));
    }
    let state = app.state::<Stickers>();
    let key = (account, id.clone());
    {
        let mut asked = lock(&state.asked);
        if asked.get(&key).is_some_and(|t| t.elapsed() < ASK_AGAIN) {
            return Ok(None);
        }
        if asked.len() >= MAX_ASKED {
            asked.clear();
        }
        asked.insert(key.clone(), Instant::now());
    }
    if let Err(e) = ask(&app, account, "sticker-get", json!({ "id": id })) {
        lock(&state.asked).remove(&key);
        return Err(e);
    }
    Ok(None)
}

/// Znacznik naklejki z zestawów konta – treść wiadomości; inna naklejka – błąd.
fn mark_of(sets: &[StickerSet], id: &str) -> Result<String, String> {
    sets.iter()
        .flat_map(|s| &s.items)
        .find(|i| i.id == id)
        .and_then(|i| sticker::sticker(&i.id, &i.name))
        .map(|s| s.mark())
        .ok_or_else(|| tr!("Tej naklejki nie ma w zestawach konta"))
}

/// Wysyła naklejkę z zestawu konta – dalej jak zwykłą wiadomość (`reply` – odpowiedź na wiersz).
#[tauri::command]
pub async fn sticker_send(
    app: AppHandle,
    account: u32,
    jid: String,
    id: String,
    reply: Option<u64>,
) -> Result<Option<ChatLine>, String> {
    let body = {
        let state = app.state::<Stickers>();
        let sets = lock(&state.sets);
        mark_of(sets.get(&account).map_or(&[], Vec::as_slice), &id)?
    };
    crate::net::chat_send(app, account, jid, body, reply).await
}

/// Dodaje naklejkę do ulubionych konta albo ją usuwa; nowy zestaw przyśle sieć.
#[tauri::command]
pub fn sticker_favorite(app: AppHandle, account: u32, id: String, on: bool) -> Result<(), String> {
    if !sticker::valid_id(&id) {
        return Err(tr!("Nieprawidłowa naklejka"));
    }
    let has = lock(&app.state::<Stickers>().sets)
        .get(&account)
        .is_some_and(|l| l.iter().any(|s| s.favorites));
    if !has {
        return Err(tr!("To konto nie ma ulubionych naklejek"));
    }
    ask(
        &app,
        account,
        "sticker-favorite",
        json!({ "id": id, "on": on }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(id: &str, n: usize, favorites: bool) -> StickerSet {
        StickerSet {
            set: id.into(),
            name: id.into(),
            favorites,
            items: (0..n)
                .map(|i| StickerItem {
                    id: i.to_string(),
                    name: "Śpiący kot".into(),
                    tags: String::new(),
                })
                .collect(),
        }
    }

    #[test]
    fn sets_replace_remove_and_limit() {
        let mut s = Vec::new();
        assert!(put_set(&mut s, set("a", 2, false)));
        assert!(put_set(&mut s, set("f", 0, true)));
        assert!(put_set(&mut s, set("a", 3, false)));
        assert_eq!((s[0].items.len(), s.len()), (3, 2));
        assert!(put_set(&mut s, set("a", 0, false)));
        // Puste ulubione zostają.
        assert_eq!(s.len(), 1);
        assert!(!put_set(&mut s, set("c", MAX_TOTAL + 1, false)));
        for i in 0..MAX_SETS - 1 {
            assert!(put_set(&mut s, set(&format!("s{i}"), 1, false)));
        }
        assert!(!put_set(&mut s, set("nadmiar", 1, false)));
    }

    #[test]
    fn only_stickers_from_sets_are_sent() {
        let sets = [set("a", 2, false)];
        assert_eq!(mark_of(&sets, "1").unwrap(), "{sticker:1:Śpiący kot}");
        assert!(mark_of(&sets, "7").is_err() && mark_of(&[], "1").is_err());
    }

    #[test]
    fn file_kinds_for_the_window() {
        let f = file_view(StickerKind::Lottie, b"{}".to_vec()).unwrap();
        assert_eq!(
            serde_json::to_value(f).unwrap(),
            json!({ "kind": "lottie", "data": "{}" })
        );
        assert!(file_view(StickerKind::Lottie, vec![0xff]).is_none());
    }
}
