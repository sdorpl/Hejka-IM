//! Skórki wbudowane w program obok skórki „standard”: przykładowe skórki z `docs/przyklady/`
//! (lista – `build.rs`). Są tylko do odczytu i nie trafiają do katalogu danych; sprawdza się je przy każdym
//! użyciu tak samo jak zainstalowaną paczkę, więc błąd w skórce nie psuje programu.
//!
//! Zainstalowana paczka o tym samym identyfikatorze zastępuje skórkę wbudowaną w tej samej albo nowszej
//! wersji ([`is_newer`]; ta sama – autor poprawia skórkę bez przebudowy programu). Starsza kopia (np. sprzed
//! wbudowania) zostaje na dysku, ale nie jest używana.

use crate::{Error, Files, Kind, MANIFEST, MAX_MANIFEST_BYTES, Manifest};
use hejka_core::tr;

include!(concat!(env!("OUT_DIR"), "/bundled_skins.rs"));

/// Pliki skórki wbudowanej.
pub(crate) struct BundledFiles(SkinFiles);

impl Files for BundledFiles {
    fn read(&self, path: &str, max: usize) -> Option<Vec<u8>> {
        let path = crate::zip::clean_path(path)?;
        self.0
            .iter()
            .find(|(p, _)| *p == path)
            .filter(|(_, data)| data.len() <= max)
            .map(|(_, data)| data.to_vec())
    }

    fn list(&self, dir: &str) -> Vec<String> {
        crate::list_names(self.0.iter().map(|(p, _)| *p), dir)
    }
}

/// Identyfikatory skórek wbudowanych (bez „standard”).
pub fn ids() -> impl Iterator<Item = &'static str> {
    BUNDLED_SKINS.iter().map(|(id, _)| *id)
}

/// Czy `id` to skórka wbudowana (bez „standard”).
pub fn contains(id: &str) -> bool {
    ids().any(|b| b == id)
}

/// Opis i pliki skórki wbudowanej; `None` – nie ma takiej. Opis sprawdzany jak w paczce.
pub(crate) fn skin(id: &str) -> Option<Result<(Manifest, BundledFiles), Error>> {
    let (_, files) = BUNDLED_SKINS.iter().find(|(b, _)| *b == id)?;
    let files = BundledFiles(files);
    Some((|| {
        let bytes = files
            .read(MANIFEST, MAX_MANIFEST_BYTES)
            .ok_or_else(|| Error::Package(tr!("brak pliku {file}", file = MANIFEST)))?;
        let m = Manifest::parse(&bytes)?;
        if m.kind != Kind::Skin || m.id != id {
            return Err(Error::Package(tr!(
                "rodzaj albo identyfikator w opisie nie zgadza się ze skórką wbudowaną"
            )));
        }
        Ok((crate::lang::localized(m, &files), files))
    })())
}

/// Wersja skórki wbudowanej (`None` – nie ma takiej albo jest uszkodzona).
pub(crate) fn version(id: &str) -> Option<String> {
    skin(id)?.ok().map(|(m, _)| m.version)
}

/// Numery wersji „1.2.10” → [1, 2, 10]; część nieliczbowa liczy się jako 0.
fn numbers(v: &str) -> Vec<u64> {
    let mut n: Vec<u64> = v
        .trim()
        .split(['.', '-', ' '])
        .take(8)
        .map(|p| {
            let digits: String = p
                .chars()
                .take_while(char::is_ascii_digit)
                .take(18)
                .collect();
            digits.parse().unwrap_or(0)
        })
        .collect();
    while n.last() == Some(&0) {
        n.pop();
    }
    n
}

/// Czy wersja `a` jest nowsza od `b` (porównanie liczbowe po kropkach: 1.10 > 1.9).
pub fn is_newer(a: &str, b: &str) -> bool {
    numbers(a) > numbers(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skin;

    #[test]
    fn every_example_skin_is_bundled_and_valid() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/przyklady");
        let mut examples = Vec::new();
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let manifest = std::fs::read(e.path().join(MANIFEST)).unwrap();
            let m = Manifest::parse(&manifest).unwrap();
            // „standard-2-6-modern” to skórka „standard” (skin.rs).
            if m.kind == Kind::Skin && m.id != "standard-2-6-modern" {
                examples.push(m.id);
            }
        }
        examples.sort();
        let bundled: Vec<String> = ids().map(str::to_owned).collect();
        assert_eq!(bundled, examples, "lista SKINS w build.rs");
        for id in ids() {
            let (m, files) = skin(id).unwrap().unwrap();
            let style = skin::load(&m, &files).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert!(
                style.template_errors.is_empty(),
                "{id}: {:?}",
                style.template_errors
            );
            assert!(
                style.outside_contract.is_empty(),
                "{id}: {:?}",
                style.outside_contract
            );
            for kind in ["list", "chat"] {
                let path = style
                    .previews
                    .get(kind)
                    .unwrap_or_else(|| panic!("{id}: brak podglądu {kind}"));
                skin::preview(&files, path).unwrap_or_else(|e| panic!("{id}: podgląd {kind}: {e}"));
            }
        }
    }

    #[test]
    fn files_are_read_by_clean_path_and_limit() {
        let id = ids().next().unwrap();
        let (_, files) = skin(id).unwrap().unwrap();
        assert!(files.read(MANIFEST, MAX_MANIFEST_BYTES).is_some());
        assert!(
            files
                .read("skin/../addon.json", MAX_MANIFEST_BYTES)
                .is_none()
        );
        assert!(files.read("/addon.json", MAX_MANIFEST_BYTES).is_none());
        assert!(files.read("../addon.json", MAX_MANIFEST_BYTES).is_none());
        assert!(files.read("brak.css", 1000).is_none());
        assert!(files.read(MANIFEST, 1).is_none());
        assert!(skin("nie-ma-takiej").is_none());
    }

    #[test]
    fn versions_compare_by_numbers() {
        assert!(is_newer("1.10", "1.9"));
        assert!(is_newer("2", "1.9.9"));
        assert!(!is_newer("1.0", "1"));
        assert!(!is_newer("1.1", "1.1"));
        assert!(!is_newer("abc", "0"));
        assert!(is_newer("1.2-beta", "1.1"));
    }
}
