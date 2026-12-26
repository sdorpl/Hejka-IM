//! Zmiany wiadomości, historia z sieci, stan własny i losowość (API 3, od programu 0.9.4).
//!
//! - Poprawki, wycofania i reakcje w rozmowach – od 0.9.6 także w konferencjach (`room` zamiast
//!   `from`/`to`) – w obie strony (funkcje `corrections`, `retraction`, `reactions`): akcje `message-correct`, `message-retract`, `message-react`
//!   → zdarzenia modelu jak dla XMPP; polecenia okna rozmowy → zdarzenia `correct-message`,
//!   `retract-message`, `react`. Odpowiedzi (`replies`): `reply_to` w `send-message`
//!   i w akcji `message`. Identyfikatory wiadomości – `id` z akcji `message` (przychodzące) albo
//!   z `send-message` (wysłane z programu).
//! - Historia z serwera sieci (`history`): po połączeniu zdarzenie `history-sync` z punktem
//!   ostatniej synchronizacji; akcje `history-message` (do archiwum, bez okna rozmowy)
//!   i `history-done` (nowy punkt).
//! - Stan własny zmieniony w innym programie: akcja `own-status`.
//! - Losowość systemu: akcja `random-get` → zdarzenie `random` (moduł WASM nie ma własnego
//!   źródła; 32 bajty są też w `start` i `connect`).
//!
//! Granica danych: identyfikatory – [`hejka_xmpp::valid_message_id`], treści –
//! [`clean_message`], reakcje – [`hejka_xmpp::clean_reaction`] (do
//! [`hejka_xmpp::MAX_REACTIONS`]), czas – jak wiadomości zaległe, punkt synchronizacji – do
//! [`MAX_SYNC_POINT`] znaków ASCII. Funkcja wyłączona w ustawieniach programu (Ustawienia →
//! Rozmowy) działa jak w XMPP: poprawka przychodzi jako zwykła wiadomość, wycofanie i reakcja
//! są pomijane.

use base64::Engine;
use hejka_core::contact::{self, Availability, clean_message, clean_status};
use hejka_xmpp::{Event, MessageExtra, MessageIds, MessageKind, Outgoing};
use rand_core::RngCore;
use serde_json::{Value, json};

use super::chat_state::{Expires, expires_arg};
use super::{B64, Session, availability, sent_time, str_id, u32_arg};

/// Najdłuższy punkt synchronizacji historii (`history-done`).
pub const MAX_SYNC_POINT: usize = 256;
/// Najwięcej bajtów jednej prośby `random-get`.
pub const MAX_RANDOM: usize = 256;
/// Bajty losowości w `start` i `connect`.
pub const ENTROPY: usize = 32;

/// Bajty z generatora systemu w base64.
pub(super) fn random_b64(len: usize) -> String {
    let mut buf = vec![0u8; len];
    rand_core::OsRng.fill_bytes(&mut buf);
    B64.encode(buf)
}

/// Identyfikator własnej wiadomości w konferencji (`room-send`): `r` i 16 cyfr szesnastkowych
/// z generatora systemu – spełnia [`hejka_xmpp::valid_message_id`].
pub(super) fn new_message_id() -> String {
    let mut buf = [0u8; 8];
    rand_core::OsRng.fill_bytes(&mut buf);
    let hex: String = buf.iter().map(|b| format!("{b:02x}")).collect();
    format!("r{hex}")
}

/// Identyfikator wiadomości z okna (odpowiedź z pokoju) – ten sam warunek co z akcji.
pub(super) fn id_ok(id: &str) -> bool {
    hejka_xmpp::valid_message_id(id)
}

/// Identyfikator wiadomości z akcji (`key`), sprawdzony.
pub(super) fn message_id(args: &Value, key: &str) -> Result<String, String> {
    args.get(key)
        .and_then(Value::as_str)
        .filter(|i| hejka_xmpp::valid_message_id(i))
        .map(str::to_owned)
        .ok_or_else(|| format!("zły „{key}”"))
}

/// Pole `poll` wiadomości (od 0.9.26); zła ankieta nie gubi wiadomości – zostaje jej treść i wpis
/// w dzienniku wtyczki.
pub(super) fn message_poll(plugin: &str, args: &Value) -> Option<Box<hejka_core::poll::Poll>> {
    poll_arg(args).unwrap_or_else(|e| {
        hejka_core::plugin_log::push(plugin, &e);
        None
    })
}

