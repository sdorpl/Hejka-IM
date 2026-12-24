//! Naklejki w rozmowach: znacznik `{sticker:<id>:<nazwa>}` w osobnym wierszu treści, sprawdzenie
//! pliku (obrazek albo animacja Lottie) i pamięć plików w katalogu danych.
//!
//! Moduł nie zna sieci: źródłem naklejek jest dziś wtyczka protokołu (API 3), a może nim być każda
//! sesja, która poda zestawy i pliki (np. XMPP, XEP-0449). Znacznik stawia tylko program
//! ([`with_marks`]) – taki sam tekst wpisany przez rozmówcę psuje [`defuse`].

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::media::{self, ImageKind};
use crate::store::{self, StoreError};
use crate::{contact, tr};

pub const STICKER_MARK: &str = "{sticker:";
/// Najdłuższy identyfikator (mieści skrót SHA-256 szesnastkowo) i nazwa (znaki).
pub const MAX_STICKER_ID: usize = 64;
pub const MAX_STICKER_NAME: usize = 64;
/// Największy plik naklejki.
pub const MAX_STICKER_FILE: usize = 1024 * 1024;
/// Najwięcej naklejek w jednej wiadomości.
pub const MAX_IN_MESSAGE: usize = 4;
/// Katalog plików w katalogu danych programu (podkatalog – źródło, np. identyfikator wtyczki).
pub const STICKER_DIR: &str = "naklejki";
/// Limity pamięci jednego źródła; ponad nie znikają najdawniej zapisane pliki.
pub const MAX_STICKER_FILES: usize = 2000;
pub const MAX_STICKER_BYTES: u64 = 200 * 1024 * 1024;

/// Największy bok obrazka i płótna animacji (px).
const MAX_SIDE: u64 = 2048;
/// Limity animacji: klatki na sekundę, czas (s), warstwy po rozwinięciu powtórzonych kompozycji.
const MAX_RATE: f64 = 120.0;
const MAX_SECONDS: f64 = 60.0;
const MAX_LAYERS: u64 = 3000;
const MAX_DEPTH: usize = 8;
/// Powielacz kształtów: kopie jednego i liczba powielaczy w pliku.
const MAX_COPIES: f64 = 50.0;
const MAX_REPEATERS: usize = 10;

/// Naklejka wiadomości.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sticker {
    pub id: String,
    pub name: String,
}

/// Identyfikator – bywa nazwą pliku: małe litery i cyfry ASCII, `_`, `-`.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_STICKER_ID
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
}

/// Nazwa z sieci: jeden wiersz bez nawiasów klamrowych; pusta – „naklejka”.
pub fn clean_name(name: &str) -> String {
    let name = contact::clean_text(&name.replace(['{', '}'], " "), MAX_STICKER_NAME);
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        tr!("naklejka")
    } else {
        name
    }
}

/// `None` – zły identyfikator.
pub fn sticker(id: &str, name: &str) -> Option<Sticker> {
    valid_id(id).then(|| Sticker {
        id: id.to_owned(),
        name: clean_name(name),
    })
}

impl Sticker {
    pub fn mark(&self) -> String {
        format!("{STICKER_MARK}{}:{}}}", self.id, self.name)
    }

    pub fn label(&self) -> String {
        tr!("[naklejka: {name}]", name = self.name)
    }
}

/// Znacznik na początku `s` (zaraz po [`STICKER_MARK`]) i reszta tekstu.
fn parse_after(after: &str) -> Option<(Sticker, &str)> {
    let (inner, tail) = after.split_once('}')?;
    let (id, name) = inner.split_once(':')?;
    let s = sticker(id, name).filter(|s| s.name == name)?;
    Some((s, tail))
}

/// Naklejka, gdy znacznik jest całą treścią (wiadomość wysłana z okna wyboru).
pub fn only(body: &str) -> Option<Sticker> {
    let (s, tail) = parse_after(body.trim().strip_prefix(STICKER_MARK)?)?;
    tail.is_empty().then_some(s)
}

/// Znaczniki wpisane przez rozmówcę przestają nimi być; długość tekstu się nie zmienia (zakresy
/// formatowania zostają na miejscu).
pub fn defuse(body: &str) -> String {
    body.replace(STICKER_MARK, "(sticker:")
}

