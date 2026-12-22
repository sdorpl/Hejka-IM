//! Dziennik wtyczek: ostatnie wpisy każdej wtyczki w pamięci – do podglądu na stronie dodatku (na Androidzie
//! standardowe wyjście widać tylko przez `adb`). Bez zapisu na dysk; wpisy znikają z końcem programu.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use serde::Serialize;

use crate::contact::clean_text;

/// Wpisy pamiętane dla jednej wtyczki; starsze wypadają.
pub const MAX_ENTRIES: usize = 200;
/// Znaki jednego wpisu.
const MAX_TEXT: usize = 500;
/// Wtyczki z dziennikiem naraz (zabezpieczenie pamięci).
const MAX_PLUGINS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    /// Numer wpisu – rośnie w całym programie (klucz listy w oknie).
    pub id: u64,
    /// Czas ostatniego takiego wpisu (sekundy od 1970).
    pub time: i64,
    pub text: String,
    /// Ile razy z rzędu wpis się powtórzył.
    pub count: u32,
}

#[derive(Default)]
struct Log {
    next: u64,
    plugins: BTreeMap<String, VecDeque<Entry>>,
}

impl Log {
    fn push(&mut self, plugin: &str, text: String, time: i64) {
        if !self.plugins.contains_key(plugin) && self.plugins.len() >= MAX_PLUGINS {
            return;
        }
        let list = self.plugins.entry(plugin.to_owned()).or_default();
        if let Some(last) = list.back_mut()
            && last.text == text
        {
            last.count = last.count.saturating_add(1);
            last.time = time;
            return;
        }
        if list.len() >= MAX_ENTRIES {
            list.pop_front();
        }
        self.next += 1;
        list.push_back(Entry {
            id: self.next,
            time,
            text,
            count: 1,
        });
    }
}

static LOG: LazyLock<Mutex<Log>> = LazyLock::new(Mutex::default);

fn log() -> MutexGuard<'static, Log> {
    LOG.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Wpis wtyczki `plugin`: standardowe wyjście błędów i dziennik w pamięci. Pusty tekst – nic.
pub fn push(plugin: &str, text: &str) {
    let text = clean_text(text, MAX_TEXT);
    if text.is_empty() {
        return;
    }
    eprintln!("Hejka IM: wtyczka {plugin}: {text}");
    log().push(plugin, text, chrono::Utc::now().timestamp());
}

/// Wpisy wtyczki od najstarszego.
pub fn entries(plugin: &str) -> Vec<Entry> {
    log()
        .plugins
        .get(plugin)
        .map(|l| l.iter().cloned().collect())
        .unwrap_or_default()
}

/// Czyści dziennik wtyczki (polecenie użytkownika, usunięcie wtyczki).
pub fn clear(plugin: &str) {
    log().plugins.remove(plugin);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_newest_entries_and_counts_repeats() {
        let mut l = Log::default();
        for i in 0..MAX_ENTRIES + 5 {
            l.push("gg", format!("wpis {i}"), 1);
        }
        l.push("gg", format!("wpis {}", MAX_ENTRIES + 4), 9);
        let list = &l.plugins["gg"];
        assert_eq!(list.len(), MAX_ENTRIES);
        assert_eq!(list[0].text, "wpis 5");
        let last = list.back().unwrap();
        assert_eq!((last.count, last.time), (2, 9));
        assert!(
            list.iter()
                .zip(list.iter().skip(1))
                .all(|(a, b)| a.id < b.id)
        );
    }

    #[test]
    fn number_of_plugins_is_limited() {
        let mut l = Log::default();
        for i in 0..MAX_PLUGINS + 3 {
            l.push(&format!("w{i}"), "x".into(), 1);
        }
        assert_eq!(l.plugins.len(), MAX_PLUGINS);
    }

    #[test]
    fn text_is_cleaned_and_cleared_per_plugin() {
        push(
            "test-dziennik-a",
            &format!("a\nb{}", "x".repeat(MAX_TEXT * 2)),
        );
        push("test-dziennik-a", " \n ");
        push("test-dziennik-b", "c");
        let a = entries("test-dziennik-a");
        assert_eq!(a.len(), 1);
        assert!(a[0].text.starts_with("a b") && a[0].text.chars().count() == MAX_TEXT);
        clear("test-dziennik-a");
        assert!(entries("test-dziennik-a").is_empty());
        assert_eq!(entries("test-dziennik-b").len(), 1);
    }
}
