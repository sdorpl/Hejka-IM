//! Własne emoji sieci wtyczek (API 3, od 0.9.23): znacznik `{emoji:<id>:<nazwa>}` w treści
//! i reakcjach, zestawy emoji do okna wyboru i pamięć obrazków w katalogu danych.
//!
//! Znacznik przepuszcza rdzeń tylko dla emoji wymienionych przez wtyczkę przy wiadomości – taki
//! sam tekst wpisany przez rozmówcę staje się zwykłym `:nazwa:`.

use std::path::{Path, PathBuf};

use crate::media::{self, ImageKind};
use crate::store::{self, StoreError};

pub const EMOJI_MARK: &str = "{emoji:";
/// Najdłuższy identyfikator i nazwa emoji.
pub const MAX_EMOJI_ID: usize = 32;
pub const MAX_EMOJI_NAME: usize = 32;
/// Największy obrazek emoji.
pub const MAX_EMOJI_IMAGE: usize = 256 * 1024;
/// Katalog obrazków emoji w katalogu danych programu (podkatalog – identyfikator wtyczki).
pub const EMOJI_DIR: &str = "emoji";
/// Najwięcej obrazków jednej wtyczki w pamięci; ponad to znikają najdawniej zapisane.
pub const MAX_EMOJI_FILES: usize = 4000;

/// Identyfikator emoji – bywa nazwą pliku: małe litery i cyfry ASCII, `_`, `-`.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_EMOJI_ID
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
}

/// Nazwa emoji (bez dwukropków): litery i cyfry ASCII, `_`, `-`, `~`.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_EMOJI_NAME
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'~'))
}

/// Zamienia poprawne znaczniki: `f(id, nazwa)` daje tekst w ich miejsce, reszta bez zmian.
fn replace_marks(body: &str, f: impl Fn(&str, &str) -> String) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(at) = rest.find(EMOJI_MARK) {
        out.push_str(&rest[..at]);
        let after = &rest[at + EMOJI_MARK.len()..];
        let mark = after
            .split_once('}')
            .and_then(|(m, tail)| m.split_once(':').map(|(id, name)| (id, name, tail)))
            .filter(|(id, name, _)| valid_id(id) && valid_name(name));
        match mark {
            Some((id, name, tail)) => {
                out.push_str(&f(id, name));
                rest = tail;
            }
            None => {
                out.push_str(EMOJI_MARK);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Znaczniki jako `:nazwa:` – powiadomienia, podglądy, wyszukiwanie.
pub fn as_text(body: &str) -> String {
    if !body.contains(EMOJI_MARK) {
        return body.to_owned();
    }
    replace_marks(body, |_, name| format!(":{name}:"))
}

/// Znaczniki emoji spoza `ids` jako `:nazwa:`; wymienione zostają.
pub fn keep_listed(body: &str, ids: &[String]) -> String {
    replace_marks(body, |id, name| {
        if ids.iter().any(|i| i == id) {
            format!("{EMOJI_MARK}{id}:{name}}}")
        } else {
            format!(":{name}:")
        }
    })
}

/// Obrazek emoji sprawdzony: PNG, GIF albo WebP w limicie [`MAX_EMOJI_IMAGE`].
pub fn check_image(data: &[u8]) -> Option<ImageKind> {
    if data.is_empty() || data.len() > MAX_EMOJI_IMAGE {
        return None;
    }
    media::sniff(data).filter(|k| *k != ImageKind::Jpeg)
}

/// Pamięć obrazków emoji jednej wtyczki. Obrazek emoji o danym identyfikatorze się nie zmienia.
pub struct EmojiStore {
    dir: PathBuf,
}

impl EmojiStore {
    /// `dir` – katalog [`EMOJI_DIR`], `plugin` – identyfikator zainstalowanej wtyczki (sprawdzony
    /// przy instalacji).
    pub fn new(dir: &Path, plugin: &str) -> Self {
        Self {
            dir: dir.join(plugin),
        }
    }

    pub fn get(&self, id: &str) -> Option<(ImageKind, Vec<u8>)> {
        if !valid_id(id) {
            return None;
        }
        let path = self.dir.join(id);
        if std::fs::metadata(&path).ok()?.len() > MAX_EMOJI_IMAGE as u64 {
            return None;
        }
        let data = std::fs::read(path).ok()?;
        Some((check_image(&data)?, data))
    }

    pub fn put(&self, id: &str, data: &[u8]) -> Result<(), String> {
        if !valid_id(id) || check_image(data).is_none() {
            return Err("zły obrazek emoji".into());
        }
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        store::write_atomic(&self.dir.join(id), data).map_err(|e: StoreError| e.to_string())
    }

    /// Usuwa najdawniej zapisane obrazki ponad `max`.
    pub fn prune(&self, max: usize) {
        let Ok(dir) = std::fs::read_dir(&self.dir) else {
            return;
        };
        let mut files: Vec<_> = dir
            .flatten()
            .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
            .collect();
        if files.len() <= max {
            return;
        }
        files.sort();
        let extra = files.len() - max;
        for (_, path) in files.into_iter().take(extra) {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nreszta";

    #[test]
    fn marks_become_text_or_stay() {
        let body = "Hej {emoji:9:kot}{emoji:10:Pies_2} {emoji:../x:a} {emoji:9} {emoji:";
        assert_eq!(
            as_text(body),
            "Hej :kot::Pies_2: {emoji:../x:a} {emoji:9} {emoji:"
        );
        assert_eq!(
            keep_listed(body, &["9".into()]),
            "Hej {emoji:9:kot}:Pies_2: {emoji:../x:a} {emoji:9} {emoji:"
        );
        assert_eq!(as_text("{emoji:{emoji:9:kot}"), "{emoji::kot:");
    }

    #[test]
    fn names_and_ids() {
        assert!(valid_id("1234567890123456789") && valid_id("a_b-c"));
        for bad in ["", "A", "a/b", "..", "a.png", &"1".repeat(33)] {
            assert!(!valid_id(bad), "{bad}");
        }
        assert!(valid_name("Kot~1") && !valid_name("k:t") && !valid_name("") && !valid_name("ż"));
    }

    #[test]
    fn store_checks_images_and_prunes() {
        let dir = std::env::temp_dir().join(format!("hejka-emoji-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let s = EmojiStore::new(&dir, "demo");
        assert!(s.get("9").is_none());
        s.put("9", PNG).unwrap();
        assert_eq!(s.get("9"), Some((ImageKind::Png, PNG.to_vec())));
        assert!(s.put("../9", PNG).is_err());
        assert!(s.put("8", &[0xff, 0xd8, 0xff, 0]).is_err());
        assert!(s.put("8", b"<svg/>").is_err());
        let mut big = PNG.to_vec();
        big.resize(MAX_EMOJI_IMAGE + 1, 0);
        assert!(s.put("8", &big).is_err());
        s.put("8", PNG).unwrap();
        s.prune(1);
        assert_eq!(
            [s.get("8"), s.get("9")]
                .iter()
                .filter(|x| x.is_some())
                .count(),
            1
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
