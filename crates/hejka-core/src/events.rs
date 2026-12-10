//! Inne zdarzenia widoku „Powiadomienia” (etap 11, część C, ponad wzór).
//!
//! Prośba o autoryzację, jej cofnięcie, odebrany plik, zaproszenie do pokoju, „Daj mi znać”
//! (kontakt dostępny) i błąd połączenia konta. Lista do [`MAX_EVENTS`] zdarzeń, starsze niż
//! [`MAX_AGE`] wypadają; zapis atomowy do `events.json` w katalogu danych. Plik jest obcy: przy
//! odczycie sprawdzane są konta, adresy, długości i czasy; uszkodzony plik jest odkładany obok
//! ([`store::load_or_default`]).
//!
//! To samo zdarzenie (konto, rodzaj, adres) nieprzeczytane nie powtarza się – nowsze zastępuje starsze.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::account::AccountId;
use crate::recent::{preview, valid_peer};
use crate::store::{self, Loaded, StoreError};

/// Nazwa pliku w katalogu danych.
pub const FILE: &str = "events.json";
/// Najwięcej zdarzeń.
pub const MAX_EVENTS: usize = 200;
/// Najstarsze zdarzenie (sekundy) – 30 dni.
pub const MAX_AGE: i64 = 30 * 24 * 3600;

/// Rodzaj zdarzenia.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EventKind {
    /// Prośba o autoryzację.
    Auth,
    /// Kontakt odrzucił albo cofnął autoryzację.
    AuthRevoked,
    /// Plik odebrany (pobrany).
    FileDone,
    /// Zaproszenie do pokoju.
    Invite,
    /// „Daj mi znać” – kontakt dostępny.
    Online,
    /// Błąd połączenia konta.
    Error,
}

/// Które rodzaje zdarzeń trafiają do widoku i do licznika (Ustawienia → Powiadomienia; domyślnie
/// wszystkie). Wyłączony rodzaj nie jest zapisywany, a zapisane wcześniej są ukryte i nie liczą się.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EventKinds {
    pub auth: bool,
    pub auth_revoked: bool,
    pub file_done: bool,
    pub invite: bool,
    pub online: bool,
    pub error: bool,
}

impl Default for EventKinds {
    fn default() -> Self {
        Self {
            auth: true,
            auth_revoked: true,
            file_done: true,
            invite: true,
            online: true,
            error: true,
        }
    }
}

impl EventKinds {
    pub fn allows(&self, kind: EventKind) -> bool {
        match kind {
            EventKind::Auth => self.auth,
            EventKind::AuthRevoked => self.auth_revoked,
            EventKind::FileDone => self.file_done,
            EventKind::Invite => self.invite,
            EventKind::Online => self.online,
            EventKind::Error => self.error,
        }
    }
}

/// Zdarzenie.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventEntry {
    pub id: u64,
    pub account: u32,
    pub kind: EventKind,
    /// Adres kontaktu albo pokoju (dla błędu konta – pusty).
    #[serde(default)]
    pub jid: String,
    /// Opis (do [`crate::recent::PREVIEW_LEN`] znaków, bez znaków sterujących).
    #[serde(default)]
    pub text: String,
    /// Hasło pokoju z zaproszenia (tylko zaproszenie; do 256 znaków).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    pub time: i64,
    #[serde(default)]
    pub read: bool,
}

/// Lista zdarzeń, od najnowszego.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Events {
    #[serde(default)]
    items: Vec<EventEntry>,
    #[serde(default)]
    next_id: u64,
}

/// Najdłuższe hasło pokoju z zaproszenia.
const MAX_PASSWORD: usize = 256;

impl Events {
    pub fn load(path: &Path, known: &[AccountId], now: i64) -> Result<Loaded<Self>, StoreError> {
        let mut loaded: Loaded<Self> = store::load_or_default(path)?;
        loaded.value.sanitize(known, now);
        Ok(loaded)
    }

    pub fn save(&self, path: &Path) -> Result<(), StoreError> {
        store::save_json(path, self)
    }

    fn sanitize(&mut self, known: &[AccountId], now: i64) {
        let items = std::mem::take(&mut self.items);
        let mut max_id = 0;
        for mut e in items {
            if self.items.len() >= MAX_EVENTS
                || !known.contains(&AccountId(e.account))
                || (e.kind != EventKind::Error && !valid_peer(&e.jid))
                || (e.kind == EventKind::Error && !e.jid.is_empty())
                || self.items.iter().any(|x| x.id == e.id)
            {
                continue;
            }
            e.time = e.time.clamp(0, now);
            e.text = preview(&e.text);
            if e.kind != EventKind::Invite
                || e.password
                    .as_ref()
                    .is_some_and(|p| p.len() > MAX_PASSWORD || p.chars().any(char::is_control))
            {
                e.password = None;
            }
            max_id = max_id.max(e.id);
            self.items.push(e);
        }
        self.items
            .sort_by(|a, b| b.time.cmp(&a.time).then(b.id.cmp(&a.id)));
        self.next_id = self.next_id.max(max_id);
        self.prune(now);
    }

