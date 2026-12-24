//! Naklejki sieci wtyczki (API 3): pole `stickers` wiadomości, akcje `sticker-set`
//! i `sticker-image`, zdarzenia `sticker-get` i `sticker-favorite`, wysyłanie polem `sticker`.
//!
//! Wtyczka podaje samą listę naklejek – znacznik w treści stawia program ([`sticker::with_marks`]),
//! a przy wysyłaniu zamienia go z powrotem na identyfikator.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use base64::Engine;
use hejka_core::contact;
use hejka_core::sticker::{self, Sticker};
use hejka_xmpp::{Event, StickerItem};
use serde_json::{Value, json};

use super::{B64, Session, str_id};

/// Najwięcej naklejek w jednym zestawie i zestawów konta.
pub const MAX_SET_ITEMS: usize = 500;
const MAX_SETS: usize = 200;
/// Najwięcej próśb o pliki bez odpowiedzi.
const MAX_PENDING: usize = 1000;
const MAX_SET_NAME: usize = 100;
const MAX_TAGS: usize = 200;

#[derive(Default)]
pub(super) struct Stickers {
    /// Zestawy: identyfikator → naklejki (tylko takie program każe wysłać).
    sets: HashMap<String, HashSet<String>>,
    /// Zestaw ulubionych.
    favorites: Option<String>,
    pending: HashSet<String>,
}

/// `host.stickers` w wiadomości `start`.
pub(super) fn host() -> Value {
    json!({ "formats": ["png", "apng", "gif", "webp", "lottie"], "max": sticker::MAX_STICKER_FILE })
}

pub(super) fn defuse(body: Cow<'_, str>) -> String {
    sticker::defuse(&body)
}

/// Naklejka zamiast treści w zdarzeniu wysłania.
pub(super) fn put(ev: &mut Value, sticker: Option<String>) {
    if let Some(id) = sticker {
        ev["body"] = json!("");
        ev["sticker"] = json!(id);
    }
}

fn sticker_id(args: &Value) -> Result<String, String> {
    args.get("id")
        .and_then(Value::as_str)
        .filter(|i| sticker::valid_id(i))
        .map(str::to_owned)
        .ok_or_else(|| "zły „id” naklejki".to_owned())
}

impl Session {
    /// Treść z naklejkami z pola `stickers`; zła lista odrzuca wiadomość.
    pub(super) fn with_stickers(&self, args: &Value, body: String) -> Result<String, String> {
        let list = match args.get("stickers") {
            None | Some(Value::Null) => return Ok(body),
            Some(_) if !self.v3() => return Ok(body),
            Some(Value::Array(l)) if l.len() <= sticker::MAX_IN_MESSAGE => l,
            Some(_) => {
                return Err(format!(
                    "„stickers”: lista do {} naklejek",
                    sticker::MAX_IN_MESSAGE
                ));
            }
        };
        let list = list
            .iter()
            .map(|s| {
                let id = s.get("id")?.as_str()?;
                let name = s.get("name").and_then(Value::as_str).unwrap_or("");
                sticker::sticker(id, name)
            })
            .collect::<Option<Vec<Sticker>>>()
            .ok_or("„stickers”: zły identyfikator naklejki")?;
        Ok(sticker::with_marks(&body, &list))
    }

    /// Wysyłana treść, która jest naklejką z zestawu wtyczki → jej identyfikator.
    pub(super) fn sticker_out(&self, body: &str) -> Option<String> {
        let s = sticker::only(body)?;
        let known = self.stickers.sets.values().any(|set| set.contains(&s.id));
        (self.v3() && known).then_some(s.id)
    }

    /// Akcja `sticker-set` (`set`, `name`, `items`, `favorites`): zastępuje zestaw; pusta lista –
    /// usuwa go, ale pusty zestaw ulubionych zostaje (jest gdzie dodawać). Złe i powtórzone pozycje
    /// są pomijane.
    pub(super) fn sticker_set(&mut self, args: &Value) -> Result<(), String> {
        let set = str_id(args, "set")?.to_owned();
        let list = args
            .get("items")
            .and_then(Value::as_array)
            .filter(|l| l.len() <= MAX_SET_ITEMS)
            .ok_or_else(|| format!("„items”: lista do {MAX_SET_ITEMS} naklejek"))?;
        let favorites = args.get("favorites").and_then(Value::as_bool) == Some(true);
        let mut ids = HashSet::new();
        let mut items = Vec::with_capacity(list.len());
        for it in list {
            let name = it["name"].as_str().unwrap_or("");
            let Some(s) = it["id"].as_str().and_then(|id| sticker::sticker(id, name)) else {
                continue;
            };
            if ids.insert(s.id.clone()) {
                items.push(StickerItem {
                    id: s.id,
                    name: s.name,
                    tags: contact::clean_text(it["tags"].as_str().unwrap_or(""), MAX_TAGS),
                });
            }
        }
        let known = &mut self.stickers.sets;
        if ids.is_empty() && !favorites {
            known.remove(&set);
        } else {
            if known.len() >= MAX_SETS && !known.contains_key(&set) {
                return Err(format!("najwyżej {MAX_SETS} zestawów naklejek"));
            }
            known.insert(set.clone(), ids);
        }
        if favorites {
            self.stickers.favorites = Some(set.clone());
        } else if self.stickers.favorites.as_ref() == Some(&set) {
            self.stickers.favorites = None;
        }
        let name = args
            .get("name")
            .and_then(Value::as_str)
            .map(|n| contact::clean_text(n, MAX_SET_NAME))
            .unwrap_or_default();
        self.emit(Event::StickerSet {
            set,
            name,
            favorites,
            items,
        });
        Ok(())
    }

    /// Prośby programu: `sticker-get` (plik) i `sticker-favorite` (tylko sieć z ulubionymi).
    pub(super) fn sticker_request(&mut self, name: &str, data: &Value) -> Option<Value> {
        let id = sticker_id(data).ok()?;
        match name {
            "sticker-get" => {
                if self.stickers.pending.len() >= MAX_PENDING {
                    // Wtyczka nie odpowiada – stare prośby przepadają.
                    self.stickers.pending.clear();
                }
                self.stickers.pending.insert(id.clone());
                Some(self.event(name, json!({ "id": id })))
            }
            "sticker-favorite" if self.stickers.favorites.is_some() => {
                let on = data.get("on")?.as_bool()?;
                Some(self.event(name, json!({ "id": id, "on": on })))
            }
            _ => None,
        }
    }

    /// Akcja `sticker-image` (`id`, `data` w base64 albo `null`) na prośbę programu.
    pub(super) fn sticker_image(&mut self, args: &Value) -> Result<(), String> {
        let id = sticker_id(args)?;
        if !self.stickers.pending.remove(&id) {
            return Err("plik naklejki bez prośby programu".into());
        }
        let data = args
            .get("data")
            .and_then(Value::as_str)
            .filter(|d| d.len() <= sticker::MAX_STICKER_FILE.div_ceil(3) * 4)
            .and_then(|d| B64.decode(d).ok())
            .filter(|d| sticker::check_file(d).is_some());
        self.emit(Event::StickerFile { id, data });
        Ok(())
    }
}
