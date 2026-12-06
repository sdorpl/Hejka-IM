//! Archiwum rozmów: jeden plik JSONL na rozmówcę (albo pokój) w katalogu konta, plus indeks
//! oryginalnych identyfikatorów (`peers.json`). Dopisywanie wiersza na końcu pliku; przepisanie
//! (usunięcie dnia) – atomowo. Odczyt ma limity i pomija uszkodzone wiersze: zepsuty plik
//! archiwum nie blokuje rozmowy ani reszty archiwum.
//!
//! Na podstawie AQQ-RS (`crates/aqq-core/src/archive.rs`), MIT – układ plików, indeks nazw,
//! bezpieczne nazwy plików; daty w czasie lokalnym (strefa podawana przez wołającego).

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};

use chrono::{DateTime, TimeZone};
use serde::{Deserialize, Serialize};

use crate::account::AccountId;
use crate::contact::{self, MAX_MESSAGE};
use crate::store::{self, StoreError};

/// Największy plik jednej rozmowy, jaki wczytujemy w całości.
pub const MAX_PEER_FILE: u64 = 64 * 1024 * 1024;
/// Najdłuższy wiersz pliku (wpis z treścią do 64 KiB po zakodowaniu w JSON).
pub const MAX_LINE: usize = 512 * 1024;
/// Najwięcej wyników wyszukiwania.
pub const MAX_RESULTS: usize = 1000;
/// Najwięcej rozmówców w indeksie konta.
pub const MAX_PEERS: usize = 100_000;

/// Rodzaj rozmowy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Chat,
    /// Czat grupowy (pokój); `sender` – pseudonim w pokoju.
    Room,
}

/// Wpis archiwum.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: u64,
    /// Czas uniksowy (UTC, sekundy).
    pub time: i64,
    pub incoming: bool,
    #[serde(default)]
    pub kind: Kind,
    /// Nadawca: zasób rozmówcy albo pseudonim w pokoju; puste – rozmówca / ja.
    #[serde(default)]
    pub sender: String,
    pub body: String,
}

/// Wiadomość do zapisania.
#[derive(Clone, Copy, Debug)]
pub struct Message<'a> {
    pub kind: Kind,
    pub incoming: bool,
    /// Zasób rozmówcy albo pseudonim w pokoju; puste – rozmówca / ja.
    pub sender: &'a str,
    pub body: &'a str,
    /// Czas uniksowy (UTC, sekundy).
    pub time: i64,
}

/// Rozmówca w archiwum.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PeerSummary {
    pub jid: String,
    pub kind: Kind,
    pub count: usize,
    pub last_time: i64,
}

/// Wynik wyszukiwania.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Hit {
    pub jid: String,
    pub entry: Entry,
}

/// Archiwum wszystkich kont w katalogu `root`.
#[derive(Debug)]
pub struct Archive {
    root: PathBuf,
    /// Następny identyfikator wpisu dla pliku (żeby dopisanie nie czytało całego pliku).
    next_id: BTreeMap<PathBuf, u64>,
}

fn io_err(path: &Path, source: io::Error) -> StoreError {
    StoreError::Io {
        path: path.to_path_buf(),
        source,
    }
}

