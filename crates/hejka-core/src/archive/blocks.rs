//! Skorowidz pliku rozmowy: plik podzielony na bloki pełnych wierszy, przy każdym liczba wpisów
//! i zakres czasu. Dzięki niemu ostatnie wiadomości, dzień albo lista rozmówców nie wymagają
//! czytania całego pliku.
//!
//! Skorowidz jest tylko pochodną pliku. Przed użyciem jest z nim porównywany (długość i skrót
//! końcówki), dopisane wiersze są doczytywane, a przy niezgodności – albo uszkodzeniu pliku
//! skorowidzów – powstaje od nowa. Starsza wersja programu może więc pisać do tego samego archiwum.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::{Kind, MAX_LINE, scan};

/// Plik skorowidzów konta.
pub(super) const BLOCKS_FILE: &str = "archive-index.json";
/// Wersja formatu; plik innej wersji jest pomijany.
pub(super) const BLOCKS_VERSION: u32 = 1;
/// Docelowa wielkość bloku.
pub(super) const BLOCK: u64 = 64 * 1024;
/// Największy wczytywany plik skorowidzów.
const MAX_BLOCKS_FILE: u64 = 32 * 1024 * 1024;
/// Ile bajtów końcówki obejmuje skrót.
const PRINT_BYTES: u64 = 4096;

/// Blok pełnych wierszy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "(u64, u64, i64, i64)", into = "(u64, u64, i64, i64)")]
pub(super) struct Block {
    pub len: u64,
    /// Poprawne wpisy; 0 – same nieczytelne wiersze (`min` i `max` bez znaczenia).
    pub count: u64,
    pub min: i64,
    pub max: i64,
}

impl From<(u64, u64, i64, i64)> for Block {
    fn from((len, count, min, max): (u64, u64, i64, i64)) -> Self {
        Self {
            len,
            count,
            min,
            max,
        }
    }
}

impl From<Block> for (u64, u64, i64, i64) {
    fn from(b: Block) -> Self {
        (b.len, b.count, b.min, b.max)
    }
}

impl Block {
    const EMPTY: Self = Self {
        len: 0,
        count: 0,
        min: i64::MAX,
        max: i64::MIN,
    };

    /// Blok z pliku skorowidzów: wczytywany do pamięci w całości, więc nie większy, niż tworzy program.
    fn is_sane(&self) -> bool {
        self.count == 0
            || (self.min <= self.max
                && self.count <= self.len
                && self.len <= BLOCK + MAX_LINE as u64)
    }
}

