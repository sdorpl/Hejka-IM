//! Podpowiedzi pola pisania od wtyczki sieci (API 3, od 0.9.8): okno wysyła fragment wpisany po
//! znaku z `protocol.suggest` (`@` wzmianki, `/` polecenia, `:` emoji, `#` kanały) – zdarzenie
//! `suggest`; wtyczka odpowiada akcją `suggestions` z listą. Liczy się tylko odpowiedź na
//! ostatnią prośbę (nowa litera unieważnia poprzednią), lista i napisy mają limity.

use hejka_core::contact;
use hejka_xmpp::{Event, Suggestion};
use serde_json::{Value, json};

use super::{Session, u32_arg};

/// Najdłuższy fragment po znaku podpowiedzi (znaki).
pub const MAX_SUGGEST_TEXT: usize = 64;
/// Najwięcej podpowiedzi na liście.
pub const MAX_SUGGESTIONS: usize = 20;
/// Najdłuższa etykieta, tekst do wstawienia i opis (znaki).
pub const MAX_SUGGEST_LABEL: usize = 64;
pub const MAX_SUGGEST_INSERT: usize = 256;
pub const MAX_SUGGEST_DESC: usize = 120;

impl Session {
    /// Prośba okna: `jid` rozmowy albo konferencji, `trigger`, `text`, `request`. Zła – pomijana.
    pub(super) fn suggest_request(&mut self, data: &Value) -> Option<Value> {
        let request = u32_arg(data, "request")?;
        let trigger = data["trigger"].as_str()?;
        if !contact::SUGGEST_TRIGGERS.contains(&trigger) {
            return None;
        }
        let text = data["text"].as_str()?;
        if text.chars().count() > MAX_SUGGEST_TEXT
            || text.chars().any(|c| c.is_control() || c.is_whitespace())
        {
            return None;
        }
        let jid = data["jid"].as_str()?;
        let (key, to) = match self.room_local(jid) {
            Some(_) => self.send_target(jid)?,
            None => ("to", self.local(jid)?.to_owned()),
        };
        self.suggest_pending = Some(request);
        Some(self.event(
            "suggest",
            json!({ key: to, "trigger": trigger, "text": text, "request": request }),
        ))
    }

    /// Akcja `suggestions` (`request`, `items`): tylko na czekającą prośbę.
    pub(super) fn suggestions(&mut self, args: &Value) -> Result<(), String> {
        let request = u32_arg(args, "request").ok_or("brak „request”")?;
        if self.suggest_pending != Some(request) {
            // Odpowiedź spóźniona (okno pyta już o co innego) – bez błędu.
            return Ok(());
        }
        let list = args
            .get("items")
            .and_then(Value::as_array)
            .ok_or("„items”: lista podpowiedzi")?;
        if list.len() > MAX_SUGGESTIONS {
            return Err(format!("„items”: najwyżej {MAX_SUGGESTIONS} podpowiedzi"));
        }
        let mut items = Vec::with_capacity(list.len());
        for it in list {
            let text = |k: &str, max: usize| {
                it.get(k)
                    .and_then(Value::as_str)
                    .map(|t| contact::clean_text(t, max))
                    .unwrap_or_default()
            };
            let label = text("label", MAX_SUGGEST_LABEL);
            let insert = text("insert", MAX_SUGGEST_INSERT);
            if label.is_empty() || insert.is_empty() {
                return Err("podpowiedź: niepuste „label” i „insert”".into());
            }
            items.push(Suggestion {
                label,
                insert,
                description: text("description", MAX_SUGGEST_DESC),
                // Od 0.9.23: obrazek emoji sieci przed etykietą; zły identyfikator – bez obrazka.
                emoji: it
                    .get("emoji")
                    .and_then(Value::as_str)
                    .filter(|e| hejka_core::emoji::valid_id(e))
                    .unwrap_or_default()
                    .to_owned(),
            });
        }
        self.suggest_pending = None;
        self.emit(Event::Suggestions { request, items });
        Ok(())
    }
}