impl Archive {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            next_id: BTreeMap::new(),
        }
    }

    fn account_dir(&self, account: AccountId) -> PathBuf {
        self.root.join(account.0.to_string())
    }

    fn peer_file(&self, account: AccountId, jid: &str) -> PathBuf {
        self.account_dir(account)
            .join(format!("{}.jsonl", file_key(jid)))
    }

    fn index_file(&self, account: AccountId) -> PathBuf {
        self.account_dir(account).join("peers.json")
    }

    fn load_index(&self, account: AccountId) -> BTreeMap<String, String> {
        store::load_json(&self.index_file(account))
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    /// Dopisuje wiadomość. Treść jest oczyszczana i przycinana do limitu wiadomości.
    pub fn append(
        &mut self,
        account: AccountId,
        jid: &str,
        msg: Message<'_>,
    ) -> Result<Entry, StoreError> {
        let Message {
            kind,
            incoming,
            sender,
            body,
            time,
        } = msg;
        let path = self.peer_file(account, jid);
        let dir = self.account_dir(account);
        fs::create_dir_all(&dir).map_err(|e| io_err(&dir, e))?;
        let id = match self.next_id.get(&path) {
            Some(id) => *id,
            None => read_entries(&path)?.last().map_or(1, |e| e.id + 1),
        };
        let (body, _) = contact::clean_message(body);
        let entry = Entry {
            id,
            time,
            incoming,
            kind,
            sender: contact::clean_text(sender, contact::MAX_NAME),
            body,
        };
        let mut line = serde_json::to_vec(&entry).map_err(|e| StoreError::Corrupt {
            path: path.clone(),
            reason: e.to_string(),
        })?;
        line.push(b'\n');
        let new_file = !path.exists();
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|e| io_err(&path, e))?;
        f.write_all(&line).map_err(|e| io_err(&path, e))?;
        f.sync_data().map_err(|e| io_err(&path, e))?;
        self.next_id.insert(path, id + 1);
        if new_file {
            self.record_peer(account, jid)?;
        }
        Ok(entry)
    }

    fn record_peer(&self, account: AccountId, jid: &str) -> Result<(), StoreError> {
        let key = file_key(jid);
        let mut index = self.load_index(account);
        if index.get(&key).map(String::as_str) == Some(jid) || index.len() >= MAX_PEERS {
            return Ok(());
        }
        index.insert(key, jid.to_owned());
        store::save_json(&self.index_file(account), &index)
    }

    /// Rozmówcy konta, od ostatniej rozmowy.
    pub fn peers(&self, account: AccountId) -> Result<Vec<PeerSummary>, StoreError> {
        let dir = self.account_dir(account);
        let Ok(items) = fs::read_dir(&dir) else {
            return Ok(Vec::new());
        };
        let index = self.load_index(account);
        let mut out = Vec::new();
        for item in items.flatten() {
            let path = item.path();
            if path.extension().and_then(|s| s.to_str()) != Some("jsonl") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let entries = read_entries(&path)?;
            let Some(last) = entries.last() else { continue };
            out.push(PeerSummary {
                jid: index.get(stem).cloned().unwrap_or_else(|| stem.to_owned()),
                kind: last.kind,
                count: entries.len(),
                last_time: last.time,
            });
        }
        out.sort_by(|a, b| b.last_time.cmp(&a.last_time).then(a.jid.cmp(&b.jid)));
        Ok(out)
    }

    /// Wszystkie wpisy rozmowy.
    pub fn messages(&self, account: AccountId, jid: &str) -> Result<Vec<Entry>, StoreError> {
        read_entries(&self.peer_file(account, jid))
    }

    /// Ostatnie `n` wpisów rozmowy (do pokazania w oknie rozmowy).
    pub fn recent(
        &self,
        account: AccountId,
        jid: &str,
        n: usize,
    ) -> Result<Vec<Entry>, StoreError> {
        let mut all = self.messages(account, jid)?;
        let skip = all.len().saturating_sub(n);
        Ok(all.split_off(skip))
    }

    /// Dni rozmowy (`RRRR-MM-DD` w strefie `tz`), od najnowszego.
    pub fn days<Tz: TimeZone>(
        &self,
        account: AccountId,
        jid: &str,
        tz: &Tz,
    ) -> Result<Vec<String>, StoreError> {
        let set: BTreeSet<String> = self
            .messages(account, jid)?
            .iter()
            .map(|e| day_key(e.time, tz))
            .collect();
        Ok(set.into_iter().rev().collect())
    }

    /// Wpisy z jednego dnia (w strefie `tz`).
    pub fn day<Tz: TimeZone>(
        &self,
        account: AccountId,
        jid: &str,
        day: &str,
        tz: &Tz,
    ) -> Result<Vec<Entry>, StoreError> {
        Ok(self
            .messages(account, jid)?
            .into_iter()
            .filter(|e| day_key(e.time, tz) == day)
            .collect())
    }

    /// Szukanie tekstu (bez wielkości liter) w treści i nadawcy; od najnowszych, do [`MAX_RESULTS`].
    pub fn search(
        &self,
        account: AccountId,
        query: &str,
        only: Option<&str>,
    ) -> Result<Vec<Hit>, StoreError> {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return Ok(Vec::new());
        }
        let peers: Vec<String> = match only {
            Some(j) => vec![j.to_owned()],
            None => self.peers(account)?.into_iter().map(|p| p.jid).collect(),
        };
        let mut out = Vec::new();
        for jid in peers {
            for entry in self.messages(account, &jid)? {
                if entry.body.to_lowercase().contains(&needle)
                    || entry.sender.to_lowercase().contains(&needle)
                {
                    out.push(Hit {
                        jid: jid.clone(),
                        entry,
                    });
                }
            }
        }
        out.sort_by_key(|h| std::cmp::Reverse(h.entry.time));
        out.truncate(MAX_RESULTS);
        Ok(out)
    }

    /// Usuwa całą rozmowę.
    pub fn delete_peer(&mut self, account: AccountId, jid: &str) -> Result<(), StoreError> {
        let path = self.peer_file(account, jid);
        self.next_id.remove(&path);
        match fs::remove_file(&path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(io_err(&path, e)),
            _ => Ok(()),
        }
    }

    /// Usuwa jeden dzień rozmowy (przepisanie pliku atomowo).
    pub fn delete_day<Tz: TimeZone>(
        &mut self,
        account: AccountId,
        jid: &str,
        day: &str,
        tz: &Tz,
    ) -> Result<(), StoreError> {
        let path = self.peer_file(account, jid);
        let kept: Vec<Entry> = read_entries(&path)?
            .into_iter()
            .filter(|e| day_key(e.time, tz) != day)
            .collect();
        if kept.is_empty() {
            return self.delete_peer(account, jid);
        }
        let mut body = Vec::new();
        for e in &kept {
            serde_json::to_writer(&mut body, e).map_err(|err| StoreError::Corrupt {
                path: path.clone(),
                reason: err.to_string(),
            })?;
            body.push(b'\n');
        }
        store::write_atomic(&path, &body)
    }

    /// Usuwa archiwum konta (po usunięciu konta – na prośbę użytkownika).
    pub fn delete_account(&mut self, account: AccountId) -> Result<(), StoreError> {
        let dir = self.account_dir(account);
        self.next_id.retain(|p, _| !p.starts_with(&dir));
        match fs::remove_dir_all(&dir) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(io_err(&dir, e)),
            _ => Ok(()),
        }
    }
}