/// Treść ze znacznikami naklejek na końcu, każdy w osobnym wierszu.
pub fn with_marks(body: &str, stickers: &[Sticker]) -> String {
    let mut out = if body.trim().is_empty() && !stickers.is_empty() {
        String::new()
    } else {
        body.to_owned()
    };
    for s in stickers.iter().take(MAX_IN_MESSAGE) {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&s.mark());
    }
    out
}

/// Znaczniki jako „[naklejka: nazwa]” – powiadomienia, podglądy, cytaty.
pub fn as_text(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(at) = rest.find(STICKER_MARK) {
        out.push_str(&rest[..at]);
        let after = &rest[at + STICKER_MARK.len()..];
        match parse_after(after) {
            Some((s, tail)) => {
                out.push_str(&s.label());
                rest = tail;
            }
            None => {
                out.push_str(STICKER_MARK);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Rodzaj pliku naklejki rozpoznany po zawartości.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StickerKind {
    /// PNG (także animowany), GIF albo WebP.
    Image(ImageKind),
    /// Animacja wektorowa Lottie (JSON).
    Lottie,
}

/// Plik naklejki w limitach; `None` – inny rodzaj, za duży albo niebezpieczna animacja.
pub fn check_file(data: &[u8]) -> Option<StickerKind> {
    if data.is_empty() || data.len() > MAX_STICKER_FILE {
        return None;
    }
    match media::sniff(data) {
        Some(ImageKind::Jpeg) => None,
        Some(k) => image_size_ok(k, data).then_some(StickerKind::Image(k)),
        None => {
            let v: Value = serde_json::from_slice(data).ok()?;
            lottie_ok(&v).then_some(StickerKind::Lottie)
        }
    }
}

/// Wymiary z nagłówka PNG i GIF (WebP – tylko limit pliku).
pub(crate) fn image_size_ok(kind: ImageKind, data: &[u8]) -> bool {
    let side = |bytes: Option<&[u8]>, big: bool| -> u64 {
        let list = bytes.unwrap_or_default();
        let add = |n: u64, b: &u8| n << 8 | u64::from(*b);
        if big {
            list.iter().fold(0, add)
        } else {
            list.iter().rev().fold(0, add)
        }
    };
    let (w, h) = match kind {
        ImageKind::Png => (side(data.get(16..20), true), side(data.get(20..24), true)),
        ImageKind::Gif => (side(data.get(6..8), false), side(data.get(8..10), false)),
        _ => return true,
    };
    (1..=MAX_SIDE).contains(&w) && (1..=MAX_SIDE).contains(&h)
}

/// Animacja, którą okno może bezpiecznie narysować: rozsądne płótno, czas i liczba warstw, bez
/// zasobów i czcionek z sieci.
fn lottie_ok(v: &Value) -> bool {
    let num = |k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let (w, h, rate) = (num("w"), num("h"), num("fr"));
    let frames = num("op") - num("ip");
    let side = 1.0..=MAX_SIDE as f64;
    if !side.contains(&w)
        || !side.contains(&h)
        || !(1.0..=MAX_RATE).contains(&rate)
        || frames <= 0.0
        || frames > rate * MAX_SECONDS
    {
        return false;
    }
    let list = |v: &'_ Value, k: &str| v.get(k).and_then(Value::as_array).cloned();
    let Some(layers) = list(v, "layers") else {
        return false;
    };
    let mut parts: HashMap<String, Vec<Value>> = HashMap::new();
    for a in list(v, "assets").unwrap_or_default() {
        // Obrazek: tylko wbudowany.
        let file = a.get("p").and_then(Value::as_str).unwrap_or("");
        if !file.is_empty() && !file.starts_with("data:image/") {
            return false;
        }
        if let (Some(id), Some(l)) = (a.get("id").and_then(Value::as_str), list(&a, "layers")) {
            parts.insert(id.to_owned(), l);
        }
    }
    let fonts = v.get("fonts").and_then(|f| list(f, "list"));
    let remote_font = fonts.unwrap_or_default().iter().any(|f| {
        f.get("fPath")
            .and_then(Value::as_str)
            .is_some_and(|p| !p.is_empty())
    });
    let mut left = MAX_LAYERS;
    !remote_font && repeaters_ok(v) && spend_layers(&layers, &parts, &mut left, 0)
}

/// Zlicza warstwy razem z zagnieżdżonymi kompozycjami (pętla kończy się na głębokości).
fn spend_layers(
    layers: &[Value],
    parts: &HashMap<String, Vec<Value>>,
    left: &mut u64,
    depth: usize,
) -> bool {
    if depth > MAX_DEPTH {
        return false;
    }
    for l in layers {
        if *left == 0 {
            return false;
        }
        *left -= 1;
        if let Some(inner) = l
            .get("refId")
            .and_then(Value::as_str)
            .and_then(|id| parts.get(id))
            && !spend_layers(inner, parts, left, depth + 1)
        {
            return false;
        }
    }
    true
}

fn repeaters_ok(v: &Value) -> bool {
    fn walk(v: &Value, found: &mut usize) -> bool {
        match v {
            Value::Array(a) => a.iter().all(|x| walk(x, found)),
            Value::Object(o) => {
                if o.get("ty").and_then(Value::as_str) == Some("rp") {
                    *found += 1;
                    // Liczba kopii bywa animowana – wtedy lista klatek zamiast liczby: odrzucona.
                    let copies = o.get("c").and_then(|c| c.get("k")).and_then(Value::as_f64);
                    if *found > MAX_REPEATERS || !copies.is_some_and(|c| c <= MAX_COPIES) {
                        return false;
                    }
                }
                o.values().all(|x| walk(x, found))
            }
            _ => true,
        }
    }
    walk(v, &mut 0)
}

/// Pamięć plików naklejek jednego źródła. Plik o danym identyfikatorze się nie zmienia.
pub struct StickerStore {
    dir: PathBuf,
}

impl StickerStore {
    /// `dir` – katalog [`STICKER_DIR`], `source` – nazwa podkatalogu nadana przez program.
    pub fn new(dir: &Path, source: &str) -> Self {
        Self {
            dir: dir.join(source),
        }
    }

    pub fn get(&self, id: &str) -> Option<(StickerKind, Vec<u8>)> {
        if !valid_id(id) {
            return None;
        }
        let path = self.dir.join(id);
        if std::fs::metadata(&path).ok()?.len() > MAX_STICKER_FILE as u64 {
            return None;
        }
        let data = std::fs::read(path).ok()?;
        Some((check_file(&data)?, data))
    }

    pub fn put(&self, id: &str, data: &[u8]) -> Result<(), String> {
        if !valid_id(id) || check_file(data).is_none() {
            return Err("zły plik naklejki".into());
        }
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        store::write_atomic(&self.dir.join(id), data).map_err(|e: StoreError| e.to_string())
    }

    /// Usuwa najdawniej zapisane pliki ponad limity.
    pub fn prune(&self, max_files: usize, max_bytes: u64) {
        let Ok(dir) = std::fs::read_dir(&self.dir) else {
            return;
        };
        let mut files: Vec<_> = dir
            .flatten()
            .filter_map(|e| {
                let m = e.metadata().ok()?;
                Some((m.modified().ok()?, e.path(), m.len()))
            })
            .collect();
        files.sort();
        let mut bytes: u64 = files.iter().map(|f| f.2).sum();
        let mut count = files.len();
        for (_, path, len) in files {
            if count <= max_files && bytes <= max_bytes {
                break;
            }
            let _ = std::fs::remove_file(path);
            count -= 1;
            bytes -= len;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut d = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        d.extend(w.to_be_bytes());
        d.extend(h.to_be_bytes());
        d
    }

    fn anim() -> Value {
        json!({ "v": "5.7", "fr": 30, "ip": 0, "op": 60, "w": 320, "h": 320,
                "assets": [], "layers": [{ "ty": 4, "shapes": [] }] })
    }

    fn kind(v: &Value) -> Option<StickerKind> {
        check_file(v.to_string().as_bytes())
    }

    #[test]
    fn marks_only_from_the_program() {
        let s = sticker("55", " Śpiący {kot}\n: mru ").unwrap();
        assert_eq!(s.name, "Śpiący kot : mru");
        assert!(sticker("../5", "x").is_none() && sticker("", "x").is_none());
        assert_eq!(sticker("5", " ").unwrap().name, "naklejka");
        let typed = defuse("hej {sticker:55:kot}");
        assert_eq!(typed.len(), "hej {sticker:55:kot}".len());
        assert_eq!(as_text(&typed), typed);
        let body = with_marks("hej", std::slice::from_ref(&s));
        assert_eq!(body, "hej\n{sticker:55:Śpiący kot : mru}");
        assert_eq!(as_text(&body), "hej\n[naklejka: Śpiący kot : mru]");
        assert_eq!(only(&body), None);
        assert_eq!(only(&with_marks("", std::slice::from_ref(&s))), Some(s));
        for bad in [
            "{sticker:55}",
            "{sticker:A:x}",
            "{sticker:55:x",
            "{sticker:55:}",
        ] {
            assert_eq!(only(bad), None);
            assert_eq!(as_text(bad), bad);
        }
    }

    #[test]
    fn files_are_checked_by_content() {
        assert_eq!(
            check_file(&png(320, 320)),
            Some(StickerKind::Image(ImageKind::Png))
        );
        assert_eq!(check_file(&png(320, 90_000)), None);
        assert_eq!(check_file(&png(0, 10)), None);
        assert_eq!(check_file(b"\x89PNG\r\n\x1a\n"), None);
        assert_eq!(
            check_file(b"GIF89a\x40\x01\x40\x01"),
            Some(StickerKind::Image(ImageKind::Gif))
        );
        assert_eq!(check_file(b"<svg/>"), None);
        assert_eq!(check_file(b"{}"), None);
        assert_eq!(check_file(&vec![b' '; MAX_STICKER_FILE + 1]), None);
        assert_eq!(kind(&anim()), Some(StickerKind::Lottie));
    }

    #[test]
    fn dangerous_animations_are_rejected() {
        let with = |k: &str, v: Value| {
            let mut a = anim();
            a[k] = v;
            kind(&a)
        };
        assert_eq!(with("w", json!(100_000)), None);
        assert_eq!(with("fr", json!(0)), None);
        assert_eq!(with("op", json!(1e9)), None);
        assert_eq!(with("layers", json!(null)), None);
        // Zasoby i czcionki z sieci.
        assert_eq!(
            with(
                "assets",
                json!([{ "id": "a", "u": "https://x.pl/", "p": "a.png" }])
            ),
            None
        );
        assert!(
            with(
                "assets",
                json!([{ "id": "a", "p": "data:image/png;base64,AA", "e": 1 }])
            )
            .is_some()
        );
        assert_eq!(
            with(
                "fonts",
                json!({ "list": [{ "fPath": "https://x.pl/a.ttf" }] })
            ),
            None
        );
        // Kompozycja w samej sobie i wykładniczo zagnieżdżone.
        assert_eq!(
            with(
                "assets",
                json!([{ "id": "a", "layers": [{ "refId": "a" }] }])
            ),
            Some(StickerKind::Lottie)
        );
        let mut a = anim();
        a["assets"] = json!([{ "id": "a", "layers": [{ "refId": "a" }] }]);
        a["layers"] = json!([{ "refId": "a" }]);
        assert_eq!(kind(&a), None);
        let twenty = |id: &str| vec![json!({ "refId": id }); 20];
        a["assets"] = json!([{ "id": "a", "layers": twenty("b") }, { "id": "b", "layers": twenty("c") },
                             { "id": "c", "layers": twenty("d") }]);
        assert_eq!(kind(&a), None);
        // Powielacz.
        let rp = |c: Value| {
            with(
                "layers",
                json!([{ "shapes": [{ "ty": "rp", "c": { "k": c } }] }]),
            )
        };
        assert!(rp(json!(5)).is_some());
        assert_eq!(rp(json!(1e6)), None);
        assert_eq!(rp(json!([{ "s": [1e6] }])), None);
    }

    #[test]
    fn store_keeps_checked_files_within_limits() {
        let dir = std::env::temp_dir().join(format!("hejka-naklejki-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let s = StickerStore::new(&dir, "siec");
        assert!(s.put("../a", &png(1, 1)).is_err() && s.put("a", b"tekst").is_err());
        for id in ["a", "b", "c"] {
            s.put(id, &png(8, 8)).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        assert_eq!(s.get("a").unwrap().1, png(8, 8));
        assert!(s.get("../a").is_none());
        s.prune(2, u64::MAX);
        assert!(s.get("a").is_none() && s.get("b").is_some());
        s.prune(10, 24);
        assert!(s.get("b").is_none() && s.get("c").is_some());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
