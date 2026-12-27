//! Stany rozmów wspólne z siecią (sekcja opisu `chat_state`, od 0.9.34) i termin znikania wiadomości.
//!
//! Te same nazwy i pola w obie strony – zdarzenie, gdy zmienił użytkownik w programie, akcja, gdy zrobił to
//! w innym kliencie sieci (na akcję nie wraca zdarzenie):
//! - `message-hide` (`to` albo `room`, `id`, `sent`) – wiadomość usunięta tylko u siebie,
//! - `chat-mute` (`until`: sekundy od 1970, 0 – wyłączone, -1 – na stałe),
//! - `chat-pin` (`pinned`), `chat-archive` (`archived`).

use hejka_xmpp::{ChatFlag, Event};
use serde_json::{Value, json};

use super::{Session, str_id};

/// Najdalszy termin zniknięcia wiadomości i końca wyciszenia (sekundy od teraz).
const MAX_AHEAD: i64 = 10 * 366 * 24 * 3600;

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Termin zniknięcia wiadomości (`expires`, sekundy od 1970).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Expires {
    /// Zwykła wiadomość.
    Never,
    At(i64),
    /// Już minął – wiadomości nie pokazujemy ani nie zapisujemy.
    Past,
}

impl Expires {
    pub(super) fn at(self) -> Option<i64> {
        match self {
            Self::At(t) => Some(t),
            _ => None,
        }
    }
}

pub(super) fn expires_arg(args: &Value) -> Result<Expires, String> {
    expires_at(args, now())
}

fn expires_at(args: &Value, now: i64) -> Result<Expires, String> {
    match args.get("expires") {
        None | Some(Value::Null) => Ok(Expires::Never),
        Some(v) => match v.as_i64() {
            Some(t) if (1..=now).contains(&t) => Ok(Expires::Past),
            Some(t) if t > now && t <= now + MAX_AHEAD => Ok(Expires::At(t)),
            _ => Err("zły „expires” (sekundy od 1970, do 10 lat naprzód)".into()),
        },
    }
}

/// `until` wyciszenia: 0, -1 albo chwila; miniona – wyłączone.
fn until_arg(args: &Value, now: i64) -> Result<i64, String> {
    match args.get("until").and_then(Value::as_i64) {
        Some(-1) => Ok(-1),
        Some(t) if (0..=now).contains(&t) => Ok(0),
        Some(t) if t > now && t <= now + MAX_AHEAD => Ok(t),
        _ => Err("zły „until” (sekundy od 1970, 0 albo -1)".into()),
    }
}

impl Session {
    fn shares(&self, state: &str) -> bool {
        self.v3() && self.cfg.chat_state.iter().any(|s| s == state)
    }

    /// Adres rozmowy z `to` albo `room`. Konferencja nie musi być otwarta: sieć podaje stany często przed
    /// wejściem do niej.
    fn chat_peer(&self, args: &Value) -> Result<String, String> {
        match (args.get("to"), args.get("room")) {
            (Some(_), None) => Ok(self.jid(str_id(args, "to")?)),
            (None, Some(_)) if self.rooms_on() => Ok(self.room_jid(str_id(args, "room")?)),
            _ => Err("„to” albo „room”".into()),
        }
    }

    /// `message-expires` (`to` albo `room`, `id`, `sent`, `expires`): termin wiadomości, która już jest w rozmowie –
    /// przede wszystkim własnej, wysłanej z programu. Miniony – wiadomość znika od razu.
    pub(super) fn message_expires(&self, args: &Value) -> Result<(), String> {
        let (peer, id) = self.own_message(args)?;
        let incoming = args.get("sent").and_then(Value::as_bool) == Some(false);
        self.emit(match expires_arg(args)? {
            Expires::At(at) => Event::MessageExpires {
                peer,
                incoming,
                id,
                at,
            },
            Expires::Past => Event::MessageHidden { peer, incoming, id },
            Expires::Never => return Err("brak „expires”".into()),
        });
        Ok(())
    }

    pub(super) fn chat_state_action(&mut self, name: &str, args: &Value) -> Result<(), String> {
        let state = match name {
            "message-hide" => "hide",
            "chat-mute" => "mute",
            "chat-pin" => "pin",
            _ => "archive",
        };
        if !self.shares(state) {
            return Err(format!("sieć bez „{state}” w sekcji „chat_state” opisu"));
        }
        let on = |key: &str| {
            args.get(key)
                .and_then(Value::as_bool)
                .ok_or_else(|| format!("brak „{key}”"))
        };
        let flag = match state {
            "hide" => {
                let (peer, id) = self.own_message(args)?;
                let incoming = args.get("sent").and_then(Value::as_bool) != Some(true);
                self.emit(Event::MessageHidden { peer, incoming, id });
                return Ok(());
            }
            "mute" => ChatFlag::Muted(until_arg(args, now())?),
            "pin" => ChatFlag::Pinned(on("pinned")?),
            _ => ChatFlag::Archived(on("archived")?),
        };
        let peer = self.chat_peer(args)?;
        self.emit(Event::ChatFlag { peer, flag });
        Ok(())
    }

    /// Adres z okna jako `to` albo `room` zdarzenia.
    fn state_target(&self, jid: &str) -> Option<(&'static str, String)> {
        match self.room_local(jid) {
            Some(room) => self.rooms_on().then(|| ("room", room.to_owned())),
            None => self.local(jid).map(|id| ("to", id.to_owned())),
        }
    }

    pub(super) fn hide_message(&self, to: &str, id: &str, sent: bool) -> Option<Value> {
        let (key, to) = self.state_target(to).filter(|_| self.shares("hide"))?;
        Some(self.event("message-hide", json!({ key: to, "id": id, "sent": sent })))
    }

    pub(super) fn set_chat_flag(&self, to: &str, flag: ChatFlag) -> Option<Value> {
        let (state, name, field, value) = match flag {
            ChatFlag::Muted(until) => ("mute", "chat-mute", "until", json!(until)),
            ChatFlag::Pinned(on) => ("pin", "chat-pin", "pinned", json!(on)),
            ChatFlag::Archived(on) => ("archive", "chat-archive", "archived", json!(on)),
        };
        let (key, to) = self.state_target(to).filter(|_| self.shares(state))?;
        Some(self.event(name, json!({ key: to, field: value })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_checked() {
        let e = |v: Value| expires_at(&json!({ "expires": v }), 1000);
        assert_eq!(expires_at(&json!({}), 1000), Ok(Expires::Never));
        assert_eq!(e(Value::Null), Ok(Expires::Never));
        assert_eq!(e(json!(1001)), Ok(Expires::At(1001)));
        assert_eq!(e(json!(1000)), Ok(Expires::Past));
        for bad in [
            json!(0),
            json!(-5),
            json!("1001"),
            json!(1.5),
            json!(i64::MAX),
        ] {
            assert!(e(bad.clone()).is_err(), "{bad}");
        }
        let u = |v: Value| until_arg(&json!({ "until": v }), 1000);
        assert_eq!(
            [u(json!(0)), u(json!(-1)), u(json!(999)), u(json!(2000))],
            [Ok(0), Ok(-1), Ok(0), Ok(2000)]
        );
        for bad in [Value::Null, json!(-2), json!("x"), json!(i64::MAX)] {
            assert!(u(bad.clone()).is_err(), "{bad}");
        }
    }
}