/// Dzień `RRRR-MM-DD` w strefie `tz`.
pub fn day_key<Tz: TimeZone>(time: i64, tz: &Tz) -> String {
    match DateTime::from_timestamp(time, 0) {
        Some(utc) => utc
            .with_timezone(tz)
            .date_naive()
            .format("%Y-%m-%d")
            .to_string(),
        None => "1970-01-01".to_owned(),
    }
}

/// Czy tekst ma postać dnia `RRRR-MM-DD` (granica danych z okna).
pub fn is_day(s: &str) -> bool {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok() && s.len() == 10
}

/// Wczytuje wpisy pliku: brak pliku – pusto; za duży – błąd; uszkodzone wiersze są pomijane.
fn read_entries(path: &Path) -> Result<Vec<Entry>, StoreError> {
    let file = match File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(io_err(path, e)),
    };
    let size = file.metadata().map_err(|e| io_err(path, e))?.len();
    if size > MAX_PEER_FILE {
        return Err(StoreError::TooLarge {
            path: path.to_path_buf(),
            size,
        });
    }
    let mut reader = BufReader::new(file.take(MAX_PEER_FILE));
    let mut out = Vec::new();
    let mut line = Vec::new();
    loop {
        line.clear();
        let n = reader
            .by_ref()
            .take(MAX_LINE as u64 + 1)
            .read_until(b'\n', &mut line)
            .map_err(|e| io_err(path, e))?;
        if n == 0 {
            break;
        }
        if line.len() > MAX_LINE {
            // Za długi wiersz: przewiń do końca wiersza i pomiń.
            let mut rest = Vec::new();
            reader
                .read_until(b'\n', &mut rest)
                .map_err(|e| io_err(path, e))?;
            continue;
        }
        if let Ok(mut e) = serde_json::from_slice::<Entry>(&line) {
            let (body, _) = contact::clean_message(&e.body);
            e.body = body;
            e.sender = contact::clean_text(&e.sender, contact::MAX_NAME);
            if e.body.len() <= MAX_MESSAGE {
                out.push(e);
            }
        }
    }
    Ok(out)
}

