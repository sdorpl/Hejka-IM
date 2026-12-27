//! Archiwum rozmów: jeden plik JSONL na rozmówcę (albo pokój) w katalogu konta, plus indeks
//! oryginalnych identyfikatorów (`peers.json`) i skorowidz bloków plików (`archive-index.json`,
//! moduł `blocks`) – odczyt sięga tylko po potrzebne fragmenty. Dopisywanie wiersza na końcu pliku; przepisanie
//! (usunięcie dnia) – atomowo. Odczyt ma limity i pomija uszkodzone wiersze: zepsuty plik
//! archiwum nie blokuje rozmowy ani reszty archiwum.
//!
//! Na podstawie AQQ-RS (`crates/aqq-core/src/archive.rs`), MIT – układ plików, indeks nazw,
//! bezpieczne nazwy plików; daty w czasie lokalnym (strefa podawana przez wołającego).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use chrono::{DateTime, TimeZone};
use regex::bytes::Regex;
use serde::{Deserialize, Serialize};

use crate::account::AccountId;
use crate::contact::{self, MAX_MESSAGE};
use crate::store::{self, StoreError};

mod blocks;

use blocks::{AccountCache, BLOCK, BLOCKS_FILE, BLOCKS_VERSION, Block, Blocks, BlocksFile};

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
    /// Stały identyfikator nadany przez serwer konta (XEP-0359 `stanza-id`, w archiwum serwera –
    /// identyfikator archiwum); puste – brak.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sid: String,
    /// Identyfikator nadawcy (`origin-id` albo `id` strofy); puste – brak.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mid: String,
    /// Treść poprawiona przez nadawcę (XEP-0308).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub edited: bool,
    /// Wiadomość wycofana przez nadawcę (XEP-0424) – bez treści.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub retracted: bool,
    /// Wiadomość pokoju usunięta przez moderatora (XEP-0425) – powód, może być pusty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moderated: Option<String>,
    /// Wiadomość szyfrowana OMEMO (z zaufanego urządzenia) – kłódka w archiwum i historii rozmowy.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub encrypted: bool,
    /// Odpowiedź na wiadomość o tym identyfikatorze nadawcy (`mid`); puste – zwykła wiadomość.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reply_to: String,
    /// Początek cytowanej wiadomości według nadawcy odpowiedzi – gdy samej wiadomości nie ma w archiwum.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reply_text: String,
    /// Wzmianki konferencji sieci wtyczki w treści (zakresy z `room`, [`crate::format::room_links`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rooms: Vec<crate::format::Span>,
    /// Kiedy wiadomość ma zniknąć (uniksowy, UTC, s; sieć wtyczki, od 0.9.34) – usuwa ją [`Archive::expire`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires: Option<i64>,
}

