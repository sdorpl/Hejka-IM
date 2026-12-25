//! Tłumaczenia dodatku (od 0.9.29): sekcja `languages` na najwyższym poziomie opisu – starszy program ją
//! pomija i pokazuje teksty polskie.
//!
//! ```json
//! "languages": { "en": "lang/en.json" }
//! ```
//!
//! Plik ma format katalogu programu (`app/lang/<kod>.json`, [`hejka_core::i18n::Catalog`]): kluczem jest
//! tekst z opisu albo kodu dodatku. Program tłumaczy nim opis dodatku ([`localized`]), a katalog bieżącego
//! języka oddaje wtyczce przy starcie ([`texts`]).

use std::collections::BTreeMap;

use hejka_core::i18n::{self, Catalog};
use hejka_core::tr;
use serde_json::Value;

use crate::zip::clean_path;
use crate::{Error, Files, Manifest, clean_text};

/// Największy plik tłumaczeń dodatku.
pub const MAX_FILE: usize = 512 * 1024;
/// Najwięcej języków dodatku.
pub const MAX_LANGUAGES: usize = 32;

/// Sekcje opisu z tekstami dla użytkownika i pola, które je niosą.
const SECTIONS: [&str; 3] = ["plugin", "location", "space_commands"];
const KEYS: [&str; 5] = ["label", "group", "help", "description", "reason"];

fn bad(m: impl std::fmt::Display) -> Error {
    Error::Package(format!("languages: {m}"))
}

/// Języki z opisu: kod → ścieżka pliku.
fn declared(m: &Manifest) -> Result<BTreeMap<String, String>, Error> {
    let Some(v) = m.section("languages") else {
        return Ok(BTreeMap::new());
    };
    let raw: BTreeMap<String, String> = serde_json::from_value(v.clone()).map_err(bad)?;
    if raw.len() > MAX_LANGUAGES {
        return Err(bad(tr!("najwięcej {max} języków", max = MAX_LANGUAGES)));
    }
    raw.into_iter()
        .map(|(code, path)| {
            let shown = clean_text(&code, 20, false);
            if code == i18n::SOURCE {
                return Err(bad(tr!(
                    "polski jest językiem źródłowym i nie ma pliku tłumaczeń"
                )));
            }
            let path = clean_path(&path)
                .filter(|p| p.to_ascii_lowercase().ends_with(".json"))
                .ok_or_else(|| {
                    bad(tr!(
                        "tłumaczenie „{language}” musi być plikiem .json w paczce",
                        language = shown
                    ))
                })?;
            Ok((code, path))
        })
        .collect()
}

fn catalog(files: &dyn Files, code: &str, path: &str) -> Result<Catalog, Error> {
    let data = files.read(path, MAX_FILE).ok_or_else(|| {
        bad(tr!(
            "brak pliku {file} albo jest za duży (najwięcej {max} KiB)",
            file = path,
            max = MAX_FILE / 1024
        ))
    })?;
    let text = std::str::from_utf8(&data).map_err(|e| bad(format!("{path}: {e}")))?;
    let c = Catalog::parse(text).map_err(|e| bad(format!("{path}: {e}")))?;
    if c.language() != code {
        return Err(bad(tr!(
            "{file}: inny kod języka niż „{language}” z opisu",
            file = path,
            language = code
        )));
    }
    Ok(c)
}

/// Katalog bieżącego języka programu; zły plik po instalacji – jak brak tłumaczenia.
fn current(m: &Manifest, files: &dyn Files) -> Option<Catalog> {
    m.section("languages")?;
    let language = i18n::language();
    let path = declared(m).ok()?.remove(&language)?;
    catalog(files, &language, &path).ok()
}

fn walk(v: &mut Value, c: &Catalog) {
    match v {
        Value::Array(list) => list.iter_mut().for_each(|v| walk(v, c)),
        Value::Object(map) => {
            for (k, v) in map {
                match v {
                    Value::String(s) if KEYS.contains(&k.as_str()) => *s = c.get(s).to_owned(),
                    _ => walk(v, c),
                }
            }
        }
        _ => {}
    }
}

fn translated(m: &Manifest, c: &Catalog) -> Manifest {
    let mut m = m.clone();
    // Klucze z opisu bez przycinania – długi opis dodatku program skraca dopiero przy pokazaniu.
    let text = |k: &str| m.body.get(k).and_then(Value::as_str).unwrap_or_default();
    let name = clean_text(c.get(text("name")), 64, false);
    let description = clean_text(c.get(text("description")), 1024, true);
    if !name.is_empty() {
        m.name = name;
    }
    m.description = description;
    for section in SECTIONS {
        if let Some(v) = m.body.get_mut(section) {
            walk(v, c);
        }
    }
    m
}