/// Pole `poll` akcji (od 0.9.26).
fn poll_arg(args: &Value) -> Result<Option<Box<hejka_core::poll::Poll>>, String> {
    match args.get("poll") {
        None | Some(Value::Null) => Ok(None),
        Some(p) => hejka_core::poll::parse(p).map(|p| Some(Box::new(p))),
    }
}

impl Session {
    /// Identyfikatory wiadomości z akcji `message` (`id`, API 3): zapamiętane przy wierszu –
    /// do poprawek, wycofań, reakcji i odpowiedzi.
    pub(super) fn message_ids(&self, args: &Value) -> Result<MessageIds, String> {
        if !self.v3() || args.get("id").is_none_or(Value::is_null) {
            return Ok(MessageIds::default());
        }
        let id = message_id(args, "id")?;
        Ok(MessageIds {
            sid: id.clone(),
            mid: id,
        })
    }

    /// Zakresy stylów z pola `styles` (funkcja `formatting`, od 0.9.8) dla oczyszczonej treści
    /// `clean`; `body` – treść po wstawieniu obrazków. Obrazki dopisane na końcu pozycji nie
    /// zmieniają; gdy zmieniły początek, wiadomość idzie bez stylów.
    pub(super) fn styles(
        &self,
        args: &Value,
        clean: &str,
        body: &str,
    ) -> Result<Vec<hejka_core::format::Span>, String> {
        if args.get("styles").is_none_or(Value::is_null) {
            return Ok(Vec::new());
        }
        if !self.v3() || !self.has("formatting") {
            return Err("sieć bez funkcji „formatting” w protocol.features".into());
        }
        let spans = hejka_core::format::from_json(args.get("styles"), clean)?;
        if !self.rooms_on() && spans.iter().any(|s| s.room.is_some()) {
            return Err("zakres stylu „room”: sieć bez funkcji „rooms”".into());
        }
        Ok(if body.starts_with(clean) {
            spans
        } else {
            Vec::new()
        })
    }

    /// Treść do wysłania: w sieci z `formatting` znaczniki pola pisania (`**`, `_`, `__`, `~~`,
    /// `{#rrggbb}`) stają się zakresami stylów; w innych sieciach treść bez zmian.
    pub(super) fn outgoing_styles(&self, body: &str) -> (String, Vec<hejka_core::format::Span>) {
        if self.v3() && self.has("formatting") {
            hejka_core::format::from_markup(body)
        } else {
            (body.to_owned(), Vec::new())
        }
    }

    /// Zdarzenie `send-message`: treść i, w sieci z `formatting`, zakresy stylów.
    pub(super) fn send_message_event(&self, to: &str, body: &str, id: Option<&str>) -> Value {
        let sticker = self.sticker_out(body);
        let (body, styles) = match &sticker {
            Some(_) => (String::new(), Vec::new()),
            None => self.outgoing_styles(body),
        };
        let mut ev = json!({ "to": to, "body": body });
        super::stickers::put(&mut ev, sticker);
        if let Some(id) = id {
            ev["id"] = json!(id);
        }
        if !styles.is_empty() {
            ev["styles"] = hejka_core::format::to_json(&styles);
        }
        ev
    }

    /// Dodatki wiadomości z akcji `message` (API 3): `silent`, `reply_to` (funkcja `replies`)
    /// i zakresy stylów (sprawdzone przez [`Self::styles`]).
    pub(super) fn message_extra(
        &self,
        args: &Value,
        styles: Vec<hejka_core::format::Span>,
    ) -> Result<MessageExtra, String> {
        let mut extra = MessageExtra {
            styles,
            ..MessageExtra::default()
        };
        if !self.v3() {
            return Ok(extra);
        }
        // Od 0.9.21: rodzaj wiadomości i brak możliwości odpowiedzi.
        extra.kind = match args.get("kind") {
            None | Some(Value::Null) => MessageKind::Normal,
            Some(k) => match k.as_str() {
                Some("sms") => MessageKind::Sms,
                Some("system") => MessageKind::System,
                _ => return Err("zły „kind” wiadomości (sms, system)".into()),
            },
        };
        extra.no_reply = args.get("reply").and_then(Value::as_bool) == Some(false);
        extra.nick = args
            .get("nick")
            .and_then(Value::as_str)
            .map(|n| contact::clean_text(n, contact::MAX_NAME))
            .filter(|n| !n.is_empty());
        extra.silent = args.get("silent").and_then(Value::as_bool) == Some(true);
        // Od 0.9.26: szyfrowana przez sieć wtyczki i ankieta.
        extra.encrypted = args.get("encrypted").and_then(Value::as_bool) == Some(true);
        extra.poll = message_poll(&self.cfg.plugin, args);
        extra.expires = expires_arg(args)?.at();
        if self.has("replies")
            && self.extras.replies
            && let Ok(id) = message_id(args, "reply_to")
        {
            extra.reply_to = id;
        }
        Ok(extra)
    }