    /// Usuwa zdarzenia starsze niż [`MAX_AGE`] i ponad [`MAX_EVENTS`]; `true` – coś usunięto.
    pub fn prune(&mut self, now: i64) -> bool {
        let before = self.items.len();
        self.items.retain(|e| now - e.time <= MAX_AGE);
        self.items.truncate(MAX_EVENTS);
        self.items.len() != before
    }

    /// Dodaje zdarzenie (nieprzeczytane); to samo nieprzeczytane (konto, rodzaj, adres) – zastąpione.
    /// Zły adres – pominięte (`None`).
    pub fn add(
        &mut self,
        account: AccountId,
        kind: EventKind,
        jid: &str,
        text: &str,
        password: Option<&str>,
        now: i64,
    ) -> Option<u64> {
        if kind == EventKind::Error {
            if !jid.is_empty() {
                return None;
            }
        } else if !valid_peer(jid) {
            return None;
        }
        self.items
            .retain(|e| e.read || e.account != account.0 || e.kind != kind || e.jid != jid);
        self.next_id += 1;
        let password = password
            .filter(|p| {
                kind == EventKind::Invite
                    && p.len() <= MAX_PASSWORD
                    && !p.chars().any(char::is_control)
            })
            .map(str::to_owned);
        self.items.insert(
            0,
            EventEntry {
                id: self.next_id,
                account: account.0,
                kind,
                jid: jid.to_owned(),
                text: preview(text),
                password,
                time: now,
                read: false,
            },
        );
        self.prune(now);
        Some(self.next_id)
    }

    pub fn items(&self) -> &[EventEntry] {
        &self.items
    }

    pub fn get(&self, id: u64) -> Option<&EventEntry> {
        self.items.iter().find(|e| e.id == id)
    }

    /// Oznacza jako przeczytane; `true` – zmiana.
    pub fn mark_read(&mut self, id: u64) -> bool {
        match self.items.iter_mut().find(|e| e.id == id && !e.read) {
            Some(e) => {
                e.read = true;
                true
            }
            None => false,
        }
    }

    /// Zdarzenie obsłużone gdzie indziej (np. autoryzacja z paska, połączone konto) – przeczytane.
    pub fn mark_read_where(&mut self, account: AccountId, kind: EventKind, jid: &str) -> bool {
        let mut changed = false;
        for e in &mut self.items {
            if !e.read && e.account == account.0 && e.kind == kind && e.jid == jid {
                e.read = true;
                changed = true;
            }
        }
        changed
    }

    /// Wszystkie (albo jednego konta) przeczytane; `true` – zmiana.
    pub fn mark_all_read(&mut self, account: Option<AccountId>) -> bool {
        let mut changed = false;
        for e in &mut self.items {
            if !e.read && account.is_none_or(|a| a.0 == e.account) {
                e.read = true;
                changed = true;
            }
        }
        changed
    }

    pub fn remove(&mut self, id: u64) -> bool {
        let before = self.items.len();
        self.items.retain(|e| e.id != id);
        self.items.len() != before
    }

    /// „Usuń wszystko z widoku” – nieprzeczytane zostają.
    pub fn clear_read(&mut self) -> bool {
        let before = self.items.len();
        self.items.retain(|e| !e.read);
        self.items.len() != before
    }

    pub fn remove_account(&mut self, account: AccountId) -> bool {
        let before = self.items.len();
        self.items.retain(|e| e.account != account.0);
        self.items.len() != before
    }

    pub fn unread(&self) -> usize {
        self.items.iter().filter(|e| !e.read).count()
    }