/// Zmiana zapisanej wiadomości.
#[derive(Clone, Copy, Debug)]
pub enum Amend<'a> {
    /// Nowa treść (poprawka).
    Edit(&'a str),
    /// Wycofanie – treść usunięta, także z wierszy plików tej samej wiadomości (tuż pod nią, bez
    /// identyfikatora).
    Retract,
    /// Usunięcie z pokoju: jak [`Amend::Retract`], ale w obu kierunkach (parametr `incoming` pomijany);
    /// `Some` – przez moderatora, z powodem (może być pusty).
    Remove(Option<&'a str>),
    /// Obrazki doładowane przez sieć wtyczki (od 0.9.11): znaczniki `{image-wait:<nazwa>}` zamienione
    /// według [`crate::media::fill_waiting`]; to nie poprawka – bez znacznika `edited`.
    Fill(&'a [(String, Option<String>)]),
    /// Obrazek odnośnika dosłany przez sieć zastępuje treść (znacznik pliku); nie poprawka, a treść
    /// poprawiona wcześniej zostaje.
    Media(&'a str),
    /// Usunięcie tylko u siebie: wpis i wiersze jego plików znikają bez śladu.
    Hide,
    /// Termin zniknięcia wpisu i wierszy jego plików (sekundy od 1970).
    Expire(i64),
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
    /// Stałe identyfikatory (jak w [`Entry`]); nieprawidłowe są pomijane.
    pub sid: &'a str,
    pub mid: &'a str,
    pub encrypted: bool,
    /// Jak w [`Entry`]; tekst do [`MAX_REPLY_TEXT`] znaków, tylko z prawidłowym `reply_to`.
    pub reply_to: &'a str,
    pub reply_text: &'a str,
    /// Jak w [`Entry`].
    pub rooms: &'a [crate::format::Span],
    /// Jak w [`Entry`].
    pub expires: Option<i64>,
}

/// Terminy znikania wiadomości konta (`<konto>/expiring.json`).
const EXPIRING_FILE: &str = "expiring.json";

/// Najdłuższy zapisywany początek cytowanej wiadomości (znaki).
pub const MAX_REPLY_TEXT: usize = 200;

/// Najdłuższy stały identyfikator wiadomości.
pub const MAX_ID: usize = 128;

/// Stały identyfikator z sieci: 1–[`MAX_ID`] znaków drukowalnych ASCII bez spacji.
pub fn valid_id(id: &str) -> bool {
    (1..=MAX_ID).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_graphic())
}

fn clean_id(id: &str) -> String {
    if valid_id(id) {
        id.to_owned()
    } else {
        String::new()
    }
}

/// Identyfikatory wiadomości już zapisanych w rozmowie – do pomijania dubli z archiwum serwera.
#[derive(Clone, Debug, Default)]
pub struct KnownIds {
    pub sids: std::collections::HashSet<String>,
    pub mids: std::collections::HashSet<String>,
    /// Wpisy bez identyfikatorów (zapisane przed ich wprowadzeniem): kierunek i treść → czasy.
    plain: std::collections::HashMap<(bool, String), Vec<i64>>,
    /// Własne wpisy: treść → czasy ([`KnownIds::take_own`]).
    own: std::collections::HashMap<String, Vec<i64>>,
}

/// Własna wiadomość z archiwum sieci wtyczki to wpis programu o tej samej treści, gdy czas różni się
/// najwyżej o tyle sekund (zegary sieci i programu).
const OWN_WINDOW: i64 = 120;

/// Wpis bez identyfikatorów uznajemy za tę samą wiadomość z archiwum serwera, gdy ma ten sam
/// kierunek i treść, a czas różni się najwyżej o tyle sekund (czas odbioru a czas serwera).
const PLAIN_WINDOW: i64 = 300;

impl KnownIds {
    /// Wiadomość o tych identyfikatorach już jest (`sid` albo `mid` – w tym samym kierunku nie
    /// sprawdzamy: `mid` nadaje nadawca, a nadawca to zawsze ta sama strona).
    pub fn contains(&self, sid: &str, mid: &str) -> bool {
        (!sid.is_empty() && self.sids.contains(sid)) || (!mid.is_empty() && self.mids.contains(mid))
    }

    pub fn insert(&mut self, sid: &str, mid: &str) {
        if valid_id(sid) {
            self.sids.insert(sid.to_owned());
        }
        if valid_id(mid) {
            self.mids.insert(mid.to_owned());
        }
    }

    /// Wiadomość już jest w rozmowie: po identyfikatorach, a wśród starych wpisów bez nich – po
    /// kierunku, treści i czasie.
    pub fn has(&self, m: &Message) -> bool {
        self.contains(m.sid, m.mid)
            || self
                .plain
                .get(&(m.incoming, m.body.to_owned()))
                .is_some_and(|t| t.iter().any(|t| (t - m.time).abs() <= PLAIN_WINDOW))
    }

    /// Własna wiadomość `m` z archiwum sieci wtyczki odpowiada wpisowi programu: sieć zna ją pod
    /// własnym identyfikatorem, a program zapisał ją pod swoim, więc liczy się treść i czas. Każdy
    /// wpis odpowiada najwyżej jednej wiadomości sieci – powtórzone „ok” nie giną.
    pub fn take_own(&mut self, m: &Message) -> bool {
        if m.incoming {
            return false;
        }
        let Some(times) = self.own.get_mut(m.body) else {
            return false;
        };
        let nearest = (0..times.len())
            .min_by_key(|i| (times[*i] - m.time).abs())
            .filter(|i| (times[*i] - m.time).abs() <= OWN_WINDOW);
        nearest.map(|i| times.swap_remove(i)).is_some()
    }

    /// Zapamiętanie zapisanej wiadomości (kolejne kopie z archiwum serwera będą pominięte).
    pub fn add(&mut self, m: &Message) {
        let (sid, mid) = (clean_id(m.sid), clean_id(m.mid));
        if !m.incoming {
            self.own.entry(m.body.to_owned()).or_default().push(m.time);
        }
        if sid.is_empty() && mid.is_empty() {
            self.plain
                .entry((m.incoming, m.body.to_owned()))
                .or_default()
                .push(m.time);
        } else {
            self.insert(&sid, &mid);
        }
    }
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

/// Punkt synchronizacji z archiwum serwera (plik `server-archive.json` konta).
#[derive(Serialize, Deserialize)]
struct SyncPoint {
    last: String,
}

/// Archiwum wszystkich kont w katalogu `root`. Metody biorą `&self`: odczyty nie czekają na siebie
/// ani na zapis, zapisy idą po kolei.
#[derive(Debug)]
pub struct Archive {
    root: PathBuf,
    /// Skorowidze plików ([`Blocks`]) – trzymane krótko, nigdy na czas czytania pliku.
    cache: Mutex<HashMap<AccountId, AccountCache>>,
    /// Zapis (dopisanie, poprawka, usunięcie) – jeden naraz.
    write: Mutex<()>,
    /// Zapis pliku skorowidzów – jeden naraz.
    saving: Mutex<()>,
    /// Pliki dopisane od ostatniego [`Archive::sync`]; `true` – nowy plik (utrwalany też katalog).
    unsynced: Mutex<BTreeMap<PathBuf, bool>>,
    /// Rozmówcy, o których wiadomo, że są w `peers.json`.
    recorded: Mutex<HashSet<PathBuf>>,
    /// Najbliższe zniknięcie wiadomości w plikach rozmów (konto → plik → czas) – jak w [`EXPIRING_FILE`].
    expiring: Mutex<BTreeMap<AccountId, BTreeMap<String, i64>>>,
    /// Docelowa wielkość bloku skorowidza (mniejsza tylko w testach).
    block: u64,
}

fn io_err(path: &Path, source: io::Error) -> StoreError {
    StoreError::Io {
        path: path.to_path_buf(),
        source,
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// Otwarty plik rozmowy ze skorowidzem sprawdzonym na tym właśnie pliku: późniejsza podmiana pliku
/// (poprawka, usunięcie dnia) nie zmienia trwającego odczytu.
struct Opened {
    path: PathBuf,
    file: File,
    index: Arc<Blocks>,
}

impl Opened {
    /// Bajty bloku `i` (blok z wpisami ma ograniczoną wielkość – [`Block::is_sane`]).
    fn raw(&mut self, i: usize) -> Result<Vec<u8>, StoreError> {
        let start: u64 = self.index.blocks[..i].iter().map(|b| b.len).sum();
        let len = self.index.blocks[i].len;
        let mut buf = Vec::with_capacity(len as usize);
        self.file
            .seek(SeekFrom::Start(start))
            .and_then(|_| (&self.file).take(len).read_to_end(&mut buf))
            .map_err(|e| io_err(&self.path, e))?;
        Ok(buf)
    }

    fn entries(&mut self, i: usize) -> Result<Vec<Entry>, StoreError> {
        Ok(self
            .raw(i)?
            .split(|b| *b == b'\n')
            .filter_map(parse)
            .collect())
    }

    /// Bloki z wpisami spełniające warunek, od najnowszego.
    fn newest_first(&self, pick: impl Fn(&Block) -> bool) -> Vec<usize> {
        let blocks = &self.index.blocks;
        let mut order: Vec<usize> = (0..blocks.len())
            .filter(|i| blocks[*i].count > 0 && pick(&blocks[*i]))
            .collect();
        order.sort_by_key(|i| std::cmp::Reverse(blocks[*i].max));
        order
    }
}

/// Wczytana dotąd końcówka rozmowy ([`Archive::newest`]).
struct Newest<'a> {
    /// Wpisy na pewno ostatnie, według czasu (przy równym – w kolejności zapisu).
    lines: &'a [&'a Entry],
    /// Najnowszy czas w niewczytanych blokach; `None` – wczytano wszystko.
    floor: Option<i64>,
}

/// Co zrobić z blokiem przy przepisywaniu pliku ([`Archive::rewrite`]).
enum Part {
    Keep,
    Replace(Vec<u8>),
}

impl Archive {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            cache: Mutex::default(),
            write: Mutex::default(),
            saving: Mutex::default(),
            unsynced: Mutex::default(),
            recorded: Mutex::default(),
            expiring: Mutex::default(),
            block: BLOCK,
        }
    }

    fn account_dir(&self, account: AccountId) -> PathBuf {
        self.root.join(account.0.to_string())
    }

    #[cfg(test)]
    fn peer_file(&self, account: AccountId, jid: &str) -> PathBuf {
        self.key_file(account, &file_key(jid))
    }

    fn key_file(&self, account: AccountId, key: &str) -> PathBuf {
        self.account_dir(account).join(format!("{key}.jsonl"))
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

    /// Skorowidze konta (przy pierwszym użyciu – z pliku).
    fn cached<R>(&self, account: AccountId, f: impl FnOnce(&mut AccountCache) -> R) -> R {
        let mut cache = lock(&self.cache);
        f(cache
            .entry(account)
            .or_insert_with(|| AccountCache::load(&self.account_dir(account).join(BLOCKS_FILE))))
    }

    /// Otwiera plik rozmowy i uzgadnia z nim skorowidz: zwykle wystarcza doczytanie dopisanych
    /// wierszy, a plik zmieniony inaczej niż przez dopisanie jest czytany od nowa.
    fn open(&self, account: AccountId, key: &str) -> Result<Option<Opened>, StoreError> {
        let path = self.key_file(account, key);
        let mut file = match File::open(&path) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(io_err(&path, e)),
        };
        let known = self.cached(account, |c| c.files.get(key).cloned());
        let index = (|| {
            let size = file.metadata()?.len();
            let index = match known {
                Some(i) if i.fits(&mut file, size)? => i,
                _ => Arc::default(),
            };
            if index.len == size {
                return Ok(index);
            }
            let mut longer = Blocks::clone(&index);
            longer.extend(&mut file, self.block)?;
            if longer.len == index.len {
                return Ok(index);
            }
            longer.seal(&mut file)?;
            let longer = Arc::new(longer);
            self.cached(account, |c| c.put(key, Some(longer.clone())));
            Ok(longer)
        })()
        .map_err(|e| io_err(&path, e))?;
        Ok(Some(Opened { path, file, index }))
    }

    /// Dopisuje wiadomość. Treść jest oczyszczana i przycinana do limitu wiadomości.
    ///
    /// Wiersz jest w pliku od razu, ale na dysku na pewno dopiero po [`Archive::sync`] – jedno
    /// utrwalenie wystarcza na wiele dopisanych wiadomości.
    pub fn append(
        &self,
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
            sid,
            mid,
            encrypted,
            reply_to,
            reply_text,
            rooms,
            expires,
        } = msg;
        let _writing = lock(&self.write);
        let key = file_key(jid);
        let path = self.key_file(account, &key);
        let dir = self.account_dir(account);
        fs::create_dir_all(&dir).map_err(|e| io_err(&dir, e))?;
        self.record_peer(account, jid, &path)?;
        if let Some(at) = expires {
            self.note_expiring(account, &key, at)?;
        }
        let opened = self.open(account, &key)?;
        let index = opened.as_ref().map(|o| o.index.clone()).unwrap_or_default();
        let (body, _) = contact::clean_message(body);
        let entry = Entry {
            id: index.last_id.saturating_add(1),
            time,
            incoming,
            kind,
            sender: contact::clean_text(sender, contact::MAX_NAME),
            body,
            sid: clean_id(sid),
            mid: clean_id(mid),
            edited: false,
            retracted: false,
            moderated: None,
            encrypted,
            reply_to: clean_id(reply_to),
            reply_text: if valid_id(reply_to) {
                let short: String = reply_text.chars().take(MAX_REPLY_TEXT).collect();
                contact::clean_message(&short).0
            } else {
                String::new()
            },
            rooms: rooms.to_vec(),
            expires,
        };
        let mut line = Vec::new();
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|e| io_err(&path, e))?;
        // Urwany ostatni wiersz (przerwany zapis): nowy wpis zaczyna się od nowego wiersza, inaczej
        // zginąłby razem z nim.
        let size = f.metadata().map_err(|e| io_err(&path, e))?.len();
        if size > index.len || (size > 0 && !index.newline) {
            line.push(b'\n');
        }
        line.extend(to_line(&path, &entry)?);
        *lock(&self.unsynced).entry(path.clone()).or_default() |= opened.is_none();
        f.write_all(&line).map_err(|e| io_err(&path, e))?;
        Ok(entry)
    }

    /// Utrwala na dysku wszystko, co dopisał [`Archive::append`]. Po błędzie plik czeka na następną
    /// próbę.
    pub fn sync(&self) -> Result<(), StoreError> {
        let paths = std::mem::take(&mut *lock(&self.unsynced));
        let mut result = Ok(());
        for (path, new) in paths {
            if let Err(e) = sync_file(&path, new) {
                if result.is_ok() {
                    result = Err(io_err(&path, e));
                }
                *lock(&self.unsynced).entry(path).or_default() |= new;
            }
        }
        result
    }

    /// Wpis w `peers.json` powstaje przed plikiem rozmowy: przerwany zapis nie zostawia rozmowy
    /// bez identyfikatora.
    fn record_peer(&self, account: AccountId, jid: &str, path: &Path) -> Result<(), StoreError> {
        if lock(&self.recorded).contains(path) {
            return Ok(());
        }
        let key = file_key(jid);
        let mut index = self.load_index(account);
        if index.get(&key).map(String::as_str) != Some(jid) && index.len() < MAX_PEERS {
            index.insert(key, jid.to_owned());
            store::save_json(&self.index_file(account), &index)?;
        }
        lock(&self.recorded).insert(path.to_path_buf());
        Ok(())
    }

    /// Nazwy plików rozmów konta (bez rozszerzenia).
    fn keys(&self, account: AccountId) -> Vec<String> {
        let Ok(items) = fs::read_dir(self.account_dir(account)) else {
            return Vec::new();
        };
        items
            .flatten()
            .map(|item| item.path())
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("jsonl"))
            .filter_map(|p| p.file_stem().and_then(|s| s.to_str()).map(str::to_owned))
            .take(MAX_PEERS)
            .collect()
    }

    /// Rozmówcy konta z nazwą pliku, od ostatniej rozmowy.
    fn peer_files(&self, account: AccountId) -> Result<Vec<(String, PeerSummary)>, StoreError> {
        let names = self.load_index(account);
        let mut out = Vec::new();
        for key in self.keys(account) {
            let Some(opened) = self.open(account, &key)? else {
                continue;
            };
            let index = &opened.index;
            let Some(last_time) = index.last_time() else {
                continue;
            };
            let summary = PeerSummary {
                jid: names.get(&key).unwrap_or(&key).clone(),
                kind: index.last_kind,
                count: index.count(),
                last_time,
            };
            out.push((key, summary));
        }
        out.sort_by(|(_, a), (_, b)| b.last_time.cmp(&a.last_time).then(a.jid.cmp(&b.jid)));
        Ok(out)
    }

    /// Rozmówcy konta, od ostatniej rozmowy (czas najnowszej wiadomości).
    pub fn peers(&self, account: AccountId) -> Result<Vec<PeerSummary>, StoreError> {
        let out = self.peer_files(account)?;
        // Skorowidz tylko przyspiesza: bez zapisu powstanie następnym razem od nowa.
        let _ = self.save_blocks(account);
        Ok(out.into_iter().map(|(_, p)| p).collect())
    }

    /// Zapisuje skorowidze plików wszystkich kont, jeśli się zmieniły (przy zamykaniu programu).
    pub fn save_indexes(&self) -> Result<(), StoreError> {
        let accounts: Vec<AccountId> = lock(&self.cache).keys().copied().collect();
        accounts.into_iter().try_for_each(|a| self.save_blocks(a))
    }

    fn save_blocks(&self, account: AccountId) -> Result<(), StoreError> {
        let _saving = lock(&self.saving);
        let path = self.account_dir(account).join(BLOCKS_FILE);
        let Some(files) = self.cached(account, |c| {
            std::mem::take(&mut c.dirty).then(|| c.files.clone())
        }) else {
            return Ok(());
        };
        let saved = BlocksFile {
            version: BLOCKS_VERSION,
            files,
        };
        let done = serde_json::to_vec(&saved)
            .map_err(|e| corrupt(&path, &e))
            .and_then(|body| store::write_atomic(&path, &body));
        if done.is_err() {
            self.cached(account, |c| c.dirty = true);
        }
        done
    }

    /// Ostatni wpis każdej rozmowy konta – z końca pliku (do [`TAIL_BYTES`]), bez czytania
    /// całości; do odbudowy listy ostatnich rozmów. Plik bez poprawnego wpisu w końcówce jest
    /// pomijany.
    pub fn tails(&self, account: AccountId) -> Result<Vec<(String, Entry)>, StoreError> {
        let names = self.load_index(account);
        let mut out = Vec::new();
        for key in self.keys(account) {
            if let Some(e) = read_tail(&self.key_file(account, &key))? {
                out.push((names.get(&key).unwrap_or(&key).clone(), e));
            }
        }
        out.sort_by(|a, b| b.1.time.cmp(&a.1.time).then(a.0.cmp(&b.0)));
        Ok(out)
    }

    /// Wpisy z bloków spełniających warunek, w kolejności zapisu.
    fn read_blocks(
        &self,
        account: AccountId,
        jid: &str,
        pick: impl Fn(&Block) -> bool,
        mut each: impl FnMut(Entry),
    ) -> Result<(), StoreError> {
        let Some(mut opened) = self.open(account, &file_key(jid))? else {
            return Ok(());
        };
        let mut order = opened.newest_first(pick);
        order.sort_unstable();
        for i in order {
            opened.entries(i)?.into_iter().for_each(&mut each);
        }
        Ok(())
    }

    /// Wszystkie wpisy rozmowy według czasu (wiadomości z archiwum serwera dopisane później stają na
    /// swoim miejscu; przy równym czasie – w kolejności zapisu).
    pub fn messages(&self, account: AccountId, jid: &str) -> Result<Vec<Entry>, StoreError> {
        let mut all = Vec::new();
        self.read_blocks(account, jid, |_| true, |e| all.push(e))?;
        all.sort_by_key(|e| e.time);
        Ok(all)
    }

    /// Czyta rozmowę od najnowszych bloków, aż `done` zwróci wynik. Wiadomości z archiwum serwera są
    /// dopisywane na końcu pliku mimo starszego czasu, więc o kolejności decyduje czas w blokach,
    /// nie miejsce w pliku. Po wczytaniu wszystkiego (`floor` = `None`) `done` musi zwrócić wynik.
    fn newest<R: Default>(
        &self,
        account: AccountId,
        jid: &str,
        pick: impl Fn(&Block) -> bool,
        mut done: impl FnMut(Newest<'_>) -> Option<R>,
    ) -> Result<R, StoreError> {
        let Some(mut opened) = self.open(account, &file_key(jid))? else {
            return Ok(R::default());
        };
        let order = opened.newest_first(pick);
        let mut loaded = BTreeMap::new();
        let mut step = 1;
        loop {
            let from = loaded.len();
            for &i in &order[from..(from + step).min(order.len())] {
                loaded.insert(i, opened.entries(i)?);
            }
            step *= 2;
            let floor = order.get(loaded.len()).map(|i| opened.index.blocks[*i].max);
            let mut lines: Vec<&Entry> = loaded.values().flatten().collect();
            lines.sort_by_key(|e| e.time);
            let unsure = floor.map_or(0, |f| lines.partition_point(|e| e.time <= f));
            let lines = &lines[unsure..];
            if let Some(r) = done(Newest { lines, floor }) {
                return Ok(r);
            }
            if floor.is_none() {
                return Ok(R::default());
            }
        }
    }

    /// Przepisuje plik rozmowy atomowo: `edit` dostaje kolejne bloki i oddaje je zmienione albo nie.
    /// Niezmienione bloki są kopiowane bez rozbioru. `false` – nic się nie zmieniło, plik zostaje.
    /// `clean` – bez bloków niebędących wpisami i bez urwanej końcówki.
    fn rewrite(
        &self,
        account: AccountId,
        jid: &str,
        clean: bool,
        edit: impl FnMut(&Path, &[u8]) -> Result<Part, StoreError>,
    ) -> Result<bool, StoreError> {
        self.rewrite_key(account, &file_key(jid), clean, edit)
    }

    /// [`Archive::rewrite`] pliku o nazwie `key`.
    fn rewrite_key(
        &self,
        account: AccountId,
        key: &str,
        clean: bool,
        mut edit: impl FnMut(&Path, &[u8]) -> Result<Part, StoreError>,
    ) -> Result<bool, StoreError> {
        let Some(mut opened) = self.open(account, key)? else {
            return Ok(false);
        };
        let path = opened.path.clone();
        let old = opened.index.clone();
        let mut changed: BTreeMap<usize, Vec<u8>> = BTreeMap::new();
        for (i, block) in old.blocks.iter().enumerate() {
            if block.count > 0 || block.len <= MAX_LINE as u64 {
                if let Part::Replace(new) = edit(&path, &opened.raw(i)?)? {
                    changed.insert(i, new);
                }
            } else if clean {
                changed.insert(i, Vec::new());
            }
        }
        let size = opened.file.metadata().map_err(|e| io_err(&path, e))?.len();
        if changed.is_empty() && !(clean && size > old.len) {
            return Ok(false);
        }
        let mut index = Blocks::default();
        for (i, block) in old.blocks.iter().enumerate() {
            match changed.get(&i) {
                Some(new) => index.add_lines(new, self.block),
                None => index.blocks.push(*block),
            }
        }
        index.len = index.blocks.iter().map(|b| b.len).sum();
        // Usunięte wpisy: ostatni wpis pliku mógł się zmienić.
        let shorter = index.count() < old.count();
        (index.last_id, index.last_kind) = (old.last_id, old.last_kind);
        if index.count() == 0 && clean {
            drop(opened);
            return self.remove(account, key).map(|()| true);
        }
        let source = &mut opened.file;
        store::write_atomic_with(&path, |out| {
            let mut at = 0;
            for (i, block) in old.blocks.iter().enumerate() {
                match changed.get(&i) {
                    Some(new) => out.write_all(new)?,
                    None => {
                        source.seek(SeekFrom::Start(at))?;
                        io::copy(&mut (&*source).take(block.len), out)?;
                    }
                }
                at += block.len;
            }
            if !clean {
                source.seek(SeekFrom::Start(at))?;
                io::copy(source, out)?;
            }
            Ok(())
        })?;
        drop(opened);
        // Skorowidz nowego pliku; po błędzie odczytu – powstanie od nowa.
        let sealed = File::open(&path).and_then(|mut f| {
            if clean || shorter {
                index.reread_last(&mut f)?;
            }
            index.seal(&mut f)
        });
        self.cached(account, |c| {
            c.put(key, sealed.is_ok().then(|| Arc::new(index)));
        });
        Ok(true)
    }

    /// Zmiana wiadomości o identyfikatorze nadawcy `mid` w kierunku `incoming` (poprawka albo
    /// wycofanie). Plik jest przepisywany atomowo – poprzednia treść nie zostaje na dysku; wiersze,
    /// których nie da się odczytać, zostają bez zmian. `false` – takiej wiadomości nie ma.
    pub fn amend(
        &self,
        account: AccountId,
        jid: &str,
        incoming: bool,
        mid: &str,
        change: Amend<'_>,
    ) -> Result<bool, StoreError> {
        if !valid_id(mid) {
            return Ok(false);
        }
        let _writing = lock(&self.write);
        if let Amend::Expire(at) = change {
            self.note_expiring(account, &file_key(jid), at)?;
        }
        // Identyfikator tak, jak stoi w pliku (JSON).
        let quoted = serde_json::to_string(mid).unwrap_or_default();
        let finder = memchr::memmem::Finder::new(quoted.as_bytes());
        let mut any = false;
        let changed = self.rewrite(account, jid, false, |path, raw| {
            if finder.find(raw).is_none() {
                return Ok(Part::Keep);
            }
            let mut out = Vec::with_capacity(raw.len() + 64);
            // Zmieniona wiadomość albo odpowiedź na nią w tym bloku.
            let mut found = false;
            // Wycofana wiadomość, której wiersze plików właśnie mijamy: (czas, kierunek, nadawca).
            let mut files_of: Option<(i64, bool, String)> = None;
            for line in raw.split_inclusive(|b| *b == b'\n') {
                if let Some((time, incoming, sender)) = &files_of {
                    let file = serde_json::from_slice::<Entry>(line).ok().filter(|e| {
                        e.mid.is_empty()
                            && (e.time, e.incoming) == (*time, *incoming)
                            && e.sender == *sender
                            && (e.retracted || crate::media::MediaMark::parse(&e.body).is_some())
                    });
                    if let Some(mut e) = file {
                        if matches!(change, Amend::Hide) {
                            continue;
                        }
                        if let Amend::Expire(at) = change {
                            e.expires = Some(at);
                        } else {
                            e.body.clear();
                            e.retracted = true;
                        }
                        out.extend(to_line(path, &e)?);
                        continue;
                    }
                    files_of = None;
                }
                let mut entry = finder
                    .find(line)
                    .and_then(|_| serde_json::from_slice::<Entry>(line).ok());
                // Dawna treść nie zostaje w cytacie odpowiedzi; cytat pokaże obecną.
                if let Some(e) = &mut entry
                    && e.mid != mid
                    && e.reply_to == mid
                    && !e.reply_text.is_empty()
                    && !matches!(change, Amend::Fill(_) | Amend::Media(_) | Amend::Expire(_))
                {
                    found = true;
                    e.reply_text.clear();
                    out.extend(to_line(path, e)?);
                    continue;
                }
                let entry = entry.filter(|e| {
                    e.mid == mid
                        && match change {
                            Amend::Remove(_) => true,
                            Amend::Retract | Amend::Hide | Amend::Expire(_) => {
                                e.incoming == incoming
                            }
                            // Późniejsza poprawka nie przywraca usuniętej treści.
                            _ => e.incoming == incoming && !e.retracted,
                        }
                });
                let Some(mut e) = entry else {
                    out.extend_from_slice(line);
                    continue;
                };
                found = true;
                any = true;
                match change {
                    Amend::Hide => {
                        files_of = Some((e.time, e.incoming, e.sender.clone()));
                        continue;
                    }
                    Amend::Expire(at) => {
                        e.expires = Some(at);
                        files_of = Some((e.time, e.incoming, e.sender.clone()));
                    }
                    Amend::Edit(body) => {
                        let (body, _) = contact::clean_message(body);
                        e.body = body;
                        e.rooms.clear();
                        e.edited = true;
                    }
                    Amend::Retract | Amend::Remove(_) => {
                        e.body.clear();
                        e.rooms.clear();
                        e.retracted = true;
                        if let Amend::Remove(Some(reason)) = change {
                            e.moderated = Some(contact::clean_text(reason, contact::MAX_STATUS));
                        }
                        files_of = Some((e.time, e.incoming, e.sender.clone()));
                    }
                    // Treść poprawiona w międzyczasie zostaje.
                    Amend::Media(_) if e.edited => {}
                    Amend::Media(mark) => {
                        e.body = mark.to_owned();
                        e.rooms.clear();
                    }
                    Amend::Fill(filled) => {
                        e.body = crate::media::fill_waiting(&e.body, filled);
                    }
                }
                out.extend(to_line(path, &e)?);
            }
            Ok(if found {
                Part::Replace(out)
            } else {
                Part::Keep
            })
        })?;
        Ok(changed && any)
    }

    fn expiring_file(&self, account: AccountId) -> PathBuf {
        self.account_dir(account).join(EXPIRING_FILE)
    }

    /// Terminy znikania konta (przy pierwszym użyciu – z pliku). Uszkodzony plik: do sprawdzenia są
    /// wszystkie rozmowy.
    fn expiring<R>(
        &self,
        account: AccountId,
        f: impl FnOnce(&mut BTreeMap<String, i64>) -> R,
    ) -> R {
        let mut all = lock(&self.expiring);
        f(all.entry(account).or_insert_with(|| {
            match store::load_json(&self.expiring_file(account)) {
                Ok(m) => m.unwrap_or_default(),
                Err(_) => self.keys(account).into_iter().map(|k| (k, 0)).collect(),
            }
        }))
    }

    /// Zapamiętuje termin przed dopisaniem wiadomości: przerwany zapis nie zostawia jej na zawsze.
    fn note_expiring(&self, account: AccountId, key: &str, at: i64) -> Result<(), StoreError> {
        let changed = self.expiring(account, |m| {
            if m.get(key).is_some_and(|t| *t <= at) {
                return None;
            }
            let mut new = m.clone();
            new.insert(key.to_owned(), at);
            Some(new)
        });
        let Some(new) = changed else { return Ok(()) };
        store::save_json(&self.expiring_file(account), &new)?;
        self.expiring(account, |m| *m = new);
        Ok(())
    }

    /// Czy jakaś wiadomość konta ma już zniknąć – tanie sprawdzenie przed [`Archive::expire`].
    pub fn expire_due(&self, account: AccountId, now: i64) -> bool {
        self.expiring(account, |m| m.values().any(|t| *t <= now))
    }

    /// Usuwa z archiwum wiadomości konta, których termin minął, i ich treść z cytatów odpowiedzi. Wynik –
    /// rozmowy i czasy usuniętych wiadomości.
    pub fn expire(&self, account: AccountId, now: i64) -> Result<Vec<(String, i64)>, StoreError> {
        let _writing = lock(&self.write);
        let due: Vec<String> = self.expiring(account, |m| {
            let due = m.iter().filter(|(_, t)| **t <= now);
            due.map(|(k, _)| k.clone()).collect()
        });
        if due.is_empty() {
            return Ok(Vec::new());
        }
        let names = self.load_index(account);
        let mut gone = Vec::new();
        let mut left: Vec<(String, Option<i64>)> = Vec::new();
        for key in due {
            let jid = names.get(&key).unwrap_or(&key).clone();
            let marked = memchr::memmem::Finder::new(br#""expires":"#);
            let mut next: Option<i64> = None;
            let mut mids: HashSet<String> = HashSet::new();
            self.rewrite_key(account, &key, false, |_, raw| {
                if marked.find(raw).is_none() {
                    return Ok(Part::Keep);
                }
                let mut out = Vec::with_capacity(raw.len());
                for line in raw.split_inclusive(|b| *b == b'\n') {
                    let entry = marked
                        .find(line)
                        .and_then(|_| serde_json::from_slice::<Entry>(line).ok());
                    match entry.as_ref().and_then(|e| Some((e, e.expires?))) {
                        Some((e, at)) if at <= now => {
                            gone.push((jid.clone(), e.time));
                            if !e.mid.is_empty() {
                                mids.insert(e.mid.clone());
                            }
                            continue;
                        }
                        Some((_, at)) => next = Some(next.map_or(at, |n| n.min(at))),
                        None => {}
                    }
                    out.extend_from_slice(line);
                }
                Ok(if out.len() == raw.len() {
                    Part::Keep
                } else {
                    Part::Replace(out)
                })
            })?;
            if !mids.is_empty() {
                self.forget_quotes(account, &key, &mids)?;
            }
            left.push((key, next));
        }
        let new = self.expiring(account, |m| {
            for (key, next) in left {
                match next {
                    Some(at) => m.insert(key, at),
                    None => m.remove(&key),
                };
            }
            m.clone()
        });
        store::save_json(&self.expiring_file(account), &new)?;
        Ok(gone)
    }

    /// Cytaty wiadomości `mids` w odpowiedziach tracą zapisany początek treści.
    fn forget_quotes(
        &self,
        account: AccountId,
        key: &str,
        mids: &HashSet<String>,
    ) -> Result<(), StoreError> {
        let quoted = memchr::memmem::Finder::new(br#""reply_text":"#);
        self.rewrite_key(account, key, false, |path, raw| {
            let mut out = Vec::with_capacity(raw.len());
            let mut found = false;
            for line in raw.split_inclusive(|b| *b == b'\n') {
                let entry = quoted
                    .find(line)
                    .and_then(|_| serde_json::from_slice::<Entry>(line).ok())
                    .filter(|e| mids.contains(&e.reply_to));
                match entry {
                    Some(mut e) => {
                        e.reply_text.clear();
                        found = true;
                        out.extend(to_line(path, &e)?);
                    }
                    None => out.extend_from_slice(line),
                }
            }
            Ok(if found {
                Part::Replace(out)
            } else {
                Part::Keep
            })
        })
        .map(|_| ())
    }

    /// Najnowsza wiadomość o identyfikatorze nadawcy `mid` (cytat wiadomości spoza okna rozmowy).
    pub fn find_message(
        &self,
        account: AccountId,
        jid: &str,
        mid: &str,
    ) -> Result<Option<Entry>, StoreError> {
        Ok(self.find_messages(account, jid, [mid])?.remove(mid))
    }

    /// Jak [`Archive::find_message`] dla wielu identyfikatorów w jednym odczycie pliku.
    pub fn find_messages<'a>(
        &self,
        account: AccountId,
        jid: &str,
        mids: impl IntoIterator<Item = &'a str>,
    ) -> Result<HashMap<String, Entry>, StoreError> {
        let mut found = HashMap::new();
        let wanted: BTreeSet<&str> = mids.into_iter().filter(|m| valid_id(m)).collect();
        if wanted.is_empty() {
            return Ok(found);
        }
        let Some(mut opened) = self.open(account, &file_key(jid))? else {
            return Ok(found);
        };
        // Identyfikator tak, jak stoi w pliku (JSON) – bez rozbioru pozostałych wierszy.
        let mut left: Vec<_> = wanted
            .into_iter()
            .map(|mid| {
                let quoted = serde_json::to_string(mid).unwrap_or_default();
                let finder = memchr::memmem::Finder::new(quoted.as_bytes()).into_owned();
                (mid, finder)
            })
            .collect();
        for i in opened.newest_first(|_| true) {
            let raw = opened.raw(i)?;
            left.retain(|(mid, finder)| {
                // Od wystąpienia do wystąpienia – identyfikator stoi też w odpowiedziach na tę wiadomość.
                let mut newest: Option<Entry> = None;
                let mut from = 0;
                while let Some(at) = finder.find(&raw[from..]).map(|at| from + at) {
                    let start = memchr::memrchr(b'\n', &raw[..at]).map_or(0, |n| n + 1);
                    let end = memchr::memchr(b'\n', &raw[at..]).map_or(raw.len(), |n| at + n);
                    if let Some(e) = parse(&raw[start..end]).filter(|e| e.mid == *mid)
                        && newest.as_ref().is_none_or(|n| e.time >= n.time)
                    {
                        newest = Some(e);
                    }
                    from = end;
                }
                newest.is_none_or(|e| {
                    found.insert((*mid).to_owned(), e);
                    false
                })
            });
            if left.is_empty() {
                break;
            }
        }
        Ok(found)
    }

    /// Identyfikatory wiadomości zapisanych w rozmowie.
    pub fn known_ids(&self, account: AccountId, jid: &str) -> Result<KnownIds, StoreError> {
        let mut known = KnownIds::default();
        self.read_blocks(
            account,
            jid,
            |_| true,
            |e| {
                known.add(&Message {
                    kind: e.kind,
                    incoming: e.incoming,
                    sender: &e.sender,
                    body: &e.body,
                    time: e.time,
                    sid: &e.sid,
                    mid: &e.mid,
                    encrypted: e.encrypted,
                    reply_to: &e.reply_to,
                    reply_text: &e.reply_text,
                    rooms: &e.rooms,
                    expires: e.expires,
                });
            },
        )?;
        Ok(known)
    }

    fn sync_file(&self, account: AccountId) -> PathBuf {
        self.account_dir(account).join("server-archive.json")
    }

    /// Punkt synchronizacji z archiwum serwera (identyfikator ostatniej pobranej wiadomości).
    pub fn sync_point(&self, account: AccountId) -> Option<String> {
        store::load_json::<SyncPoint>(&self.sync_file(account))
            .ok()
            .flatten()
            .map(|p| p.last)
            .filter(|l| valid_id(l))
    }

    /// Zapisuje punkt synchronizacji (atomowo); nieprawidłowy identyfikator – bez zmian. Najpierw
    /// utrwala dopisane wiadomości: punkt nigdy nie wyprzedza tego, co jest na dysku.
    pub fn set_sync_point(&self, account: AccountId, last: &str) -> Result<(), StoreError> {
        if !valid_id(last) {
            return Ok(());
        }
        self.sync()?;
        let dir = self.account_dir(account);
        fs::create_dir_all(&dir).map_err(|e| io_err(&dir, e))?;
        store::save_json(
            &self.sync_file(account),
            &SyncPoint {
                last: last.to_owned(),
            },
        )
    }

    /// Ostatnie `n` wpisów rozmowy (do pokazania w oknie rozmowy).
    pub fn recent(
        &self,
        account: AccountId,
        jid: &str,
        n: usize,
    ) -> Result<Vec<Entry>, StoreError> {
        self.newest(
            account,
            jid,
            |_| true,
            |v| (v.lines.len() >= n || v.floor.is_none()).then(|| last(v.lines, n)),
        )
    }

    /// „Wczytaj ostatnią rozmowę”: ostatnia rozmowa przed czasem `before` (bez – ostatnia w ogóle),
    /// najwyżej `max` wpisów; zob. [`last_conversation`].
    pub fn conversation_before(
        &self,
        account: AccountId,
        jid: &str,
        before: Option<i64>,
        max: usize,
    ) -> Result<Vec<Entry>, StoreError> {
        self.newest(
            account,
            jid,
            |b| before.is_none_or(|t| b.min < t),
            |v| {
                let end = before.map_or(v.lines.len(), |t| v.lines.partition_point(|e| e.time < t));
                let run = last_conversation(&v.lines[..end]);
                // Bez przerwy we wczytanych wpisach rozmowa może zaczynać się wcześniej.
                (run.len() < end || run.len() >= max || v.floor.is_none()).then(|| last(run, max))
            },
        )
    }

    /// Strona najwyżej `max` wpisów tuż przed najstarszym pokazanym wierszem `edge` (bez – od końca
    /// archiwum), od najstarszego; drugi wynik – czy są jeszcze starsze.
    pub fn page_before(
        &self,
        account: AccountId,
        jid: &str,
        edge: Option<&Edge>,
        max: usize,
    ) -> Result<(Vec<Entry>, bool), StoreError> {
        self.newest(
            account,
            jid,
            |b| edge.is_none_or(|e| b.min <= e.time.saturating_add(EDGE_WINDOW)),
            |v| {
                let end = match edge {
                    None => v.lines.len(),
                    Some(e) => match e.by_id(v.lines) {
                        Some(at) => at,
                        None => {
                            let window = if e.has_id() { EDGE_WINDOW } else { 0 };
                            if v.floor.is_some_and(|f| f >= e.time.saturating_sub(window)) {
                                return None;
                            }
                            e.by_time(v.lines)
                        }
                    },
                };
                if end < max && v.floor.is_some() {
                    return None;
                }
                let more = end > max || v.floor.is_some();
                Some((last(&v.lines[..end], max), more))
            },
        )
    }

    /// Dni rozmowy (`RRRR-MM-DD` w strefie `tz`), od najnowszego.
    pub fn days<Tz: TimeZone>(
        &self,
        account: AccountId,
        jid: &str,
        tz: &Tz,
    ) -> Result<Vec<String>, StoreError> {
        let Some(mut opened) = self.open(account, &file_key(jid))? else {
            return Ok(Vec::new());
        };
        let mut set = BTreeSet::new();
        for i in opened.newest_first(|_| true) {
            let block = opened.index.blocks[i];
            let (first, last) = (day_key(block.min, tz), day_key(block.max, tz));
            if first == last && block.max.saturating_sub(block.min) < DAY {
                set.insert(first);
                continue;
            }
            // Kolejne wpisy są zwykle z tej samej minuty albo godziny – dzień liczony raz na minutę.
            let mut minute = None;
            for line in opened.raw(i)?.split(|b| *b == b'\n') {
                if let Some(e) = scan(line)
                    && minute.replace(e.time.div_euclid(60)) != Some(e.time.div_euclid(60))
                {
                    set.insert(day_key(e.time, tz));
                }
            }
        }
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
        let may_hold = |b: &Block| {
            // Czasy spoza lat 1970–9999 nie porównują się jak tekst – wtedy blok jest czytany.
            let plain = DAY..253_402_300_800 - 2 * DAY;
            // Doba zapasu na zmiany czasu w strefie.
            !plain.contains(&b.min)
                || !plain.contains(&b.max)
                || (day_key(b.min - DAY, tz).as_str() <= day
                    && day_key(b.max + DAY, tz).as_str() >= day)
        };
        let mut out = Vec::new();
        self.read_blocks(account, jid, may_hold, |e| {
            if day_key(e.time, tz) == day {
                out.push(e);
            }
        })?;
        out.sort_by_key(|e| e.time);
        Ok(out)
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
        let peers: Vec<(String, String)> = match only {
            Some(j) => vec![(file_key(j), j.to_owned())],
            None => self
                .peer_files(account)?
                .into_iter()
                .map(|(key, p)| (key, p.jid))
                .collect(),
        };
        let sieve = sieve(&needle);
        let mut out: Vec<Found> = Vec::new();
        // Najstarszy wynik, który jeszcze się mieści – starszych bloków nie trzeba czytać.
        let mut oldest = i64::MIN;
        for (n, (key, _)) in peers.iter().enumerate() {
            let Some(mut opened) = self.open(account, key)? else {
                continue;
            };
            for i in opened.newest_first(|_| true) {
                if opened.index.blocks[i].max < oldest {
                    break;
                }
                let raw = opened.raw(i)?;
                candidates(&raw, sieve.as_ref(), |at, line| {
                    if let Some(entry) = parse(line)
                        && (entry.body.to_lowercase().contains(&needle)
                            || entry.sender.to_lowercase().contains(&needle))
                    {
                        out.push(Found {
                            order: (std::cmp::Reverse(entry.time), n, i, at),
                            entry,
                        });
                    }
                });
                if out.len() >= 2 * MAX_RESULTS {
                    out.sort_unstable_by_key(|f| f.order);
                    out.truncate(MAX_RESULTS);
                    oldest = out[MAX_RESULTS - 1].entry.time;
                }
            }
        }
        out.sort_unstable_by_key(|f| f.order);
        out.truncate(MAX_RESULTS);
        Ok(out
            .into_iter()
            .map(|f| Hit {
                jid: peers[f.order.1].1.clone(),
                entry: f.entry,
            })
            .collect())
    }

    /// Usuwa plik rozmowy razem z jego skorowidzem (wołający trzyma `write`).
    fn remove(&self, account: AccountId, key: &str) -> Result<(), StoreError> {
        let path = self.key_file(account, key);
        match fs::remove_file(&path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(io_err(&path, e)),
            _ => {}
        }
        self.cached(account, |c| c.put(key, None));
        // Po usuniętej rozmowie nie zostaje też liczba i czas wiadomości.
        // Błąd nie przeszkadza: rozmowy już nie ma, a skorowidz zapisze się przy następnej okazji.
        if self.account_dir(account).join(BLOCKS_FILE).exists() {
            let _ = self.save_blocks(account);
        }
        Ok(())
    }

    /// Usuwa całą rozmowę.
    pub fn delete_peer(&self, account: AccountId, jid: &str) -> Result<(), StoreError> {
        let _writing = lock(&self.write);
        self.remove(account, &file_key(jid))
    }

    /// Usuwa jeden dzień rozmowy (przepisanie pliku atomowo). Wiersze, których nie da się odczytać,
    /// też znikają – mogły pochodzić z tego dnia.
    pub fn delete_day<Tz: TimeZone>(
        &self,
        account: AccountId,
        jid: &str,
        day: &str,
        tz: &Tz,
    ) -> Result<(), StoreError> {
        let _writing = lock(&self.write);
        self.rewrite(account, jid, true, |_, raw| {
            let mut out = Vec::with_capacity(raw.len());
            for line in raw.split(|b| *b == b'\n') {
                if scan(line).is_some_and(|e| day_key(e.time, tz) != day) {
                    out.extend_from_slice(line);
                    out.push(b'\n');
                }
            }
            Ok(if out == raw {
                Part::Keep
            } else {
                Part::Replace(out)
            })
        })
        .map(|_| ())
    }

    /// Usuwa archiwum konta (po usunięciu konta – na prośbę użytkownika).
    pub fn delete_account(&self, account: AccountId) -> Result<(), StoreError> {
        let _writing = lock(&self.write);
        let _saving = lock(&self.saving);
        let dir = self.account_dir(account);
        lock(&self.cache).remove(&account);
        lock(&self.recorded).retain(|p| !p.starts_with(&dir));
        lock(&self.expiring).remove(&account);
        match fs::remove_dir_all(&dir) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(io_err(&dir, e)),
            _ => Ok(()),
        }
    }
}

