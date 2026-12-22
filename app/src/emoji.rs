//! Własne emoji sieci wtyczek (API 3, od 0.9.23): zestawy do okna wyboru i obrazki z pamięci
//! programu (`emoji/<wtyczka>/<id>`); brakujący obrazek program bierze od wtyczki (`emoji-get`).

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use hejka_core::account::AccountId;
use hejka_core::emoji::{self, EmojiStore};
use hejka_core::i18n::tr;
use hejka_xmpp::{Command, EmojiItem, Event};
use serde::Serialize;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

use crate::net::{Net, lock};
use crate::state::AppState;

/// Najwięcej zestawów jednego konta.
const MAX_SETS: usize = 200;
/// Najwięcej emoji we wszystkich zestawach konta.
const MAX_TOTAL: usize = 20_000;
/// Ponowna prośba o ten sam obrazek najwcześniej po tym czasie (także, gdy sieć go nie ma).
const ASK_AGAIN: Duration = Duration::from_secs(60);
const MAX_ASKED: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EmojiSet {
    pub set: String,
    pub name: String,
    pub items: Vec<EmojiItem>,
}

#[derive(Default)]
pub struct Emoji {
    /// Zestawy kont w kolejności zgłoszenia.
    sets: Mutex<HashMap<u32, Vec<EmojiSet>>>,
    /// Prośby o obrazki: (konto, emoji) → kiedy.
    asked: Mutex<HashMap<(u32, String), Instant>>,
    /// Wtyczki, których pamięć obrazków była już przycięta w tym uruchomieniu.
    pruned: Mutex<HashSet<String>>,
}

/// Zastępuje zestaw o tym samym identyfikatorze (bez pozycji – usuwa); `false` – ponad limit.
fn put_set(sets: &mut Vec<EmojiSet>, new: EmojiSet) -> bool {
    let at = sets.iter().position(|s| s.set == new.set);
    if new.items.is_empty() {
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

fn store(app: &AppHandle, account: u32) -> Option<(String, EmojiStore)> {
    let (plugin, _) = crate::protocols::protocol_of(app, account)?;
    let dir = app.state::<AppState>().data_path(emoji::EMOJI_DIR);
    let store = EmojiStore::new(&dir, &plugin);
    Some((plugin, store))
}

/// Zdarzenia `EmojiSet` i `EmojiImage` z sesji wtyczki.
pub fn on_event(app: &AppHandle, account: u32, ev: &Event) {
    let state = app.state::<Emoji>();
    match ev {
        Event::EmojiSet { set, name, items } => {
            let kept = put_set(
                lock(&state.sets).entry(account).or_default(),
                EmojiSet {
                    set: set.clone(),
                    name: name.clone(),
                    items: items.clone(),
                },
            );
            if kept {
                let _ = app.emit("emoji-sets-changed", json!({ "account": account }));
            } else {
                eprintln!("emoji: zestaw {set} konta {account} ponad limit – pominięty");
            }
        }
        Event::EmojiImage { id, data } => {
            let mut ok = false;
            if let (Some(data), Some((plugin, store))) = (data, store(app, account)) {
                if lock(&state.pruned).insert(plugin) {
                    store.prune(emoji::MAX_EMOJI_FILES);
                }
                match store.put(id, data) {
                    Ok(()) => ok = true,
                    Err(e) => eprintln!("emoji {id}: {e}"),
                }
            }
            if ok {
                lock(&state.asked).remove(&(account, id.clone()));
            }
            let _ = app.emit(
                "emoji-image",
                json!({ "account": account, "id": id, "ok": ok }),
            );
        }
        _ => {}
    }
}

/// Zestawy emoji sieci konta do okna wyboru.
#[tauri::command]
pub fn emoji_sets(app: AppHandle, account: u32) -> Vec<EmojiSet> {
    lock(&app.state::<Emoji>().sets)
        .get(&account)
        .cloned()
        .unwrap_or_default()
}

/// Obrazek emoji (`data:`); `None` – program prosi o niego wtyczkę, koniec zgłosi zdarzenie
/// `emoji-image`. Błąd – konto bez sieci wtyczki, bez połączenia albo obrazka niedawno nie było.
#[tauri::command(async)]
pub fn emoji_image(app: AppHandle, account: u32, id: String) -> Result<Option<String>, String> {
    if !emoji::valid_id(&id) {
        return Err(tr!("Nieprawidłowe emoji"));
    }
    let (_, store) = store(&app, account).ok_or_else(|| tr!("Ta sieć nie ma własnych emoji"))?;
    if let Some((kind, data)) = store.get(&id) {
        return Ok(Some(hejka_theme::data_uri(kind.mime(), &data)));
    }
    let state = app.state::<Emoji>();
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
    let sent = app.state::<Net>().send(
        AccountId(account),
        Command::Plugin {
            name: "emoji-get".into(),
            data: json!({ "id": id }),
        },
    );
    if let Err(e) = sent {
        lock(&state.asked).remove(&key);
        return Err(e);
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(id: &str, n: usize) -> EmojiSet {
        EmojiSet {
            set: id.into(),
            name: id.into(),
            items: (0..n)
                .map(|i| EmojiItem {
                    id: i.to_string(),
                    name: "kot".into(),
                })
                .collect(),
        }
    }

    #[test]
    fn sets_replace_remove_and_limit() {
        let mut s = Vec::new();
        assert!(put_set(&mut s, set("a", 2)));
        assert!(put_set(&mut s, set("b", 1)));
        assert!(put_set(&mut s, set("a", 3)));
        assert_eq!((s[0].items.len(), s.len()), (3, 2));
        assert!(put_set(&mut s, set("a", 0)));
        assert_eq!(s.len(), 1);
        assert!(!put_set(&mut s, set("c", MAX_TOTAL)));
        for i in 0..MAX_SETS - 1 {
            assert!(put_set(&mut s, set(&format!("s{i}"), 1)));
        }
        assert!(!put_set(&mut s, set("nadmiar", 1)));
    }
}
