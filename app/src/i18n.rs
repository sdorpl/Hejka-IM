//! Język programu: katalogi tłumaczeń wbudowane w program, wybór przy starcie i przekazanie do okien.
//! Mechanizm – [`hejka_core::i18n`]; dodawanie języka – `docs/TLUMACZENIA.md`.

use std::ffi::OsStr;

use hejka_core::i18n::{self, Catalog, LANGUAGES};
use serde::Serialize;

/// Katalogi `app/lang/<kod>.json` języków z [`LANGUAGES`] poza polskim.
const CATALOGS: &[(&str, &str)] = &[("en", include_str!("../lang/en.json"))];

/// Test tłumaczeń: plik katalogu spoza programu (np. z `tools/i18n.py pseudo`). Działa tylko z osobnym
/// katalogiem danych, jak tryb telefonu w teście okien.
const TEST_ENV: &str = "HEJKA_TEST_LANG";

fn test_file<'a>(file: Option<&'a OsStr>, data_dir: Option<&OsStr>) -> Option<&'a OsStr> {
    file.filter(|f| !f.is_empty() && data_dir.is_some_and(|d| !d.is_empty()))
}

/// Ustawia język z ustawień; wołane przed otwarciem pierwszego okna. Zły katalog – polski i błąd w konsoli.
pub fn init(language: &str) {
    let file = std::env::var_os(TEST_ENV);
    let data_dir = std::env::var_os(crate::DATA_DIR_ENV);
    let catalog = if let Some(path) = test_file(file.as_deref(), data_dir.as_deref()) {
        Some(
            std::fs::read_to_string(path)
                .map_err(|e| e.to_string())
                .and_then(|s| Catalog::parse(&s)),
        )
    } else {
        CATALOGS
            .iter()
            .find(|(code, _)| *code == language)
            .map(|(_, json)| Catalog::parse(json))
    };
    match catalog {
        Some(Ok(c)) => i18n::set(Some(c)),
        Some(Err(e)) => {
            eprintln!("Hejka IM: tłumaczenie: {e}");
            i18n::set(None);
        }
        None => i18n::set(None),
    }
}

/// Zdarzenia zapisane w poprzednim języku – w bieżącym (katalogi czytane tylko, gdy są potrzebne).
pub fn restate_events(events: &mut hejka_core::events::Events) {
    if !events.in_other_language(&i18n::language()) {
        return;
    }
    let all: Vec<Catalog> = CATALOGS
        .iter()
        .filter_map(|(_, json)| Catalog::parse(json).ok())
        .collect();
    events.restate(i18n::current().as_deref(), &all);
}

/// Znacznik dla okien (przed skryptami strony): katalog bieżącego języka. Polski – bez znacznika.
fn window_script() -> Option<String> {
    let json = i18n::current_json()?;
    Some(format!("window.__HEJKA_LANG__ = {json};"))
}

/// Dokłada oknu katalog tłumaczeń (`app/ui/i18n.js`); każde okno programu przechodzi przez tę funkcję.
pub fn with_language<'a, M: tauri::Manager<tauri::Wry>>(
    b: tauri::WebviewWindowBuilder<'a, tauri::Wry, M>,
) -> tauri::WebviewWindowBuilder<'a, tauri::Wry, M> {
    match window_script() {
        Some(script) => b.initialization_script(script),
        None => b,
    }
}

#[derive(Serialize)]
pub struct LanguageItem {
    code: &'static str,
    name: &'static str,
}

/// Języki do wyboru (Ustawienia → Język).
#[tauri::command]
pub fn languages() -> Vec<LanguageItem> {
    LANGUAGES
        .iter()
        .map(|(code, name)| LanguageItem { code, name })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Każdy język ma poprawny katalog, każdy katalog – język.
    #[test]
    fn every_language_has_catalog() {
        assert_eq!(LANGUAGES[0].0, i18n::SOURCE);
        assert_eq!(CATALOGS.len() + 1, LANGUAGES.len());
        for (code, name) in &LANGUAGES[1..] {
            let (_, json) = CATALOGS.iter().find(|(c, _)| c == code).expect(code);
            let c = Catalog::parse(json).unwrap_or_else(|e| panic!("{code}: {e}"));
            assert_eq!((c.language(), c.name()), (*code, *name));
        }
    }

    /// Pliki `app/lang/` dają się wczytać, także języki jeszcze niewłączone w [`LANGUAGES`].
    #[test]
    fn catalog_files_are_valid() {
        let lang = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("lang");
        for file in std::fs::read_dir(lang).unwrap() {
            let path = file.unwrap().path();
            let json = std::fs::read_to_string(&path).unwrap();
            let c = Catalog::parse(&json).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            assert_eq!(path.file_stem().unwrap(), c.language());
        }
    }

    /// Zdania zdarzeń z prawdziwego katalogu: na angielski i z powrotem.
    #[test]
    fn event_texts_change_language() {
        let en = Catalog::parse(CATALOGS[0].1).unwrap();
        for text in [
            "Odebrano plik wakacje: dzień 1.jpg",
            "Prośba o autoryzację – Ola",
            "Prośba o autoryzację",
            "Zaproszenie od Ola: wpadnij na chwilę",
            "Kontakt jest już dostępny („Daj mi znać”)",
            "Odrzucono albo cofnięto autoryzację",
        ] {
            let there = i18n::restate(text, None, Some(&en)).expect(text);
            assert_ne!(there, text);
            assert_eq!(
                i18n::restate(&there, Some(&en), None).as_deref(),
                Some(text)
            );
        }
    }

    #[test]
    fn test_file_needs_separate_data_dir() {
        let f = Some(OsStr::new("/tmp/x.json"));
        assert!(test_file(f, Some(OsStr::new("/tmp/dane"))).is_some());
        assert!(test_file(f, None).is_none());
        assert!(test_file(f, Some(OsStr::new(""))).is_none());
        assert!(test_file(Some(OsStr::new("")), Some(OsStr::new("/tmp/dane"))).is_none());
    }

    /// Każda strona okna wczytuje `i18n.js` jako pierwszy skrypt (tłumaczenie przed resztą kodu).
    #[test]
    fn every_window_loads_i18n_first() {
        let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let mut pages = 0;
        for file in std::fs::read_dir(ui).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_none_or(|e| e != "html") {
                continue;
            }
            let html = std::fs::read_to_string(&path).unwrap();
            let first = html.find("<script").expect("strona bez skryptów");
            assert!(
                html[first..].starts_with("<script src=\"i18n.js\" defer></script>"),
                "{}: i18n.js nie jest pierwszy",
                path.display()
            );
            pages += 1;
        }
        assert!(pages > 30);
    }
}