/// Utrwala plik na dysku, a przy nowym pliku także katalog. Usunięty w międzyczasie – nic do zrobienia.
fn sync_file(path: &Path, new: bool) -> io::Result<()> {
    // Otwarty do zapisu – Windows inaczej nie utrwali pliku.
    match OpenOptions::new().append(true).open(path) {
        Ok(f) => f.sync_data()?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    }
    #[cfg(unix)]
    if new && let Some(dir) = path.parent() {
        File::open(dir)?.sync_all()?;
    }
    #[cfg(not(unix))]
    let _ = new;
    Ok(())
}

const DAY: i64 = 86_400;

/// Wpis o identyfikatorze pokazanego wiersza ma czas różny od pokazanego najwyżej o tyle sekund
/// (zegary sieci i programu) – dalej [`Archive::page_before`] go nie szuka.
const EDGE_WINDOW: i64 = DAY;

/// Kopia ostatnich `n` wpisów.
fn last(lines: &[&Entry], n: usize) -> Vec<Entry> {
    lines[lines.len().saturating_sub(n)..]
        .iter()
        .map(|e| (*e).clone())
        .collect()
}

fn corrupt(path: &Path, e: &serde_json::Error) -> StoreError {
    StoreError::Corrupt {
        path: path.to_path_buf(),
        reason: e.to_string(),
    }
}