    /// `reply_to` wiadomości z historii sieci (od 0.9.26; `history-page`, `history-message`) – warunki jak
    /// w `message` i `room-message`; zły identyfikator jest pomijany, wiadomość zostaje. Początek
    /// cytowanej treści program bierze z wiersza `↪ kto: …`, gdy samej wiadomości nie zna.
    pub(super) fn history_reply(&self, args: &Value, room: bool) -> hejka_xmpp::ReplyTo {
        let on = if room {
            self.room_replies()
        } else {
            self.v3() && self.has("replies") && self.extras.replies
        };
        hejka_xmpp::ReplyTo {
            id: on
                .then(|| message_id(args, "reply_to").ok())
                .flatten()
                .unwrap_or_default(),
            text: String::new(),
        }
    }

    /// Rozmowa, której dotyczy zmiana: `from` (od rozmówcy) albo `to` z `sent: true` (własna,
    /// zmieniona w innym programie); od programu 0.9.6 także `room` – konferencja, w której sesja
    /// jest (funkcja `rooms`): wiadomość uczestnika, a z `sent: true` – własna.
    fn change_peer(&self, args: &Value) -> Result<(String, bool), String> {
        let sent = args.get("sent").and_then(Value::as_bool) == Some(true);
        if let Some(room) = args.get("room") {
            self.need("rooms")?;
            let id = room
                .as_str()
                .filter(|r| self.rooms.contains(*r))
                .ok_or("zły „room” – konferencja, w której sesja nie jest")?;
            return Ok((self.room_jid(id), !sent));
        }
        if sent {
            Ok((self.jid(str_id(args, "to")?), false))
        } else {
            Ok((self.jid(str_id(args, "from")?), true))
        }
    }

    /// Własna wiadomość z akcji (od 0.9.26): `to` albo `room` (konferencja, w której sesja jest) i `id`.
    pub(super) fn own_message(&self, args: &Value) -> Result<(String, String), String> {
        let id = message_id(args, "id")?;
        let peer = match args.get("room") {
            None | Some(Value::Null) => self.jid(str_id(args, "to")?),
            Some(_) => {
                let room = str_id(args, "room")?;
                if !(self.rooms_on() && self.rooms.contains(room)) {
                    return Err(format!("sesja nie jest w konferencji „{room}”"));
                }
                self.room_jid(room)
            }
        };
        Ok((peer, id))
    }

    /// `poll-update` (od 0.9.26): nowy stan ankiety wiadomości `id` – adres jak w `message-correct`.
    pub(super) fn poll_update(&self, args: &Value) -> Result<(), String> {
        let (peer, incoming) = self.change_peer(args)?;
        let id = message_id(args, "id")?;
        let poll = poll_arg(args)?.ok_or("brak „poll”")?;
        self.emit(Event::PollChanged {
            peer,
            incoming,
            id,
            poll,
        });
        Ok(())
    }

    pub(super) fn need(&self, feature: &str) -> Result<(), String> {
        if self.has(feature) {
            Ok(())
        } else {
            Err(format!("sieć bez funkcji „{feature}” w protocol.features"))
        }
    }