/// Skorowidz jednego pliku.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Blocks {
    /// Ile bajtów pliku opisuje.
    pub len: u64,
    /// Skrót ostatnich [`PRINT_BYTES`] bajtów przed `len`.
    print: u64,
    /// Opisany fragment kończy się znakiem nowego wiersza.
    pub newline: bool,
    /// Identyfikator i rodzaj ostatniego wpisu w pliku.
    pub last_id: u64,
    pub last_kind: Kind,
    pub blocks: Vec<Block>,
}

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |acc, b| {
        (acc ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Skrót końcówki przed `len` i to, czy kończy się nowym wierszem.
fn print_of(file: &mut File, len: u64) -> io::Result<(u64, bool)> {
    let start = len.saturating_sub(PRINT_BYTES);
    file.seek(SeekFrom::Start(start))?;
    let mut buf = Vec::with_capacity(PRINT_BYTES as usize);
    file.take(len - start).read_to_end(&mut buf)?;
    Ok((fnv(&buf), buf.last() == Some(&b'\n')))
}

/// Pomija resztę wiersza: ile bajtów i czy wiersz się skończył.
fn skip_line(r: &mut impl BufRead) -> io::Result<(u64, bool)> {
    let mut skipped = 0;
    loop {
        let buf = r.fill_buf()?;
        if buf.is_empty() {
            return Ok((skipped, false));
        }
        let end = memchr::memchr(b'\n', buf);
        let n = end.map_or(buf.len(), |p| p + 1);
        r.consume(n);
        skipped += n as u64;
        if end.is_some() {
            return Ok((skipped, true));
        }
    }
}

impl Blocks {
    pub fn count(&self) -> usize {
        self.blocks.iter().map(|b| b.count as usize).sum()
    }

    /// Czas najnowszego wpisu; `None` – brak wpisów.
    pub fn last_time(&self) -> Option<i64> {
        self.blocks
            .iter()
            .filter(|b| b.count > 0)
            .map(|b| b.max)
            .max()
    }

    /// Czy skorowidz opisuje początek tego pliku.
    pub fn fits(&self, file: &mut File, size: u64) -> io::Result<bool> {
        Ok(self.len <= size && print_of(file, self.len)?.0 == self.print)
    }

    /// Zapamiętuje skrót końcówki opisanego fragmentu.
    pub fn seal(&mut self, file: &mut File) -> io::Result<()> {
        (self.print, self.newline) = print_of(file, self.len)?;
        Ok(())
    }

    /// Doczytuje wiersze od miejsca, do którego sięga skorowidz. Niedokończony ostatni wiersz
    /// (przerwany albo trwający zapis) zostaje poza nim, chyba że jest pełnym wpisem.
    pub fn extend(&mut self, file: &mut File, block: u64) -> io::Result<()> {
        file.seek(SeekFrom::Start(self.len))?;
        let mut r = BufReader::with_capacity(256 * 1024, file);
        let mut line = Vec::new();
        loop {
            line.clear();
            let n = r
                .by_ref()
                .take(MAX_LINE as u64 + 1)
                .read_until(b'\n', &mut line)? as u64;
            if n == 0 {
                return Ok(());
            }
            let ended = line.last() == Some(&b'\n');
            if line.len() > MAX_LINE {
                let (rest, ended) = if ended { (0, true) } else { skip_line(&mut r)? };
                if !ended {
                    return Ok(());
                }
                self.add_junk(n + rest);
            } else if ended || scan(&line).is_some() {
                self.add_line(&line, block);
            } else {
                return Ok(());
            }
        }
    }

    /// Za długi wiersz: osobny blok bez wpisów, nigdy nie wczytywany.
    fn add_junk(&mut self, len: u64) {
        self.blocks.push(Block {
            len,
            ..Block::EMPTY
        });
        self.len += len;
    }

    fn add_line(&mut self, line: &[u8], block: u64) {
        if self.blocks.last().is_none_or(|b| b.len >= block) {
            self.blocks.push(Block::EMPTY);
        }
        let Some(b) = self.blocks.last_mut() else {
            return;
        };
        b.len += line.len() as u64;
        self.len += line.len() as u64;
        if let Some(e) = scan(line) {
            b.count += 1;
            b.min = b.min.min(e.time);
            b.max = b.max.max(e.time);
            (self.last_id, self.last_kind) = (e.id, e.kind);
        }
    }

    /// Dokłada zmieniony blok (pełne wiersze) jako osobne bloki.
    pub fn add_lines(&mut self, raw: &[u8], block: u64) {
        let mut part = Self::default();
        for line in raw.split_inclusive(|b| *b == b'\n') {
            part.add_line(line, block);
        }
        self.blocks.append(&mut part.blocks);
    }

    /// Identyfikator i rodzaj ostatniego wpisu od nowa – z ostatniego bloku z wpisami.
    pub fn reread_last(&mut self, file: &mut File) -> io::Result<()> {
        let mut start = self.len;
        for b in self.blocks.iter().rev() {
            start -= b.len;
            if b.count == 0 {
                continue;
            }
            let mut raw = Vec::with_capacity(b.len as usize);
            file.seek(SeekFrom::Start(start))?;
            file.take(b.len).read_to_end(&mut raw)?;
            if let Some(e) = raw.rsplit(|b| *b == b'\n').find_map(scan) {
                (self.last_id, self.last_kind) = (e.id, e.kind);
            }
            break;
        }
        Ok(())
    }

    fn is_sane(&self) -> bool {
        self.blocks.iter().all(Block::is_sane)
            && self
                .blocks
                .iter()
                .try_fold(0_u64, |sum, b| sum.checked_add(b.len))
                == Some(self.len)
    }
}

/// Skorowidze plików konta w pamięci.
#[derive(Debug, Default)]
pub(super) struct AccountCache {
    /// Nazwa pliku rozmowy (bez rozszerzenia) → skorowidz.
    pub files: HashMap<String, Arc<Blocks>>,
    /// Zmienione od zapisu.
    pub dirty: bool,
}

/// Zawartość pliku skorowidzów.
#[derive(Serialize)]
pub(super) struct BlocksFile {
    pub version: u32,
    #[serde(serialize_with = "plain")]
    pub files: HashMap<String, Arc<Blocks>>,
}

fn plain<S: serde::Serializer>(
    files: &HashMap<String, Arc<Blocks>>,
    s: S,
) -> Result<S::Ok, S::Error> {
    s.collect_map(files.iter().map(|(k, v)| (k, v.as_ref())))
}

#[derive(Deserialize)]
struct Loaded {
    version: u32,
    files: HashMap<String, Blocks>,
}

impl AccountCache {
    /// Z pliku; brak, błąd, inna wersja albo nieprawdopodobne wartości – pusto (powstaną od nowa).
    pub fn load(path: &Path) -> Self {
        let small = fs::metadata(path).is_ok_and(|m| m.len() <= MAX_BLOCKS_FILE);
        let files = small
            .then(|| fs::read(path).ok())
            .flatten()
            .and_then(|raw| serde_json::from_slice::<Loaded>(&raw).ok())
            .filter(|l| l.version == BLOCKS_VERSION)
            .map(|l| {
                l.files
                    .into_iter()
                    .filter(|(_, b)| b.is_sane())
                    .map(|(k, b)| (k, Arc::new(b)))
                    .collect()
            })
            .unwrap_or_default();
        Self {
            files,
            dirty: false,
        }
    }

    /// Nowy skorowidz pliku; `None` – plik usunięty albo do przeczytania od nowa.
    pub fn put(&mut self, key: &str, index: Option<Arc<Blocks>>) {
        match index {
            Some(i) => self.files.insert(key.to_owned(), i),
            None => self.files.remove(key),
        };
        self.dirty = true;
    }
}