fn to_line(path: &Path, e: &Entry) -> Result<Vec<u8>, StoreError> {
    let mut line = serde_json::to_vec(e).map_err(|e| corrupt(path, &e))?;
    line.push(b'\n');
    Ok(line)
}

/// Wpis z wiersza pliku; uszkodzony albo za długi – `None`.
fn parse(line: &[u8]) -> Option<Entry> {
    if line.is_empty() || line.len() > MAX_LINE {
        return None;
    }
    let mut e = serde_json::from_slice::<Entry>(line).ok()?;
    e.body = contact::clean_message(&e.body).0;
    e.sender = contact::clean_text(&e.sender, contact::MAX_NAME);
    Some(e)
}

/// Jak [`Entry`], ale bez kopiowania tekstów – do liczenia wpisów i czasów. Te same pola i wartości
/// domyślne, więc poprawne są dokładnie te same wiersze.
#[derive(Deserialize)]
#[allow(dead_code)] // pola tylko sprawdzane
struct Scanned<'a> {
    id: u64,
    time: i64,
    incoming: bool,
    #[serde(default)]
    kind: Kind,
    #[serde(default, borrow)]
    sender: Cow<'a, str>,
    #[serde(borrow)]
    body: Cow<'a, str>,
    #[serde(default, borrow)]
    sid: Cow<'a, str>,
    #[serde(default, borrow)]
    mid: Cow<'a, str>,
    #[serde(default)]
    edited: bool,
    #[serde(default)]
    retracted: bool,
}