    /// Akcje zmian wiadomości, historii, stanu własnego i losowości.
    pub(super) fn change_action(&mut self, name: &str, args: &Value) -> Result<(), String> {
        match name {
            "message-correct" => {
                self.need("corrections")?;
                let (peer, incoming) = self.change_peer(args)?;
                let replaces = message_id(args, "id")?;
                let body = args
                    .get("body")
                    .and_then(Value::as_str)
                    .ok_or("brak „body”")?;
                let (clean, truncated) = clean_message(body);
                let clean = super::stickers::defuse(hejka_core::media::plain_media_mark(&clean));
                let body = self.with_stickers(args, super::emoji::listed(args, &clean)?)?;
                if body.trim().is_empty() {
                    if self.v3() && args.get("media").is_some_and(|m| !m.is_null()) {
                        return self.media_filled(peer, incoming, replaces, args);
                    }
                    return Err("pusta poprawka".into());
                }
                // Od 0.9.24: formatowanie nowej treści (wcześniej wiersz tracił style).
                let styles = self.styles(args, &clean, &body)?;
                if self.extras.corrections {
                    self.emit(Event::Corrected {
                        peer,
                        incoming,
                        replaces,
                        body,
                        styles,
                    });
                } else if incoming && args.get("room").is_none() {
                    // Poprawki wyłączone – nowa treść jak zwykła wiadomość (jak w XMPP); w konferencji
                    // pomijana (wiersz uczestnika powstaje tylko z `room-message`).
                    self.emit(Event::Message {
                        from: peer,
                        resource: self.cfg.plugin.clone(),
                        body,
                        truncated,
                        sent: None,
                        ids: MessageIds::default(),
                        extra: MessageExtra {
                            styles,
                            ..MessageExtra::default()
                        },
                    });
                }
            }
            "message-retract" => {
                self.need("retraction")?;
                let (peer, incoming) = self.change_peer(args)?;
                let id = message_id(args, "id")?;
                if self.extras.retraction {
                    self.emit(Event::Retracted { peer, incoming, id });
                }
            }
            "message-react" => {
                self.need("reactions")?;
                let (peer, incoming) = self.change_peer(args)?;
                let id = message_id(args, "id")?;
                let list = args
                    .get("reactions")
                    .and_then(Value::as_array)
                    .ok_or("brak „reactions”")?;
                let mut reactions: Vec<String> = Vec::new();
                for r in list.iter().filter_map(Value::as_str) {
                    if let Some(r) = hejka_xmpp::clean_reaction(r)
                        && !reactions.contains(&r)
                        && reactions.len() < hejka_xmpp::MAX_REACTIONS
                    {
                        reactions.push(r);
                    }
                }
                if self.extras.reactions {
                    self.emit(Event::Reacted {
                        peer,
                        incoming,
                        id,
                        reactions,
                    });
                }
            }
            "history-message" => {
                self.need("history")?;
                let (peer, incoming) = match (args.get("from"), args.get("to")) {
                    (Some(_), None) => (self.jid(str_id(args, "from")?), true),
                    (None, Some(_)) => (self.jid(str_id(args, "to")?), false),
                    _ => return Err("„from” albo „to”".into()),
                };
                let body = args
                    .get("body")
                    .and_then(Value::as_str)
                    .ok_or("brak „body”")?;
                let (body, _) = clean_message(body);
                let body = super::stickers::defuse(body.into());
                // Archiwum programu trzyma sam tekst: style tylko sprawdzone (granica danych).
                self.styles(args, &body, &body)?;
                let body = self.with_stickers(args, super::emoji::listed(args, &body)?)?;
                if body.trim().is_empty() {
                    return Ok(());
                }
                let time = sent_time(args)?.ok_or("zły albo brak „time”")?;
                let expires = expires_arg(args)?;
                if expires == Expires::Past {
                    return Ok(());
                }
                let id = message_id(args, "id")?;
                self.emit(Event::ArchivedMessage {
                    peer,
                    incoming,
                    resource: self.cfg.plugin.clone(),
                    body,
                    time,
                    ids: MessageIds {
                        sid: id.clone(),
                        mid: id,
                    },
                    encrypted: false,
                    read: false,
                    reply: self.history_reply(args, false),
                    expires: expires.at(),
                });
            }
            "history-done" => {
                self.need("history")?;
                let last = match args.get("last") {
                    None | Some(Value::Null) => None,
                    Some(Value::String(l))
                        if !l.is_empty()
                            && l.len() <= MAX_SYNC_POINT
                            && l.bytes().all(|b| b.is_ascii_graphic()) =>
                    {
                        Some(l.clone())
                    }
                    Some(_) => {
                        return Err(format!(
                            "zły „last” (do {MAX_SYNC_POINT} znaków ASCII bez spacji)"
                        ));
                    }
                };
                let ok = args.get("ok").and_then(Value::as_bool).unwrap_or(true);
                self.emit(Event::ArchiveSynced { last, ok });
            }
            "own-status" => {
                let availability = availability(args)?;
                if matches!(availability, Availability::Unavailable) {
                    return Err("„own-status”: stan rozłączony – akcja „connection”".into());
                }
                let status = args
                    .get("description")
                    .and_then(Value::as_str)
                    .map(clean_status)
                    .unwrap_or_default();
                let status = match self.cfg.description_limit {
                    Some(max) => status.chars().take(max).collect(),
                    None => status,
                };
                self.emit(Event::OwnStatus {
                    availability,
                    status,
                });
            }
            "random-get" => {
                let request = u32_arg(args, "request").ok_or("brak „request”")?;
                let len = args
                    .get("len")
                    .and_then(Value::as_u64)
                    .filter(|n| (1..=MAX_RANDOM as u64).contains(n))
                    .ok_or_else(|| format!("„len”: od 1 do {MAX_RANDOM}"))?;
                let ev = self.event(
                    "random",
                    json!({ "request": request, "data": random_b64(len as usize) }),
                );
                self.queue.push_back(ev);
            }
            other => return Err(format!("nieznana akcja „{other}”")),
        }
        Ok(())
    }

