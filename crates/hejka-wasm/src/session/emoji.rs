//! Własne emoji sieci wtyczki (API 3, od 0.9.23), np. emoji serwera Discorda.
//!
//! W treści (`message`, `room-message`, `history-page`, `message-correct`, `history-message`)
//! wtyczka stawia znaczniki `{emoji:<id>:<nazwa>}` i wymienia ich identyfikatory w polu `emojis`;
//! znacznik spoza listy (np. wpisany przez rozmówcę) staje się tekstem `:nazwa:`. Ten sam znacznik
//! może być reakcją. Akcja `emoji-set` podaje zestaw do okna wyboru. Obrazek program bierze ze
//! swojej pamięci, a gdy go nie ma – prosi zdarzeniem `emoji-get`; odpowiedź to `emoji-image`.

use base64::Engine;
use hejka_core::{contact, emoji};
use hejka_xmpp::{EmojiItem, Event};
use serde_json::{Value, json};

use super::{B64, Session, str_id};

/// Najwięcej identyfikatorów w `emojis` jednej wiadomości.
pub const MAX_BODY_EMOJI: usize = 200;
/// Najwięcej emoji w jednym zestawie.
pub const MAX_SET_ITEMS: usize = 500;
/// Najwięcej próśb o obrazki bez odpowiedzi.
const MAX_PENDING: usize = 1000;
const MAX_SET_NAME: usize = 100;

/// Treść z samymi znacznikami emoji wymienionych w `emojis`.
pub(super) fn listed(args: &Value, body: &str) -> Result<String, String> {
    let ids: Vec<String> = match args.get("emojis") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(list)) if list.len() <= MAX_BODY_EMOJI => list
            .iter()
            .map(|v| {
                v.as_str()
                    .filter(|i| emoji::valid_id(i))
                    .map(str::to_owned)
                    .ok_or("„emojis”: zły identyfikator emoji")
            })
            .collect::<Result<_, _>>()?,
        Some(_) => {
            return Err(format!(
                "„emojis”: lista do {MAX_BODY_EMOJI} identyfikatorów"
            ));
        }
    };
    if body.contains(emoji::EMOJI_MARK) {
        Ok(emoji::keep_listed(body, &ids))
    } else {
        Ok(body.to_owned())
    }
}

fn emoji_id(args: &Value) -> Result<String, String> {
    args.get("id")
        .and_then(Value::as_str)
        .filter(|i| emoji::valid_id(i))
        .map(str::to_owned)
        .ok_or_else(|| "zły „id” emoji".to_owned())
}

impl Session {
    /// Akcja `emoji-set` (`set`, `name`, `items`): zastępuje zestaw; pusta lista – usuwa go. Emoji
    /// ze złym identyfikatorem albo nazwą i powtórzone są pomijane.
    pub(super) fn emoji_set(&mut self, args: &Value) -> Result<(), String> {
        let set = str_id(args, "set")?.to_owned();
        let list = args
            .get("items")
            .and_then(Value::as_array)
            .filter(|l| l.len() <= MAX_SET_ITEMS)
            .ok_or_else(|| format!("„items”: lista do {MAX_SET_ITEMS} emoji"))?;
        let mut seen = std::collections::HashSet::new();
        let mut items = Vec::with_capacity(list.len());
        for it in list {
            let (Some(id), Some(name)) = (it["id"].as_str(), it["name"].as_str()) else {
                continue;
            };
            if emoji::valid_id(id) && emoji::valid_name(name) && seen.insert(id) {
                items.push(EmojiItem {
                    id: id.to_owned(),
                    name: name.to_owned(),
                });
            }
        }
        let name = args
            .get("name")
            .and_then(Value::as_str)
            .map(|n| contact::clean_text(n, MAX_SET_NAME))
            .unwrap_or_default();
        self.emit(Event::EmojiSet { set, name, items });
        Ok(())
    }

    /// Prośba programu o obrazek emoji → zdarzenie `emoji-get`.
    pub(super) fn emoji_get(&mut self, data: &Value) -> Option<Value> {
        let id = emoji_id(data).ok()?;
        if self.emoji_pending.len() >= MAX_PENDING {
            // Wtyczka nie odpowiada – stare prośby przepadają.
            self.emoji_pending.clear();
        }
        self.emoji_pending.insert(id.clone());
        Some(self.event("emoji-get", json!({ "id": id })))
    }

    /// Akcja `emoji-image` (`id`, `data` w base64 albo `null` – brak obrazka) na prośbę programu.
    pub(super) fn emoji_image(&mut self, args: &Value) -> Result<(), String> {
        let id = emoji_id(args)?;
        if !self.emoji_pending.remove(&id) {
            return Err("obrazek emoji bez prośby programu".into());
        }
        let data = args
            .get("data")
            .and_then(Value::as_str)
            .filter(|d| d.len() <= emoji::MAX_EMOJI_IMAGE * 4 / 3 + 4)
            .and_then(|d| B64.decode(d).ok())
            .filter(|d| emoji::check_image(d).is_some());
        self.emit(Event::EmojiImage { id, data });
        Ok(())
    }
}