fn scan(line: &[u8]) -> Option<Scanned<'_>> {
    if line.is_empty() || line.len() > MAX_LINE {
        return None;
    }
    serde_json::from_slice(line).ok()
}

/// Znaleziony wpis z miejscem na liście wyników: od najnowszego, a przy równym czasie według
/// rozmówcy i kolejności zapisu.
struct Found {
    order: (std::cmp::Reverse<i64>, usize, usize, usize),
    entry: Entry,
}

/// Sito szukania: wyrażenie pasujące do każdego wiersza, w którym może być `needle` (małymi
/// literami). Szukanie w surowych bajtach jest wielokrotnie szybsze niż rozbiór każdego wiersza.
/// Przepuszcza też wiersze z zapisem `\uXXXX` i `\/` oraz z „İ” (jedyna litera, której mała
/// postać ma dwa znaki). `None` – tekst ze znakami zapisywanymi w JSON inaczej: bez sita.
fn sieve(needle: &str) -> Option<Regex> {
    if needle.contains(['"', '\\']) || needle.contains(char::is_control) {
        return None;
    }
    // Wielka postać dopisana wprost: tablice liter biblioteki bywają starsze niż w Ruście.
    let mut text = String::new();
    for c in needle.chars() {
        let low = regex::escape(c.encode_utf8(&mut [0; 4]));
        let mut upper = c.to_uppercase();
        match (upper.next(), upper.next()) {
            (Some(u), None) if !c.is_ascii() && u != c => text.push_str(&format!("(?:{low}|{u})")),
            _ => text.push_str(&low),
        }
    }
    Regex::new(&format!(r"(?i:{text})|İ|\\u|\\/")).ok()
}

/// Wiersze bloku, które przepuszcza sito (bez sita – wszystkie), z miejscem w bloku.
fn candidates(raw: &[u8], sieve: Option<&Regex>, mut each: impl FnMut(usize, &[u8])) {
    let mut at = 0;
    while at < raw.len() {
        if let Some(re) = sieve {
            let Some(m) = re.find_at(raw, at) else { return };
            at = memchr::memrchr(b'\n', &raw[at..m.start()]).map_or(at, |p| at + p + 1);
        }
        let end = memchr::memchr(b'\n', &raw[at..]).map_or(raw.len(), |p| at + p);
        each(at, &raw[at..end]);
        at = end + 1;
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

/// Ile bajtów z końca pliku czyta [`Archive::tails`].
pub const TAIL_BYTES: u64 = 64 * 1024;

/// Najnowszy (wg czasu) poprawny wpis z końcówki pliku.
fn read_tail(path: &Path) -> Result<Option<Entry>, StoreError> {
    let mut file = match File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io_err(path, e)),
    };
    let size = file.metadata().map_err(|e| io_err(path, e))?.len();
    let start = size.saturating_sub(TAIL_BYTES);
    file.seek(SeekFrom::Start(start))
        .map_err(|e| io_err(path, e))?;
    let mut buf = Vec::new();
    file.take(TAIL_BYTES)
        .read_to_end(&mut buf)
        .map_err(|e| io_err(path, e))?;
    let mut lines = buf.split(|b| *b == b'\n');
    if start > 0 {
        // Pierwszy kawałek to zwykle koniec przeciętego wiersza.
        lines.next();
    }
    let best = lines
        .filter_map(|l| serde_json::from_slice::<Entry>(l).ok())
        .filter(|e| e.body.len() <= MAX_MESSAGE)
        .max_by_key(|e| e.time)
        .map(|mut e| {
            e.body = contact::clean_message(&e.body).0;
            e.sender = contact::clean_text(&e.sender, contact::MAX_NAME);
            e
        });
    Ok(best)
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

/// Najstarszy wiersz pokazany w oknie rozmowy – granica strony archiwum ([`Archive::page_before`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Edge {
    pub time: i64,
    pub incoming: bool,
    /// Identyfikatory jak w [`Entry`]; puste – brak.
    pub sid: String,
    pub mid: String,
    /// Ile pokazanych wierszy ma ten sam czas: tyle wpisów z tej sekundy już widać, wcześniejsze
    /// z niej należą do strony.
    pub same_time: usize,
}

impl Edge {
    fn has_id(&self) -> bool {
        !self.sid.is_empty() || !self.mid.is_empty()
    }

    /// Miejsce granicy we wpisach ułożonych według czasu – po identyfikatorze.
    fn by_id(&self, lines: &[&Entry]) -> Option<usize> {
        lines.iter().rposition(|e| {
            e.incoming == self.incoming
                && ((!self.sid.is_empty() && e.sid == self.sid)
                    || (!self.mid.is_empty() && e.mid == self.mid))
        })
    }

    /// Miejsce granicy po czasie (gdy nie ma wpisu o tym identyfikatorze).
    fn by_time(&self, lines: &[&Entry]) -> usize {
        let first = lines.partition_point(|e| e.time < self.time);
        let last = lines.partition_point(|e| e.time <= self.time);
        last.saturating_sub(self.same_time).max(first)
    }
}

/// Przerwa (sekundy), od której zaczyna się nowa rozmowa – jak wzór: 30 minut między wiadomościami.
pub const CONVERSATION_GAP: i64 = 30 * 60;