    /// Wiadomość rozszerzona z okna rozmowy (`Command::SendExtra`) dla wtyczki API 3.
    pub(super) fn send_extra(
        &mut self,
        to: &str,
        id: Option<String>,
        kind: Outgoing,
    ) -> Option<Value> {
        if !self.v3() {
            // API 1–2: odpowiedź jako zwykła wiadomość, reszta – bez wsparcia sieci.
            return match kind {
                Outgoing::Reply { body, .. } => {
                    let to = self.target(to)?;
                    Some(self.event("send-message", json!({ "to": to, "body": body })))
                }
                _ => None,
            };
        }
        // Konferencja (od 0.9.6): zmiany wiadomości z okna pokoju niosą `room` zamiast `to`.
        let (key, to) = match self.room_local(to) {
            Some(_) => self.send_target(to)?,
            None => ("to", self.target(to)?),
        };
        let id = id.filter(|i| hejka_xmpp::valid_message_id(i));
        let with = |mut ev: Value| {
            ev[key] = json!(to);
            ev
        };
        match kind {
            // Odpowiedzi w konferencjach program nie wysyła (okno pokoju nie ma cytatu).
            Outgoing::Reply { .. } if key == "room" => {
                self.unsupported();
                None
            }
            Outgoing::Reply { body, reply_to, .. } => {
                let mut ev = self.send_message_event(&to, &body, id.as_deref());
                // Sieć bez odpowiedzi – zwykła wiadomość (cytat jest w oknie programu).
                if self.has("replies") {
                    ev["reply_to"] = json!(reply_to);
                }
                Some(self.event("send-message", ev))
            }
            Outgoing::Correction { body, replaces } if self.has("corrections") => Some(self.event(
                "correct-message",
                with({
                    let (body, styles) = self.outgoing_styles(&body);
                    let mut ev = json!({ "id": replaces, "body": body });
                    if !styles.is_empty() {
                        ev["styles"] = hejka_core::format::to_json(&styles);
                    }
                    ev
                }),
            )),
            Outgoing::Retraction { target } if self.has("retraction") => {
                Some(self.event("retract-message", with(json!({ "id": target }))))
            }
            Outgoing::Reactions { target, reactions } if self.has("reactions") => Some(self.event(
                "react",
                with(json!({ "id": target, "reactions": reactions })),
            )),
            // Znacznik „przeczytane” – sieci wtyczek mają `chat-read`.
            Outgoing::Displayed { .. } => None,
            _ => {
                self.unsupported();
                None
            }
        }
    }

    /// Po połączeniu program prosi o wiadomości z serwera od ostatniej synchronizacji.
    pub(super) fn history_sync(&self, after: Option<String>) -> Option<Value> {
        (self.v3() && self.has("history"))
            .then(|| self.event("history-sync", json!({ "after": after })))
    }
}