    /// Nieodczytane zdarzenia rodzajów, które widać.
    pub fn unread_shown(&self, kinds: &EventKinds) -> usize {
        self.items
            .iter()
            .filter(|e| !e.read && kinds.allows(e.kind))
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: AccountId = AccountId(1);
    const NOW: i64 = 1_800_000_000;

    #[test]
    fn add_replaces_unread_duplicate_and_validates() {
        let mut ev = Events::default();
        let a = ev
            .add(A, EventKind::Auth, "ola@hejka.test", "Prośba", None, NOW)
            .unwrap();
        let b = ev
            .add(A, EventKind::Auth, "ola@hejka.test", "Znowu", None, NOW + 1)
            .unwrap();
        assert_ne!(a, b);
        assert_eq!(ev.items().len(), 1);
        assert_eq!(ev.items()[0].text, "Znowu");
        // Przeczytane zostaje, nowe obok.
        assert!(ev.mark_read(b));
        ev.add(
            A,
            EventKind::Auth,
            "ola@hejka.test",
            "Trzecia",
            None,
            NOW + 2,
        );
        assert_eq!(ev.items().len(), 2);
        assert_eq!(ev.unread(), 1);
        // Złe adresy, hasło tylko przy zaproszeniu, opis bez znaków sterujących.
        assert!(
            ev.add(A, EventKind::Online, "zły adres", "", None, NOW)
                .is_none()
        );
        assert!(
            ev.add(A, EventKind::Error, "ola@hejka.test", "", None, NOW)
                .is_none()
        );
        let id = ev
            .add(
                A,
                EventKind::Online,
                "ewa@hejka.test",
                "a\u{7}b",
                Some("x"),
                NOW,
            )
            .unwrap();
        let e = ev.get(id).unwrap();
        assert_eq!(e.password, None);
        assert!(!e.text.contains('\u{7}'));
        let id = ev.add(
            A,
            EventKind::Invite,
            "kawa@conference.hejka.test",
            "",
            Some("tajne"),
            NOW,
        );
        assert_eq!(
            ev.get(id.unwrap()).unwrap().password.as_deref(),
            Some("tajne")
        );
        assert!(
            ev.add(A, EventKind::Error, "", "Złe hasło", None, NOW)
                .is_some()
        );
    }

    #[test]
    fn limits_age_and_read_marks() {
        let mut ev = Events::default();
        ev.add(
            A,
            EventKind::Online,
            "stara@hejka.test",
            "",
            None,
            NOW - MAX_AGE - 10,
        );
        for i in 0..MAX_EVENTS + 5 {
            ev.add(
                A,
                EventKind::Online,
                &format!("k{i}@hejka.test"),
                "",
                None,
                NOW,
            );
        }
        assert_eq!(ev.items().len(), MAX_EVENTS);
        assert!(ev.items().iter().all(|e| e.jid != "stara@hejka.test"));
        assert!(ev.mark_read_where(A, EventKind::Online, "k10@hejka.test"));
        assert!(!ev.mark_read_where(A, EventKind::Auth, "k11@hejka.test"));
        assert!(ev.clear_read());
        assert_eq!(ev.items().len(), MAX_EVENTS - 1);
        assert!(!ev.mark_all_read(Some(AccountId(2))));
        assert!(ev.mark_all_read(None));
        assert_eq!(ev.unread(), 0);
        assert!(ev.remove_account(A));
        assert!(ev.items().is_empty());
    }

    #[test]
    fn load_checks_foreign_file() {
        let dir = std::env::temp_dir().join(format!("hejka-events-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE);
        let json = format!(
            r#"{{"items":[
              {{"id":5,"account":1,"kind":"auth","jid":"ola@hejka.test","text":"ok","time":{NOW}}},
              {{"id":5,"account":1,"kind":"online","jid":"dup@hejka.test","time":{NOW}}},
              {{"id":6,"account":9,"kind":"auth","jid":"obce@hejka.test","time":{NOW}}},
              {{"id":7,"account":1,"kind":"online","jid":"zły adres","time":{NOW}}},
              {{"id":8,"account":1,"kind":"error","jid":"","text":"x","time":{}}},
              {{"id":9,"account":1,"kind":"online","jid":"pass@hejka.test","password":"p","time":{NOW}}}
            ],"next_id":1}}"#,
            NOW + 1000
        );
        std::fs::write(&path, json).unwrap();
        let loaded = Events::load(&path, &[A], NOW).unwrap();
        let ev = loaded.value;
        let ids: Vec<u64> = ev.items().iter().map(|e| e.id).collect();
        assert_eq!(ids, vec![9, 8, 5]);
        assert_eq!(ev.get(8).unwrap().time, NOW);
        assert_eq!(ev.get(9).unwrap().password, None);
        // Nowe numery nie powtarzają starych.
        let mut ev = ev;
        assert_eq!(
            ev.add(A, EventKind::Online, "n@hejka.test", "", None, NOW),
            Some(10)
        );
        // Uszkodzony plik – odłożony obok, pusta lista.
        std::fs::write(&path, "{nie json").unwrap();
        let loaded = Events::load(&path, &[A], NOW).unwrap();
        assert!(loaded.value.items().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn hidden_kinds_do_not_count() {
        let mut e = Events::default();
        e.add(A, EventKind::Online, "ola@x.pl", "", None, NOW)
            .unwrap();
        e.add(A, EventKind::Error, "", "błąd", None, NOW).unwrap();
        let all = EventKinds::default();
        assert_eq!(e.unread_shown(&all), 2);
        let no_online = EventKinds {
            online: false,
            ..all
        };
        assert!(!no_online.allows(EventKind::Online) && no_online.allows(EventKind::Error));
        assert_eq!(e.unread_shown(&no_online), 1);
        // Stary plik ustawień bez pola – wszystkie rodzaje; brakujące pole – włączone.
        let partial: EventKinds = serde_json::from_str(r#"{"invite": false}"#).unwrap();
        assert!(!partial.invite && partial.auth && partial.error);
    }
}