/// Ostatnia rozmowa z wpisów (od najstarszego): końcowy ciąg bez przerwy ≥ [`CONVERSATION_GAP`].
fn last_conversation<'a, 'b>(entries: &'a [&'b Entry]) -> &'a [&'b Entry] {
    let mut start = entries.len();
    while start > 0 {
        if start < entries.len()
            && entries[start].time.saturating_sub(entries[start - 1].time) >= CONVERSATION_GAP
        {
            break;
        }
        start -= 1;
    }
    &entries[start..]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir;
    use chrono::{FixedOffset, Utc};
    use std::io::{BufRead, BufReader};

    const A: AccountId = AccountId(1);

    /// Wszystkie wpisy pliku po kolei, bez skorowidza – wzorzec dla szybkich odczytów.
    fn read_entries(path: &Path) -> Result<Vec<Entry>, StoreError> {
        let file = match File::open(path) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(io_err(path, e)),
        };
        let mut reader = BufReader::new(file);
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
            sid: "",
            mid: "",
            encrypted: false,
            reply_to: "",
            reply_text: "",
            rooms: &[],
            expires: None,
        }
    }

    #[test]
    fn previous_conversations_split_on_half_hour_gap() {
        let dir = test_dir("archive-conversations");
        let ar = Archive::new(dir.join("archive"));
        // Dwie rozmowy: 0–1700 s (przerwy < 30 min) i 5000–5100 s.
        for (t, body) in [(0, "a"), (900, "b"), (1700, "c"), (5000, "d"), (5100, "e")] {
            ar.append(A, "ola@x", msg(Kind::Chat, t % 2 == 0, "", body, t))
                .unwrap();
        }
        let bodies = |v: Vec<Entry>| v.into_iter().map(|e| e.body).collect::<Vec<_>>();
        let last = ar.conversation_before(A, "ola@x", None, 100).unwrap();
        assert_eq!(bodies(last), ["d", "e"]);
        let prev = ar.conversation_before(A, "ola@x", Some(5000), 100).unwrap();
        assert_eq!(bodies(prev), ["a", "b", "c"]);
        // Limit wierszy – najnowsze z rozmowy; przed pierwszą – nic.
        let prev = ar.conversation_before(A, "ola@x", Some(5000), 2).unwrap();
        assert_eq!(bodies(prev), ["b", "c"]);
        assert!(
            ar.conversation_before(A, "ola@x", Some(0), 100)
                .unwrap()
                .is_empty()
        );
        assert!(
            ar.conversation_before(A, "ewa@x", None, 100)
                .unwrap()
                .is_empty()
        );
        // Pusta lista – pusta rozmowa.
        assert_eq!(last_conversation(&[]).len(), 0);
    }

    #[test]
    fn hidden_message_leaves_no_trace() {
        let dir = test_dir("archive-hide");
        let ar = Archive::new(&dir);
        let a = AccountId(1);
        let put = |mid: &str, body: &str, incoming: bool| {
            let m = Message {
                mid,
                ..msg(Kind::Chat, incoming, "", body, 100)
            };
            ar.append(a, "ola@s", m).unwrap();
        };
        put("a", "pierwsza", true);
        put("b", "tajna", true);
        // Plik tej samej wiadomości – wiersz pod nią, bez identyfikatora.
        put("", "{media:x}", true);
        put("b", "własna o tym samym identyfikatorze", false);
        assert!(!ar.amend(a, "ola@s", true, "brak", Amend::Hide).unwrap());
        assert!(ar.amend(a, "ola@s", true, "b", Amend::Hide).unwrap());
        let left = ar.messages(a, "ola@s").unwrap();
        assert!(!left.iter().any(|e| e.incoming && e.mid == "b"));
        assert!(left.iter().any(|e| !e.incoming && e.mid == "b"));
        let raw = std::fs::read_to_string(ar.peer_file(a, "ola@s")).unwrap();
        assert!(!raw.contains("tajna"));
        assert_eq!(ar.peers(a).unwrap()[0].count, left.len());
        // Dopisywanie po usunięciu działa, także po usunięciu ostatniej.
        assert!(ar.amend(a, "ola@s", false, "b", Amend::Hide).unwrap());
        put("c", "następna", true);
        assert_eq!(ar.messages(a, "ola@s").unwrap().last().unwrap().mid, "c");
    }

    #[test]
    fn expired_messages_are_removed_also_after_restart() {
        let dir = test_dir("archive-expire");
        let a = AccountId(1);
        let put = |ar: &Archive, jid: &str, mid: &str, reply_to: &str, expires: Option<i64>| {
            let m = Message {
                mid,
                expires,
                reply_to,
                reply_text: if reply_to.is_empty() { "" } else { "znika" },
                ..msg(Kind::Chat, true, "", mid, 100)
            };
            ar.append(a, jid, m).unwrap();
        };
        let ar = Archive::new(&dir);
        put(&ar, "ola@s", "znika-1", "", Some(200));
        put(&ar, "ola@s", "zostaje", "znika-1", None);
        put(&ar, "ola@s", "znika-2", "", Some(300));
        put(&ar, "jan@s", "znika-3", "", Some(400));
        put(&ar, "bez@s", "zwykła", "", None);
        ar.sync().unwrap();
        drop(ar);

        let ar = Archive::new(&dir);
        assert!(!ar.expire_due(a, 199) && ar.expire(a, 199).unwrap().is_empty());
        assert!(ar.expire_due(a, 200));
        assert_eq!(ar.expire(a, 200).unwrap(), [("ola@s".to_owned(), 100)]);
        let mids = |jid: &str| -> Vec<String> {
            let all = ar.messages(a, jid).unwrap();
            all.into_iter().map(|e| e.mid).collect()
        };
        assert_eq!(mids("ola@s"), ["zostaje", "znika-2"]);
        assert_eq!(ar.messages(a, "ola@s").unwrap()[0].reply_text, "");
        assert!(!ar.expire_due(a, 299), "następny termin z pliku rozmowy");
        assert_eq!(ar.expire(a, 500).unwrap().len(), 2);
        assert!(mids("jan@s").is_empty() && mids("ola@s") == ["zostaje"]);
        assert!(!ar.expire_due(a, i64::MAX));

        // Termin podany po zapisie (własna wiadomość): wpis i wiersz jego pliku, cytat bez zmian.
        let own = |mid: &str, body: &str| {
            let m = msg(Kind::Chat, false, "", body, 700);
            ar.append(a, "ewa@s", Message { mid, ..m }).unwrap();
        };
        own("w1", "tekst");
        own("", "{media:0123456789abcdef0123456789abcdef01234567.png}");
        own("w2", "druga");
        assert!(
            !ar.amend(a, "ewa@s", true, "w1", Amend::Expire(800))
                .unwrap()
        );
        assert!(
            ar.amend(a, "ewa@s", false, "w1", Amend::Expire(800))
                .unwrap()
        );
        assert_eq!(ar.expire(a, 799).unwrap().len(), 0);
        assert_eq!(ar.expire(a, 800).unwrap().len(), 2);
        assert_eq!(mids("ewa@s"), ["w2"]);

        // Uszkodzona lista terminów – sprawdzane są wszystkie rozmowy.
        put(&ar, "ola@s", "znika-4", "", Some(600));
        drop(ar);
        std::fs::write(dir.join("1").join(EXPIRING_FILE), "{").unwrap();
        let ar = Archive::new(&dir);
        assert!(ar.expire(a, 550).unwrap().is_empty());
        assert!(!ar.expire_due(a, 599) && ar.expire_due(a, 600));
        assert_eq!(ar.expire(a, 600).unwrap().len(), 1);
    }

    #[test]
    fn message_is_found_by_sender_id() {
        let dir = test_dir("archive-find-message");
        let ar = Archive::new(dir.join("archive"));
        for i in 0..2000 {
            let (mid, body) = (format!("m{i}"), format!("treść {i} \"m7\""));
            let mut m = msg(Kind::Chat, true, "", &body, i);
            m.mid = &mid;
            ar.append(A, "ola@x", m).unwrap();
        }
        let find = |jid: &str, mid: &str| ar.find_message(A, jid, mid).unwrap().map(|e| e.time);
        assert_eq!(find("ola@x", "m7"), Some(7));
        assert_eq!(find("ola@x", "m1999"), Some(1999));
        assert_eq!(find("ola@x", "m2000"), None);
        assert_eq!(find("ola@x", ""), None);
        assert_eq!(find("ewa@x", "m7"), None);
    }

    #[test]
    fn replies_are_stored_and_forget_changed_quotes() {
        let dir = test_dir("archive-replies");
        let ar = Archive::new(dir.join("archive"));
        let put = |mid: &str, body: &str, to: &str, text: &str, time: i64| {
            let mut m = msg(Kind::Chat, true, "", body, time);
            (m.mid, m.reply_to, m.reply_text) = (mid, to, text);
            ar.append(A, "ola@x", m).unwrap();
        };
        put("m1", "tajne", "", "", 1);
        put("m2", "tak", "m1", "tajne", 2);
        put("m3", "nie", "zły id", "tajne", 3);
        put("m4", "też", "obcy", &"x".repeat(500), 4);
        let all = Archive::new(dir.join("archive"))
            .messages(A, "ola@x")
            .unwrap();
        let replies: Vec<_> = all
            .iter()
            .map(|e| (e.reply_to.as_str(), e.reply_text.chars().count()))
            .collect();
        assert_eq!(
            replies,
            [("", 0), ("m1", 5), ("", 0), ("obcy", MAX_REPLY_TEXT)]
        );
        let found = ar.find_messages(A, "ola@x", ["m1", "m2", "obcy"]).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found["m1"].body, "tajne");
        // Wycofana: treść znika także z cytatu w odpowiedzi, wskazanie zostaje.
        assert!(ar.amend(A, "ola@x", true, "m1", Amend::Retract).unwrap());
        let all = ar.messages(A, "ola@x").unwrap();
        assert_eq!(
            (all[1].body.as_str(), all[1].reply_to.as_str()),
            ("tak", "m1")
        );
        let raw = fs::read_to_string(ar.key_file(A, &file_key("ola@x"))).unwrap();
        assert!(!raw.contains("tajne"));
        // Zmiana nieznanej wiadomości czyści cytat, ale takiej wiadomości nie ma.
        assert!(!ar.amend(A, "ola@x", true, "obcy", Amend::Retract).unwrap());
        assert_eq!(ar.messages(A, "ola@x").unwrap()[3].reply_text, "");
    }

    #[test]
    fn pages_go_back_without_gaps_or_repeats() {
        let dir = test_dir("archive-pages");
        let ar = Archive::new(dir.join("archive"));
        // „c”, „d” i „e” w tej samej sekundzie – granica stron wypada między nimi.
        for (t, body) in [(1, "a"), (2, "b"), (3, "c"), (3, "d"), (3, "e"), (4, "f")] {
            ar.append(A, "ola@x", msg(Kind::Chat, true, "", body, t))
                .unwrap();
        }
        let page = |edge: Option<Edge>, max| {
            let (v, more) = ar.page_before(A, "ola@x", edge.as_ref(), max).unwrap();
            (v.into_iter().map(|e| e.body).collect::<String>(), more)
        };
        let edge = |time, same_time| {
            Some(Edge {
                time,
                incoming: true,
                same_time,
                ..Edge::default()
            })
        };
        assert_eq!(page(None, 2), ("ef".into(), true));
        assert_eq!(page(edge(3, 1), 2), ("cd".into(), true));
        assert_eq!(page(edge(3, 3), 2), ("ab".into(), false));
        assert_eq!(page(edge(1, 1), 2), (String::new(), false));
        // Identyfikator jest pewniejszy niż czas (inny zegar sieci).
        let mut m = msg(Kind::Chat, true, "", "g", 5);
        m.mid = "g1";
        ar.append(A, "ola@x", m).unwrap();
        let by_id = Edge {
            time: 900,
            incoming: true,
            mid: "g1".into(),
            ..Edge::default()
        };
        let (v, _) = ar.page_before(A, "ola@x", Some(&by_id), 1).unwrap();
        assert_eq!(v[0].body, "f");
        assert_eq!(
            ar.page_before(A, "ewa@x", None, 5).unwrap(),
            (vec![], false)
        );
    }

    #[test]
    fn server_archive_ids_order_and_sync_point() {
        let dir = test_dir("archive-ids");
        let ar = Archive::new(dir.join("archive"));
        let mut m = msg(Kind::Chat, true, "", "na żywo", 200);
        m.sid = "arch-2";
        m.mid = "o1";
        ar.append(A, "ola@x", m).unwrap();
        // Starsza wiadomość pobrana później z archiwum serwera – na swoim miejscu.
        let mut m = msg(Kind::Chat, false, "", "z telefonu", 100);
        m.sid = "arch-1";
        m.mid = "zły id";
        ar.append(A, "ola@x", m).unwrap();
        let all = ar.messages(A, "ola@x").unwrap();
        assert_eq!(all[0].body, "z telefonu");
        assert_eq!((all[0].sid.as_str(), all[0].mid.as_str()), ("arch-1", ""));
        let known = ar.known_ids(A, "ola@x").unwrap();
        assert!(known.contains("arch-2", ""));
        assert!(known.contains("", "o1"));
        assert!(known.contains("inny", "o1"));
        assert!(!known.contains("arch-3", "o2"));
        assert!(!known.contains("", ""));
        // Poprawka i wycofanie: tylko wiadomość o tym `mid` i kierunku; uszkodzony wiersz zostaje.
        let file = dir
            .join("archive/1")
            .join(format!("{}.jsonl", file_key("ola@x")));
        let mut raw = std::fs::read(&file).unwrap();
        raw.extend_from_slice(b"{zepsuty\n");
        std::fs::write(&file, &raw).unwrap();
        assert!(
            ar.amend(A, "ola@x", true, "o1", Amend::Edit("na żywo!"))
                .unwrap()
        );
        assert!(!ar.amend(A, "ola@x", false, "o1", Amend::Retract).unwrap());
        assert!(!ar.amend(A, "ola@x", true, "brak", Amend::Retract).unwrap());
        let all = ar.messages(A, "ola@x").unwrap();
        let e = all.iter().find(|e| e.mid == "o1").unwrap();
        assert!(e.edited && e.body == "na żywo!");
        // Obrazek odnośnika nie zastępuje poprawionej treści.
        ar.amend(A, "ola@x", true, "o1", Amend::Media("{media:x}"))
            .unwrap();
        let all = ar.messages(A, "ola@x").unwrap();
        assert!(all.iter().any(|e| e.mid == "o1" && e.body == "na żywo!"));
        // Doładowany obrazek: znacznik oczekujący zamieniony, bez zmiany `edited`.
        assert!(
            ar.amend(A, "ola@x", true, "o1", Amend::Edit("x {image-wait:k1}"))
                .unwrap()
        );
        let filled = [("k1".to_owned(), None)];
        assert!(
            ar.amend(A, "ola@x", true, "o1", Amend::Fill(&filled))
                .unwrap()
        );
        let all = ar.messages(A, "ola@x").unwrap();
        let e = all.iter().find(|e| e.mid == "o1").unwrap();
        assert_eq!(e.body, "x [obrazek niedostępny]");
        assert!(
            std::fs::read_to_string(&file)
                .unwrap()
                .contains("{zepsuty\n")
        );
        assert!(ar.amend(A, "ola@x", true, "o1", Amend::Retract).unwrap());
        let e = ar
            .messages(A, "ola@x")
            .unwrap()
            .into_iter()
            .find(|e| e.mid == "o1")
            .unwrap();
        assert!(e.retracted && e.body.is_empty() && e.moderated.is_none());
        // Usunięcie przez moderatora: kierunek bez znaczenia, a późniejsza poprawka nie przywraca treści.
        let gone = Amend::Remove(Some("spam\n"));
        assert!(ar.amend(A, "ola@x", false, "o1", gone).unwrap());
        assert!(!ar.amend(A, "ola@x", false, "brak", gone).unwrap());
        assert!(
            !ar.amend(A, "ola@x", true, "o1", Amend::Edit("znowu"))
                .unwrap()
        );
        let all = ar.messages(A, "ola@x").unwrap();
        let e = all.iter().find(|e| e.mid == "o1").unwrap();
        assert!(e.body.is_empty() && e.moderated.as_deref() == Some("spam"));
        // Wycofanie wiadomości z kilkoma plikami: jej wiersze pod nią, nie sąsiednie wiadomości.
        let mark = format!("{{media:{}.png}}", "a".repeat(40));
        let mut m = msg(Kind::Chat, true, "", "zdjęcia", 700);
        m.mid = "f1";
        ar.append(A, "ola@x", m).unwrap();
        for (incoming, body, time) in [
            (true, mark.as_str(), 700),
            (true, mark.as_str(), 700),
            (true, "zwykła", 700),
            (true, mark.as_str(), 700),
        ] {
            ar.append(A, "ola@x", msg(Kind::Chat, incoming, "", body, time))
                .unwrap();
        }
        assert!(ar.amend(A, "ola@x", true, "f1", Amend::Retract).unwrap());
        let gone: Vec<_> = ar
            .messages(A, "ola@x")
            .unwrap()
            .into_iter()
            .filter(|e| e.time == 700)
            .map(|e| (e.retracted, e.body.is_empty()))
            .collect();
        let (yes, no) = ((true, true), (false, false));
        assert_eq!(gone, [yes, yes, yes, no, no]);
        // Stary wpis bez identyfikatorów: ta sama treść i kierunek w oknie czasu – dubel.
        ar.append(A, "ola@x", msg(Kind::Chat, true, "", "stara", 1000))
            .unwrap();
        let mut known = ar.known_ids(A, "ola@x").unwrap();
        let mut m = msg(Kind::Chat, true, "", "stara", 1100);
        m.sid = "arch-9";
        assert!(known.has(&m));
        m.incoming = false;
        assert!(!known.has(&m));
        m.incoming = true;
        m.time = 2000;
        assert!(!known.has(&m));
        known.add(&m);
        assert!(!known.has(&msg(Kind::Chat, false, "", "?", 0)));
        let mut again = msg(Kind::Chat, false, "", "inna treść", 5);
        again.sid = "arch-9";
        assert!(known.has(&again));
        // Własna wiadomość pod innym identyfikatorem w sieci: jeden wpis – jedna wiadomość.
        let mut own = msg(Kind::Chat, false, "", "ok", 5000);
        own.mid = "hk-1";
        ar.append(A, "ola@x", own).unwrap();
        let mut known = ar.known_ids(A, "ola@x").unwrap();
        let mut net = msg(Kind::Chat, false, "", "ok", 5060);
        net.mid = "77";
        assert!(!known.has(&net) && known.take_own(&net));
        assert!(!known.take_own(&net));
        let mut known = ar.known_ids(A, "ola@x").unwrap();
        net.time = 5200;
        assert!(!known.take_own(&net));
        net.time = 5000;
        net.incoming = true;
        assert!(!known.take_own(&net));
        // Punkt synchronizacji: zapis, odczyt, nieprawidłowy – bez zmian.
        assert_eq!(ar.sync_point(A), None);
        ar.set_sync_point(A, "arch-2").unwrap();
        ar.set_sync_point(A, "zły id").unwrap();
        assert_eq!(ar.sync_point(A).as_deref(), Some("arch-2"));
        // Stary wpis bez identyfikatorów nadal się czyta.
        let file = dir.join("archive/1/old.jsonl");
        std::fs::write(
            &file,
            "{\"id\":1,\"time\":5,\"incoming\":true,\"body\":\"x\"}\n",
        )
        .unwrap();
        assert_eq!(read_entries(&file).unwrap()[0].sid, "");
    }

    #[test]
    fn append_list_and_days() {
        let dir = test_dir("archive-basic");
        let ar = Archive::new(dir.join("archive"));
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
        let ar = Archive::new(dir.join("archive"));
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
        let ar = Archive::new(dir.join("archive"));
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
        let ar = Archive::new(dir.join("archive"));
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

    /// Powtarzalne liczby pseudolosowe (xorshift).
    struct Rng(u64);

    impl Rng {
        fn below(&mut self, n: u64) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0 % n
        }
    }

    fn sorted(path: &Path) -> Vec<Entry> {
        let mut all = read_entries(path).unwrap();
        all.sort_by_key(|e| e.time);
        all
    }

    /// Porównuje wszystkie odczyty rozmowy z odczytem całego pliku.
    fn compare(ar: &Archive, jid: &str, rng: &mut Rng) {
        let path = ar.peer_file(A, jid);
        let all = sorted(&path);
        assert_eq!(ar.messages(A, jid).unwrap(), all);
        let peer = ar.peers(A).unwrap().into_iter().find(|p| p.jid == jid);
        assert_eq!(peer.as_ref().map_or(0, |p| p.count), all.len());
        assert_eq!(peer.map(|p| p.last_time), all.last().map(|e| e.time));
        let n = rng.below(30) as usize;
        let skip = all.len().saturating_sub(n);
        assert_eq!(ar.recent(A, jid, n).unwrap(), all[skip..]);

        // Strona przed losowym wpisem: po identyfikatorze, po czasie i od końca.
        let max = 1 + rng.below(20) as usize;
        let mut edges = vec![(None, all.len())];
        if !all.is_empty() {
            let at = rng.below(all.len() as u64) as usize;
            let e = &all[at];
            let last = all.partition_point(|x| x.time <= e.time);
            let mut edge = Edge {
                time: e.time,
                incoming: e.incoming,
                same_time: last - at,
                ..Edge::default()
            };
            edges.push((Some(edge.clone()), at));
            // Nieznany identyfikator – też po czasie.
            edge.sid = "nieznany".into();
            edges.push((Some(edge.clone()), at));
            if !e.mid.is_empty() {
                edge.mid.clone_from(&e.mid);
                edge.time += rng.below(100) as i64 - 50;
                edges.push((Some(edge), at));
            }
        }
        for (edge, end) in edges {
            let start = end.saturating_sub(max);
            assert_eq!(
                ar.page_before(A, jid, edge.as_ref(), max).unwrap(),
                (all[start..end].to_vec(), start > 0),
                "{edge:?}"
            );
        }

        let refs: Vec<&Entry> = all.iter().collect();
        let before = (!all.is_empty() && rng.below(4) > 0)
            .then(|| all[rng.below(all.len() as u64) as usize].time);
        let end = before.map_or(all.len(), |t| all.partition_point(|e| e.time < t));
        assert_eq!(
            ar.conversation_before(A, jid, before, max).unwrap(),
            last(last_conversation(&refs[..end]), max)
        );

        let plus2 = FixedOffset::east_opt(7200).unwrap();
        let days: BTreeSet<String> = all.iter().map(|e| day_key(e.time, &plus2)).collect();
        let days: Vec<String> = days.into_iter().rev().collect();
        assert_eq!(ar.days(A, jid, &plus2).unwrap(), days);
        for d in days.iter().take(3) {
            let want: Vec<Entry> = all
                .iter()
                .filter(|e| &day_key(e.time, &plus2) == d)
                .cloned()
                .collect();
            assert_eq!(ar.day(A, jid, d, &plus2).unwrap(), want);
        }

        for q in ["ŻÓŁ", "kot", "a/b", "\"", "i\u{307}", "dom", "brak takiego"] {
            let needle = q.to_lowercase();
            let mut want: Vec<Entry> = read_entries(&path)
                .unwrap()
                .into_iter()
                .filter(|e| {
                    e.body.to_lowercase().contains(&needle)
                        || e.sender.to_lowercase().contains(&needle)
                })
                .collect();
            want.sort_by_key(|e| std::cmp::Reverse(e.time));
            let got: Vec<Entry> = ar
                .search(A, q, Some(jid))
                .unwrap()
                .into_iter()
                .map(|h| h.entry)
                .collect();
            assert_eq!(got, want, "{q}");
        }
    }

    /// Losowe zapisy, poprawki, usunięcia, uszkodzenia i ponowne uruchomienia: szybkie odczyty dają
    /// zawsze to samo, co przeczytanie całego pliku.
    #[test]
    fn indexed_reads_match_the_whole_file() {
        let bodies = [
            "Żółty KOT",
            "a/b",
            "cytat \"x\"",
            "İstanbul",
            "nic",
            "dwa\nwiersze",
            "żółw",
            "KOTŻÓŁ",
        ];
        for seed in 1..=12_u64 {
            let dir = test_dir(&format!("archive-oracle-{seed}"));
            let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
            let open = |block| {
                let mut ar = Archive::new(dir.join("archive"));
                ar.block = block;
                ar
            };
            let block = 150 + seed * 40;
            let mut ar = open(block);
            let jid = "ola@x";
            let path = ar.peer_file(A, jid);
            let mut now = 1_796_000_000_i64;
            for step in 0..120 {
                match rng.below(20) {
                    0 => {
                        // Poprawka: zmienia się dokładnie ten wpis.
                        let mut want = read_entries(&path).unwrap_or_default();
                        let Some(e) = want
                            .iter()
                            .filter(|e| !e.mid.is_empty())
                            .nth(rng.below(20) as usize)
                            .cloned()
                        else {
                            continue;
                        };
                        assert!(
                            ar.amend(A, jid, e.incoming, &e.mid, Amend::Edit("poprawiony kot"))
                                .unwrap()
                        );
                        for w in want.iter_mut().filter(|w| w.id == e.id && w.mid == e.mid) {
                            w.body = "poprawiony kot".into();
                            w.edited = true;
                        }
                        assert_eq!(read_entries(&path).unwrap(), want);
                    }
                    1 if step % 3 == 0 => {
                        let mut want = read_entries(&path).unwrap();
                        let Some(e) = want.first() else { continue };
                        let day = day_key(e.time, &Utc);
                        ar.delete_day(A, jid, &day, &Utc).unwrap();
                        want.retain(|e| day_key(e.time, &Utc) != day);
                        assert_eq!(read_entries(&path).unwrap(), want);
                    }
                    2 => {
                        // Ponowne uruchomienie, czasem bez zapisu skorowidza.
                        if rng.below(2) == 0 {
                            ar.save_indexes().unwrap();
                        }
                        ar = open(block);
                    }
                    3 if path.exists() => {
                        // Obce wiersze i urwany zapis.
                        let mut f = OpenOptions::new().append(true).open(&path).unwrap();
                        let junk: &[u8] = match rng.below(5) {
                            0 => b"{zepsuty\n",
                            1 => b"\n\n",
                            2 => b"{\"id\":7,\"time\":1796000",
                            3 => b"\n{\"id\":70,\"time\":1796000100,\"incoming\":true,\"body\":\"\\u017b\\u00f3\\u0142 a\\/b\"}",
                            _ => &[b'x'; MAX_LINE + 5],
                        };
                        f.write_all(junk).unwrap();
                    }
                    4 if path.exists() => {
                        // Plik zmieniony poza programem: bez pierwszego wiersza.
                        let raw = fs::read(&path).unwrap();
                        let cut = raw.iter().position(|b| *b == b'\n').map_or(0, |p| p + 1);
                        fs::write(&path, &raw[cut..]).unwrap();
                    }
                    k => {
                        now += [5, 60, 1000, 4000, 30_000][rng.below(5) as usize];
                        // Co któraś wiadomość jest starsza (z archiwum serwera).
                        let time = if k == 5 {
                            now - rng.below(400_000) as i64
                        } else {
                            now
                        };
                        let mid = format!("m{step}");
                        let mut m = msg(
                            Kind::Chat,
                            rng.below(2) == 0,
                            "Dom",
                            bodies[rng.below(bodies.len() as u64) as usize],
                            time,
                        );
                        if k % 3 != 0 {
                            m.mid = &mid;
                        }
                        let e = ar.append(A, jid, m).unwrap();
                        assert_eq!(read_entries(&path).unwrap().last(), Some(&e));
                    }
                }
                if step % 5 == 0 {
                    compare(&ar, jid, &mut rng);
                }
            }
            compare(&ar, jid, &mut rng);
            ar.sync().unwrap();
        }
    }

    /// Zapis przerwany w dowolnym miejscu ostatniego wiersza: wcześniejsze wpisy i następny zostają.
    #[test]
    fn torn_last_line_does_not_swallow_the_next_message() {
        let dir = test_dir("archive-torn");
        let ar = Archive::new(dir.join("archive"));
        let m = |body, t| msg(Kind::Chat, true, "", body, t);
        ar.append(A, "ola@x", m("pierwsza", 1)).unwrap();
        ar.append(A, "ola@x", m("druga", 2)).unwrap();
        let path = ar.peer_file(A, "ola@x");
        let raw = fs::read(&path).unwrap();
        let first = raw.iter().position(|b| *b == b'\n').unwrap() + 1;
        for cut in first..=raw.len() {
            fs::write(&path, &raw[..cut]).unwrap();
            // Raz ze skorowidzem sprzed przerwania, raz po ponownym uruchomieniu.
            for ar in [&ar, &Archive::new(dir.join("archive"))] {
                fs::write(&path, &raw[..cut]).unwrap();
                ar.append(A, "ola@x", m("trzecia", 3)).unwrap();
                let got: Vec<String> = read_entries(&path)
                    .unwrap()
                    .into_iter()
                    .map(|e| e.body)
                    .collect();
                // Cały wiersz bez znaku końca też jest pełnym wpisem.
                if cut >= raw.len() - 1 {
                    assert_eq!(got, ["pierwsza", "druga", "trzecia"]);
                } else {
                    assert_eq!(got, ["pierwsza", "trzecia"]);
                }
                assert_eq!(ar.messages(A, "ola@x").unwrap(), sorted(&path));
            }
        }
    }

    /// Uszkodzony, obcy albo nieprawdziwy plik skorowidzów nie zmienia odczytów.
    #[test]
    fn bad_index_file_is_ignored() {
        let dir = test_dir("archive-bad-index");
        let ar = Archive::new(dir.join("archive"));
        for t in 0..50 {
            ar.append(A, "ola@x", msg(Kind::Chat, true, "", "x", t))
                .unwrap();
        }
        ar.peers(A).unwrap();
        let file = dir.join("archive/1").join(BLOCKS_FILE);
        let good = fs::read_to_string(&file).unwrap();
        let size = fs::metadata(ar.peer_file(A, "ola@x")).unwrap().len();
        let huge = good.replace(&format!("\"len\":{size}"), "\"len\":18446744073709551615");
        assert_ne!(huge, good);
        let zero = good.replace(&format!("[[{size},"), "[[1,");
        assert_ne!(zero, good);
        for bad in [
            "",
            "{",
            "[]",
            "{\"version\":99,\"files\":{}}",
            &huge,
            &zero,
            &good[..good.len() / 2],
        ] {
            fs::write(&file, bad).unwrap();
            let ar = Archive::new(dir.join("archive"));
            assert_eq!(ar.recent(A, "ola@x", 100).unwrap().len(), 50);
            assert_eq!(ar.peers(A).unwrap()[0].count, 50);
        }
        // Usunięta rozmowa znika także ze skorowidza.
        ar.delete_peer(A, "ola@x").unwrap();
        assert!(!fs::read_to_string(&file).unwrap().contains("ola@x"));
    }

    /// Przerwana synchronizacja: punkt nie idzie naprzód, a ponowne pobranie nie robi dubli.
    #[test]
    fn interrupted_sync_can_be_repeated() {
        let dir = test_dir("archive-resync");
        let page: Vec<String> = (0..20).map(|i| format!("s{i}")).collect();
        let store = |ar: &Archive, ids: &[String]| {
            let mut known = ar.known_ids(A, "ola@x").unwrap();
            for (t, sid) in ids.iter().enumerate() {
                let mut m = msg(Kind::Chat, true, "", "treść", t as i64);
                m.sid = sid;
                if !known.has(&m) {
                    ar.append(A, "ola@x", m).unwrap();
                    known.add(&m);
                }
            }
        };
        let ar = Archive::new(dir.join("archive"));
        store(&ar, &page[..7]);
        // Przerwanie w połowie wiersza.
        let path = ar.peer_file(A, "ola@x");
        let raw = fs::read(&path).unwrap();
        fs::write(&path, &raw[..raw.len() - 9]).unwrap();
        let ar = Archive::new(dir.join("archive"));
        assert_eq!(ar.sync_point(A), None);
        store(&ar, &page);
        ar.set_sync_point(A, "s19").unwrap();
        assert!(lock(&ar.unsynced).is_empty());
        let got: Vec<String> = ar
            .messages(A, "ola@x")
            .unwrap()
            .into_iter()
            .map(|e| e.sid)
            .collect();
        assert_eq!(got, page);
    }

    /// Odczyty w trakcie dopisywania i poprawek: zawsze pełne wpisy, żaden zapis nie ginie.
    #[test]
    fn reads_run_alongside_writes() {
        let dir = test_dir("archive-parallel");
        let mut ar = Archive::new(dir.join("archive"));
        ar.block = 500;
        let ar = &ar;
        std::thread::scope(|s| {
            s.spawn(move || {
                for t in 0..400_i64 {
                    let mid = format!("m{t}");
                    let mut m = msg(Kind::Chat, true, "", "kot", t);
                    m.mid = &mid;
                    ar.append(A, "ola@x", m).unwrap();
                    if t % 20 == 19 {
                        let old = format!("m{}", t / 2);
                        assert!(
                            ar.amend(A, "ola@x", true, &old, Amend::Edit("kot 2"))
                                .unwrap()
                        );
                    }
                }
            });
            for _ in 0..2 {
                s.spawn(|| {
                    let mut seen = 0;
                    for _ in 0..150 {
                        let hits = ar.search(A, "KOT", None).unwrap().len();
                        assert!(hits >= seen, "{hits} < {seen}");
                        seen = hits;
                        let last = ar.recent(A, "ola@x", 10).unwrap();
                        assert!(last.windows(2).all(|w| w[1].time == w[0].time + 1));
                    }
                });
            }
        });
        assert_eq!(ar.messages(A, "ola@x").unwrap().len(), 400);
        assert_eq!(ar.peers(A).unwrap()[0].count, 400);
    }

    /// Najnowsze wyniki z wielu rozmów mieszczą się w limicie, w tej samej kolejności.
    #[test]
    fn search_keeps_the_newest_results() {
        let dir = test_dir("archive-search-limit");
        let mut ar = Archive::new(dir.join("archive"));
        ar.block = 2000;
        let mut rng = Rng(77);
        let mut want = Vec::new();
        fs::create_dir_all(ar.account_dir(A)).unwrap();
        for p in 0..5 {
            let jid = format!("p{p}@x");
            let mut raw = Vec::new();
            for id in 1..=900 {
                let time = rng.below(3000) as i64;
                writeln!(
                    raw,
                    "{{\"id\":{id},\"time\":{time},\"incoming\":true,\"body\":\"kot\"}}"
                )
                .unwrap();
                want.push((time, jid.clone(), id));
            }
            fs::write(ar.peer_file(A, &jid), raw).unwrap();
        }
        let order: Vec<String> = ar.peers(A).unwrap().into_iter().map(|p| p.jid).collect();
        want.sort_by_key(|(t, j, id)| {
            (
                std::cmp::Reverse(*t),
                order.iter().position(|o| o == j),
                *id,
            )
        });
        want.truncate(MAX_RESULTS);
        let got: Vec<_> = ar
            .search(A, "kot", None)
            .unwrap()
            .into_iter()
            .map(|h| (h.entry.time, h.jid, h.entry.id))
            .collect();
        assert_eq!(got, want);
    }

    /// Sito nie gubi niczego, co znajduje porównanie małych liter – dla każdego znaku.
    #[test]
    fn sieve_passes_every_letter_case() {
        for c in (0..=0x10_ffff).filter_map(char::from_u32) {
            let low = c.to_lowercase().to_string();
            if low == c.to_string() {
                continue;
            }
            let re = sieve(&low).unwrap();
            assert!(re.is_match(c.to_string().as_bytes()), "{c:?}");
        }
        assert!(sieve("a\"b").is_none() && sieve("a\\b").is_none() && sieve("a\nb").is_none());
        assert!(sieve("a.b").unwrap().is_match(b"A.B"));
        assert!(!sieve("a.b").unwrap().is_match(b"axb"));
        assert!(sieve(&"ż(".repeat(256)).is_some());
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
