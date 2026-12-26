//! Stany rozmów wspólne z siecią wtyczki (od 0.9.34): wyciszenie i ukrycie na liście. Osobny plik, bo sieć
//! potrafi podać ich naraz setki – ustawienia programu zapisują się przy każdej zmianie.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::account::AccountId;
use crate::recent::valid_peer;
use crate::store::{self, Loaded, StoreError};

/// Plik w katalogu danych.
pub const FILE: &str = "chat-state.json";

/// Stany, które sieć może uzgadniać (`chat_state` w opisie dodatku): usunięcie wiadomości u siebie,
/// wyciszenie, przypięcie, ukrycie na liście.
pub const NAMES: &[&str] = &["hide", "mute", "pin", "archive"];

/// Najwięcej rozmów jednego konta ze stanem innym niż zwykły.
pub const MAX_PER_ACCOUNT: usize = 5000;

/// Wyciszenie na stałe; 0 – wyłączone, inne – do tej chwili (uniksowy, UTC, s).
pub const FOREVER: i64 = -1;

/// Stan jednej rozmowy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatState {
    #[serde(skip_serializing_if = "is_zero")]
    pub muted: i64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub archived: bool,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

impl ChatState {
    pub fn is_muted(&self, now: i64) -> bool {
        self.muted == FOREVER || self.muted > now
    }
}

/// Stany rozmów wszystkich kont; rozmowy bez wpisu – zwykłe.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatStates {
    /// Konto → adres rozmowy małymi literami → stan.
    accounts: BTreeMap<u32, BTreeMap<String, ChatState>>,
}

impl ChatStates {
    /// Wczytuje plik: bez kont spoza `known`, złych adresów i przedawnionych wyciszeń.
    pub fn load(path: &Path, known: &[AccountId], now: i64) -> Result<Loaded<Self>, StoreError> {
        let mut loaded: Loaded<Self> = store::load_or_default(path)?;
        let all = &mut loaded.value.accounts;
        all.retain(|a, _| known.contains(&AccountId(*a)));
        for chats in all.values_mut() {
            chats.retain(|jid, _| valid_peer(jid));
            while chats.len() > MAX_PER_ACCOUNT {
                chats.pop_last();
            }
        }
        loaded.value.end_mutes(now);
        Ok(loaded)
    }

    pub fn save(&self, path: &Path) -> Result<(), StoreError> {
        store::save_json(path, self)
    }

    pub fn get(&self, account: AccountId, jid: &str) -> ChatState {
        self.accounts
            .get(&account.0)
            .and_then(|m| m.get(&jid.to_lowercase()))
            .copied()
            .unwrap_or_default()
    }

    /// Zmienia stan rozmowy. Zwraca, czy coś się zmieniło; zły adres i rozmowa ponad limit – bez zmian.
    fn edit(&mut self, account: AccountId, jid: &str, f: impl FnOnce(&mut ChatState)) -> bool {
        if !valid_peer(jid) {
            return false;
        }
        let old = self.get(account, jid);
        let mut new = old;
        f(&mut new);
        if new == old {
            return false;
        }
        let key = jid.to_lowercase();
        let chats = self.accounts.entry(account.0).or_default();
        if new == ChatState::default() {
            chats.remove(&key);
        } else if chats.len() < MAX_PER_ACCOUNT || chats.contains_key(&key) {
            chats.insert(key, new);
        } else {
            return false;
        }
        true
    }

    /// Wyciszenie: 0 – wyłączone, [`FOREVER`] – na stałe, inaczej do tej chwili (miniona – wyłączone).
    pub fn set_muted(&mut self, account: AccountId, jid: &str, until: i64, now: i64) -> bool {
        let muted = if until == FOREVER || until > now {
            until
        } else {
            0
        };
        self.edit(account, jid, |s| s.muted = muted)
    }

    pub fn set_archived(&mut self, account: AccountId, jid: &str, on: bool) -> bool {
        self.edit(account, jid, |s| s.archived = on)
    }

    /// Kończy wyciszenia, których czas minął. Zwraca, czy jakieś się skończyło.
    pub fn end_mutes(&mut self, now: i64) -> bool {
        let mut changed = false;
        for chats in self.accounts.values_mut() {
            chats.retain(|_, s| {
                if s.muted != 0 && !s.is_muted(now) {
                    s.muted = 0;
                    changed = true;
                }
                *s != ChatState::default()
            });
        }
        changed
    }

    /// Usunięte konto zabiera swoje stany (jego numer może dostać nowe konto).
    pub fn remove_account(&mut self, account: AccountId) -> bool {
        self.accounts.remove(&account.0).is_some()
    }

    /// Wszystkie rozmowy ze stanem innym niż zwykły.
    pub fn all(&self) -> impl Iterator<Item = (AccountId, &str, ChatState)> {
        self.accounts
            .iter()
            .flat_map(|(a, m)| m.iter().map(|(j, s)| (AccountId(*a), j.as_str(), *s)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: AccountId = AccountId(1);

    #[test]
    fn states_change_once_and_end() {
        let mut s = ChatStates::default();
        assert!(s.set_muted(A, "G1@rooms.siec", 200, 100));
        assert!(!s.set_muted(A, "g1@rooms.siec", 200, 100), "bez zmian");
        assert!(s.set_archived(A, "g1@rooms.siec", true));
        assert!(s.get(A, "g1@rooms.siec").is_muted(199));
        assert!(!s.get(A, "g1@rooms.siec").is_muted(200));
        assert!(!s.end_mutes(199));
        assert!(s.end_mutes(200));
        assert_eq!(s.get(A, "g1@rooms.siec").muted, 0);
        assert!(s.get(A, "g1@rooms.siec").archived, "ukrycie zostaje");
        assert!(s.set_muted(A, "ola@siec", FOREVER, 100));
        assert!(!s.end_mutes(i64::MAX), "na stałe");
        assert!(s.set_muted(A, "ola@siec", 50, 100), "minione – wyłączone");
        assert!(!s.set_muted(A, "zły adres", FOREVER, 100));
        assert!(s.set_archived(A, "g1@rooms.siec", false));
        assert_eq!(s.all().count(), 0, "zwykłe rozmowy bez wpisu");
    }

    #[test]
    fn file_is_cleaned() {
        let dir = crate::test_dir("chat-state");
        let path = dir.join(FILE);
        std::fs::write(
            &path,
            r#"{"accounts":{"1":{"a@s":{"muted":50},"b@s":{"muted":-1},"c@s":{"archived":true},"zły adres":{"muted":-1}},"9":{"a@s":{"muted":-1}}}}"#,
        )
        .unwrap();
        let s = ChatStates::load(&path, &[A], 100).unwrap().value;
        let jids: Vec<&str> = s.all().map(|(_, j, _)| j).collect();
        assert_eq!(jids, ["b@s", "c@s"]);
        s.save(&path).unwrap();
        assert_eq!(ChatStates::load(&path, &[A], 100).unwrap().value, s);
        let mut s = s;
        assert!(s.remove_account(A) && !s.remove_account(A));
    }

    #[test]
    fn limit_keeps_known_chats() {
        let mut s = ChatStates::default();
        for i in 0..MAX_PER_ACCOUNT {
            assert!(s.set_archived(A, &format!("k{i}@s"), true));
        }
        assert!(!s.set_archived(A, "nowy@s", true));
        assert!(s.set_muted(A, "k1@s", FOREVER, 0));
    }
}