/// Opis dodatku w bieżącym języku programu; bez tłumaczenia – ten sam.
pub(crate) fn localized(m: Manifest, files: &dyn Files) -> Manifest {
    match current(&m, files) {
        Some(c) => translated(&m, &c),
        None => m,
    }
}

/// Teksty bieżącego języka dla wtyczki: `{ "language", "texts" }`.
pub(crate) fn texts(m: &Manifest, files: &dyn Files) -> Option<Value> {
    Some(current(m, files)?.to_value())
}

/// Sprawdzenie paczki: każdy plik jest poprawny, a opis po przetłumaczeniu nadal przechodzi `check`
/// (np. napis nie za długi) – błąd wychodzi przy pakowaniu, nie u użytkownika innego języka.
pub(crate) fn check(
    m: &Manifest,
    files: &dyn Files,
    check: impl Fn(&Manifest, &dyn Files) -> Result<(), Error>,
) -> Result<(), Error> {
    for (code, path) in declared(m)? {
        let c = catalog(files, &code, &path)?;
        check(&translated(m, &c), files).map_err(|e| bad(format!("{path}: {e}")))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mem(BTreeMap<String, Vec<u8>>);

    impl Files for Mem {
        fn read(&self, path: &str, max: usize) -> Option<Vec<u8>> {
            self.0.get(path).filter(|d| d.len() <= max).cloned()
        }
    }

    fn sample(languages: &str) -> Manifest {
        Manifest::parse(
            format!(
                r#"{{"format":1,"kind":"plugin","id":"p","name":"Przykład","description":"Opis",
                "languages":{languages},"location":{{"reason":"Osoby z okolicy"}},
                "plugin":{{"api":3,"script":"plugin.js","commands":[
                    {{"id":"opis","label":"Pokaż","place":"program","group":"Grupa"}}],
                  "settings":[{{"id":"x","label":"Pole","type":"text","default":"Pole","help":"Pomoc"}}]}}}}"#
            )
            .as_bytes(),
        )
        .unwrap()
    }

    fn files(texts: &str) -> Mem {
        Mem(BTreeMap::from([
            ("plugin.js".to_owned(), b"1".to_vec()),
            (
                "lang/en.json".to_owned(),
                format!(r#"{{"language":"en","name":"English","texts":{texts}}}"#).into_bytes(),
            ),
        ]))
    }

    fn load(m: &Manifest, files: &dyn Files) -> Result<(), Error> {
        crate::plugin::load(m, files).map(|_| ())
    }

    #[test]
    fn manifest_texts_are_translated_and_ids_are_not() {
        let m = sample(r#"{"en":"lang/en.json"}"#);
        let f = files(
            r#"{"Przykład":"Example","Opis":"About","opis":"zły","Pokaż":"Show","Grupa":"Group",
                "Pole":"Field","Pomoc":"","Osoby z okolicy":"People nearby"}"#,
        );
        check(&m, &f, load).unwrap();
        let c = catalog(&f, "en", "lang/en.json").unwrap();
        let t = translated(&m, &c);
        assert_eq!(
            (t.name.as_str(), t.description.as_str()),
            ("Example", "About")
        );
        let (p, _) = crate::plugin::load(&t, &f).unwrap();
        assert_eq!(p.location.as_deref(), Some("People nearby"));
        let cmd = &p.commands[0];
        assert_eq!(
            (cmd.id.as_str(), cmd.label.as_str(), cmd.group.as_deref()),
            ("opis", "Show", Some("Group"))
        );
        let s = &p.settings[0];
        // Wartość domyślna to dane, nie napis; puste tłumaczenie zostawia tekst polski.
        assert_eq!(
            (s.label.as_str(), &s.default),
            ("Field", &Value::from("Pole"))
        );
        assert_eq!(s.help.as_deref(), Some("Pomoc"));
        // Program po polsku – bez zmian i bez katalogu dla wtyczki.
        assert_eq!(localized(m.clone(), &f).name, "Przykład");
        assert!(texts(&m, &f).is_none());
    }

    #[test]
    fn bad_translations_stop_the_package() {
        let ok = files("{}");
        for languages in [
            r#"{"pl":"lang/en.json"}"#,
            r#"{"de":"lang/en.json"}"#,
            r#"{"en":"../en.json"}"#,
            r#"{"en":"lang/brak.json"}"#,
            r#"{"en":"plugin.js"}"#,
            r#"["en"]"#,
        ] {
            assert!(check(&sample(languages), &ok, load).is_err(), "{languages}");
        }
        let m = sample(r#"{"en":"lang/en.json"}"#);
        for texts in [
            r#"{"Pokaż {n}":"Show"}"#.to_owned(),
            format!(r#"{{"Osoby z okolicy":"{}"}}"#, "\\u0001"),
        ] {
            assert!(check(&m, &files(&texts), load).is_err(), "{texts}");
        }
        assert!(check(&m, &files("{}"), load).is_ok());
    }
}