/// Bezpieczna nazwa pliku z identyfikatora: czytelna, a przy znakach spoza `[a-z0-9-_.@]` –
/// z sumą FNV-1a, żeby różne identyfikatory nie trafiły do jednego pliku.
pub fn file_key(raw: &str) -> String {
    let mut clean = String::with_capacity(raw.len());
    let mut changed = false;
    for b in raw.bytes().take(200) {
        if b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_' | b'.' | b'@') {
            clean.push(b as char);
        } else {
            clean.push('_');
            changed = true;
        }
    }
    if clean.starts_with('.') {
        clean.insert(0, '_');
        changed = true;
    }
    if raw.len() > 200 || clean.is_empty() || clean == "peers" {
        changed = true;
    }
    if changed {
        let hash = raw.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |acc, b| {
            (acc ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
        format!("{clean}_{hash:016x}")
    } else {
        clean
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir;
    use chrono::{FixedOffset, Utc};

    const A: AccountId = AccountId(1);

    fn msg<'a>(
        kind: Kind,
        incoming: bool,
        sender: &'a str,
        body: &'a str,
        time: i64,
    ) -> Message<'a> {
        Message {
            kind,
            incoming,
            sender,
            body,
            time,
        }
    }

    #[test]
    fn append_list_and_days() {
        let dir = test_dir("archive-basic");
        let mut ar = Archive::new(dir.join("archive"));
        // 2026-12-05 23:30 UTC = 2026-12-06 00:30 w UTC+1.
        let t = 1_796_513_400;
        ar.append(
            A,
            "Ola@hejka.test",
            msg(Kind::Chat, true, "dom", "cześć", t),
        )
        .unwrap();
        let e = ar
            .append(
                A,
                "Ola@hejka.test",
                msg(Kind::Chat, false, "", "hej\u{0}", t + 60),
            )
            .unwrap();
        assert_eq!(e.id, 2);
        assert_eq!(e.body, "hej");
        // Nowa instancja (po restarcie) kontynuuje numerację.
        let mut ar = Archive::new(dir.join("archive"));
        assert_eq!(
            ar.append(A, "Ola@hejka.test", msg(Kind::Chat, true, "", "x", t + 120))
                .unwrap()
                .id,
            3
        );

        let peers = ar.peers(A).unwrap();
        assert_eq!(peers.len(), 1);
        assert_eq!(peers[0].jid, "Ola@hejka.test");
        assert_eq!(peers[0].count, 3);
        assert_eq!(ar.days(A, "Ola@hejka.test", &Utc).unwrap(), ["2026-12-05"]);
        let plus1 = FixedOffset::east_opt(3600).unwrap();
        assert_eq!(
            ar.days(A, "Ola@hejka.test", &plus1).unwrap(),
            ["2026-12-06"]
        );
        assert_eq!(
            ar.day(A, "Ola@hejka.test", "2026-12-06", &plus1)
                .unwrap()
                .len(),
            3
        );
        assert_eq!(ar.recent(A, "Ola@hejka.test", 2).unwrap()[0].id, 2);
        assert!(ar.peers(AccountId(2)).unwrap().is_empty());
    }

    #[test]
    fn search_and_delete() {
        let dir = test_dir("archive-delete");
        let mut ar = Archive::new(dir.join("archive"));
        let day = 86_400;
        ar.append(
            A,
            "a@x.pl",
            msg(Kind::Chat, true, "", "Ala ma kota", 10 * day),
        )
        .unwrap();
        ar.append(A, "a@x.pl", msg(Kind::Chat, true, "", "nic", 11 * day))
            .unwrap();
        ar.append(
            A,
            "pokoj@muc.x.pl",
            msg(Kind::Room, true, "Kot", "miau", 12 * day),
        )
        .unwrap();
        let hits = ar.search(A, "KOT", None).unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].jid, "pokoj@muc.x.pl");
        assert!(ar.search(A, "  ", None).unwrap().is_empty());
        assert_eq!(ar.search(A, "kot", Some("a@x.pl")).unwrap().len(), 1);

        ar.delete_day(A, "a@x.pl", &day_key(10 * day, &Utc), &Utc)
            .unwrap();
        assert_eq!(ar.messages(A, "a@x.pl").unwrap().len(), 1);
        assert_eq!(
            ar.append(A, "a@x.pl", msg(Kind::Chat, false, "", "dalej", 13 * day))
                .unwrap()
                .id,
            3
        );
        ar.delete_peer(A, "a@x.pl").unwrap();
        assert!(ar.messages(A, "a@x.pl").unwrap().is_empty());
        assert_eq!(
            ar.append(A, "a@x.pl", msg(Kind::Chat, false, "", "od nowa", 14 * day))
                .unwrap()
                .id,
            1
        );
        ar.delete_account(A).unwrap();
        assert!(ar.peers(A).unwrap().is_empty());
    }

    #[test]
    fn damaged_lines_are_skipped() {
        let dir = test_dir("archive-damaged");
        let mut ar = Archive::new(dir.join("archive"));
        ar.append(A, "a@x.pl", msg(Kind::Chat, true, "", "pierwsza", 1))
            .unwrap();
        let path = ar.peer_file(A, "a@x.pl");
        let mut f = OpenOptions::new().append(true).open(&path).unwrap();
        f.write_all(b"{to nie json\n").unwrap();
        f.write_all(&vec![b'x'; MAX_LINE + 10]).unwrap();
        f.write_all(b"\n").unwrap();
        f.write_all(b"{\"id\":9,\"time\":2,\"incoming\":true,\"body\":\"ok\\u0007\"}\n")
            .unwrap();
        drop(f);
        let all = ar.messages(A, "a@x.pl").unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[1].body, "ok");
    }

    #[test]
    fn file_keys_are_safe_and_distinct() {
        assert_eq!(file_key("ola@hejka.test"), "ola@hejka.test");
        for bad in ["../x", "a/b", "A@x", ".hidden", "", "peers", "a\\b"] {
            let k = file_key(bad);
            assert!(
                !k.contains('/') && !k.contains('\\') && !k.starts_with('.'),
                "{k}"
            );
        }
        assert_ne!(file_key("A@x"), file_key("B@x"));
        assert_ne!(file_key("a/b"), file_key("a\\b"));
        assert!(file_key(&"a".repeat(5000)).len() < 240);
        assert!(is_day("2026-12-06"));
        assert!(!is_day("2026-12-6") && !is_day("../2026") && !is_day("2026-13-01"));
    }
}
