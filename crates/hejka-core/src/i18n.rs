//! Wielojęzyczność interfejsu. Językiem źródłowym jest polski: kluczem tłumaczenia jest polski tekst z kodu,
//! więc bez katalogu (albo bez wpisu) program pokazuje tekst polski. Ten sam katalog (`app/lang/<kod>.json`)
//! służy rdzeniowi (`tr!`, `trn!`) i oknom (`app/ui/i18n.js`). Opis: `docs/TLUMACZENIA.md`.
//!
//! Tłumaczymy tylko teksty programu – nigdy danych z sieci (nazwy, opisy, wiadomości).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, PoisonError, RwLock};

use intl_pluralrules::{PluralCategory, PluralRuleType, PluralRules};
use serde::{Deserialize, Serialize};
use unic_langid::LanguageIdentifier;

mod restate;
pub use restate::{is_written_in, restate};

/// Język źródłowy tekstów w kodzie.
pub const SOURCE: &str = "pl";

/// Języki do wyboru w ustawieniach: kod i nazwa własna. Każdy poza [`SOURCE`] ma katalog `app/lang/<kod>.json`.
pub const LANGUAGES: &[(&str, &str)] = &[(SOURCE, "Polski"), ("en", "English")];

/// Czy to język, który program ma (wartość z pliku ustawień albo z okna).
pub fn is_language(code: &str) -> bool {
    LANGUAGES.iter().any(|(c, _)| *c == code)
}

/// Największy katalog tłumaczeń.
const MAX_CATALOG: usize = 4 * 1024 * 1024;
const CATEGORIES: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum Entry {
    Text(String),
    /// Odmiana przez liczby: kategoria CLDR („one”, „few”, „many”, „other”…) → tekst.
    Plural(BTreeMap<String, String>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    language: String,
    name: String,
    texts: BTreeMap<String, Entry>,
}

/// Sprawdzony katalog tłumaczeń jednego języka.
pub struct Catalog {
    language: String,
    name: String,
    texts: BTreeMap<String, Entry>,
    rules: Option<PluralRules>,
}

impl std::fmt::Debug for Catalog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Catalog({}, {})", self.language, self.texts.len())
    }
}

impl Catalog {
    /// Czyta i sprawdza katalog. Puste tłumaczenie znaczy „jeszcze nie przetłumaczone” (zostaje polski tekst).
    /// Pola `{nazwa}` w tłumaczeniu muszą być te same co w tekście polskim.
    pub fn parse(json: &str) -> Result<Self, String> {
        if json.len() > MAX_CATALOG {
            return Err("Katalog tłumaczeń jest za duży".into());
        }
        let file: File = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let tag = &file.language;
        let id: LanguageIdentifier = tag
            .parse()
            .map_err(|_| format!("Zły kod języka: {tag:?}"))?;
        for (key, entry) in &file.texts {
            let wanted = fields(key);
            match entry {
                Entry::Text(t) => {
                    if !t.is_empty() && fields(t) != wanted {
                        return Err(format!("Inne pola niż w tekście polskim: {key:?}"));
                    }
                }
                Entry::Plural(forms) => {
                    let known = forms.keys().all(|k| CATEGORIES.contains(&k.as_str()));
                    if !known || !forms.contains_key("other") {
                        return Err(format!("Złe formy liczby mnogiej: {key:?}"));
                    }
                    if forms.values().any(|t| !fields(t).is_subset(&wanted)) {
                        return Err(format!("Nieznane pole w odmianie: {key:?}"));
                    }
                }
            }
        }
        // Zasady odmiany – z samego języka („en-US” → „en”); nieznany język – zawsze „other”.
        let base = LanguageIdentifier::from_parts(id.language, None, None, &[]);
        let rules = PluralRules::create(base, PluralRuleType::CARDINAL).ok();
        Ok(Self {
            language: file.language,
            name: file.name,
            texts: file.texts,
            rules,
        })
    }

    pub fn language(&self) -> &str {
        &self.language
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Tłumaczenie tekstu z katalogu dodatku; bez wpisu – ten sam tekst.
    pub fn get<'a>(&'a self, source: &'a str) -> &'a str {
        self.text(source)
    }

    /// Katalog dla okien i wtyczek: `{ "language", "texts" }`.
    pub fn to_value(&self) -> serde_json::Value {
        serde_json::json!({ "language": self.language, "texts": self.texts })
    }

    fn text<'a>(&'a self, source: &'a str) -> &'a str {
        match self.texts.get(source) {
            Some(Entry::Text(t)) if !t.is_empty() => t,
            _ => source,
        }
    }

    fn plural(&self, n: u64, forms: [&str; 3]) -> Option<&str> {
        let Some(Entry::Plural(t)) = self.texts.get(&forms.join("|")) else {
            return None;
        };
        let category = self.rules.as_ref().and_then(|r| r.select(n).ok());
        let category = match category {
            Some(PluralCategory::ZERO) => "zero",
            Some(PluralCategory::ONE) => "one",
            Some(PluralCategory::TWO) => "two",
            Some(PluralCategory::FEW) => "few",
            Some(PluralCategory::MANY) => "many",
            Some(PluralCategory::OTHER) | None => "other",
        };
        t.get(category)
            .filter(|s| !s.is_empty())
            .or_else(|| t.get("other"))
            .map(String::as_str)
            .filter(|s| !s.is_empty())
    }
}

/// Miejsca pól `{nazwa}` w tekście: (początek, koniec, nazwa).
fn slots(text: &str) -> Vec<(usize, usize, &str)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(open) = text[from..].find('{').map(|i| from + i) {
        let name_at = open + 1;
        let len = text[name_at..]
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(0);
        let end = name_at + len;
        if len > 0 && text[end..].starts_with('}') {
            out.push((open, end + 1, &text[name_at..end]));
            from = end + 1;
        } else {
            from = name_at;
        }
    }
    out
}

fn fields(text: &str) -> BTreeSet<&str> {
    slots(text).into_iter().map(|(_, _, n)| n).collect()
}

/// Wstawia wartości w pola. Jedno przejście: klamry we wstawionej wartości zostają tekstem.
fn fill(text: &str, args: &[(&str, String)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for (start, end, name) in slots(text) {
        if let Some((_, v)) = args.iter().find(|(k, _)| *k == name) {
            out.push_str(&text[from..start]);
            out.push_str(v);
            from = end;
        }
    }
    out.push_str(&text[from..]);
    out
}

/// Polska forma dla liczby: 0 – „kontakt”, 1 – „kontakty”, 2 – „kontaktów”.
fn polish_form(n: u64) -> usize {
    match n {
        1 => 0,
        n if (2..=4).contains(&(n % 10)) && !(12..=14).contains(&(n % 100)) => 1,
        _ => 2,
    }
}

static CURRENT: RwLock<Option<Arc<Catalog>>> = RwLock::new(None);

/// Ustawia język programu (przy starcie, przed otwarciem okien); `None` – polski.
pub fn set(catalog: Option<Catalog>) {
    *CURRENT.write().unwrap_or_else(PoisonError::into_inner) = catalog.map(Arc::new);
}

/// Katalog bieżącego języka; polski – `None`.
pub fn current() -> Option<Arc<Catalog>> {
    CURRENT
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// Bieżący katalog jako JSON dla okien (`{"language", "texts"}`); polski – `None`.
pub fn current_json() -> Option<String> {
    serde_json::to_string(&current()?.to_value()).ok()
}

/// Kod bieżącego języka.
pub fn language() -> String {
    current().map_or_else(|| SOURCE.into(), |c| c.language.clone())
}

/// Liczba z kropką („12.3 KB”) w zapisie bieżącego języka: po polsku z przecinkiem.
pub fn decimal(text: &str) -> String {
    match current() {
        None => text.replace('.', ","),
        Some(_) => text.to_owned(),
    }
}

fn translate(c: Option<&Catalog>, text: &str, args: &[(&str, String)]) -> String {
    let t = c.map_or(text, |c| c.text(text));
    if args.is_empty() {
        t.to_owned()
    } else {
        fill(t, args)
    }
}

fn translate_plural(
    c: Option<&Catalog>,
    n: u64,
    forms: [&str; 3],
    args: &[(&str, String)],
) -> String {
    let t = c
        .and_then(|c| c.plural(n, forms))
        .unwrap_or(forms[polish_form(n)]);
    let mut args = args.to_vec();
    args.push(("n", n.to_string()));
    fill(t, &args)
}

/// Tłumaczy tekst programu; w kodzie używaj [`crate::tr!`]. Wprost tylko dla tekstów oznaczonych
/// [`crate::tr_mark!`] (stałe).
pub fn tr(text: &str) -> String {
    translate(current().as_deref(), text, &[])
}

/// Stały tekst z [`crate::tr_mark!`] w polu struktury wysyłanej do okna: tłumaczony przy zapisie
/// (`#[serde(serialize_with = "hejka_core::i18n::serialize_tr")]`).
pub fn serialize_tr<S: serde::Serializer>(text: &str, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&tr(text))
}

/// Dla makra [`crate::tr!`].
pub fn tr_with(text: &str, args: &[(&str, String)]) -> String {
    translate(current().as_deref(), text, args)
}

/// Dla makra [`crate::trn!`].
pub fn trn_with(n: u64, forms: [&str; 3], args: &[(&str, String)]) -> String {
    translate_plural(current().as_deref(), n, forms, args)
}

/// Tekst programu w bieżącym języku: `tr!("Zakończ")`, `tr!("Nie ma konta {jid}", jid = jid)`.
#[macro_export]
macro_rules! tr {
    ($text:literal $(,)?) => { $crate::i18n::tr($text) };
    ($text:literal, $($k:ident = $v:expr),+ $(,)?) => {
        $crate::i18n::tr_with($text, &[$((stringify!($k), ($v).to_string())),+])
    };
}

/// Odmiana przez liczby, formy polskie (1, 2–4, 5 i więcej); liczba w polu `{n}`:
/// `trn!(ile, "{n} kontakt", "{n} kontakty", "{n} kontaktów")`.
#[macro_export]
macro_rules! trn {
    ($n:expr, $one:literal, $few:literal, $many:literal $(, $k:ident = $v:expr)* $(,)?) => {
        $crate::i18n::trn_with(($n) as u64, [$one, $few, $many], &[$((stringify!($k), ($v).to_string())),*])
    };
}

/// Oznacza stały tekst do tłumaczenia (tylko dla `tools/i18n.py`); tłumaczy go [`i18n::tr`](tr) przy użyciu.
#[macro_export]
macro_rules! tr_mark {
    ($text:literal) => {
        $text
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    const EN: &str = r#"{"language":"en","name":"English","texts":{
        "Zakończ":"Quit","Nie ma konta {jid}":"No account {jid}","Anuluj":"",
        "{n} kontakt|{n} kontakty|{n} kontaktów":{"one":"{n} contact","other":"{n} contacts"}}}"#;
    const FORMS: [&str; 3] = ["{n} kontakt", "{n} kontakty", "{n} kontaktów"];

    #[test]
    fn polish_without_catalog() {
        assert_eq!(translate(None, "Zakończ", &[]), "Zakończ");
        assert_eq!(
            crate::tr!("Nie ma konta {jid}", jid = "a@b"),
            "Nie ma konta a@b"
        );
        for (n, want) in [
            (0, "0 kontaktów"),
            (1, "1 kontakt"),
            (3, "3 kontakty"),
            (12, "12 kontaktów"),
            (22, "22 kontakty"),
            (112, "112 kontaktów"),
        ] {
            assert_eq!(translate_plural(None, n, FORMS, &[]), want);
        }
        assert_eq!(language(), "pl");
    }

    #[test]
    fn catalog_translates_and_falls_back() {
        let c = Catalog::parse(EN).unwrap();
        assert_eq!((c.language(), c.name()), ("en", "English"));
        let c = Some(&c);
        assert_eq!(translate(c, "Zakończ", &[]), "Quit");
        assert_eq!(translate(c, "Anuluj", &[]), "Anuluj");
        assert_eq!(translate(c, "Nieznany", &[]), "Nieznany");
        assert_eq!(translate_plural(c, 1, FORMS, &[]), "1 contact");
        assert_eq!(translate_plural(c, 22, FORMS, &[]), "22 contacts");
    }

    #[test]
    fn values_are_not_filled_twice() {
        let args = [("a", "{b}".to_owned()), ("b", "x".to_owned())];
        assert_eq!(fill("{a} {b} {c} { {żółw}", &args), "{b} x {c} { {żółw}");
    }

    #[test]
    fn bad_catalogs_are_refused() {
        let file = |texts: &str| format!(r#"{{"language":"en","name":"E","texts":{texts}}}"#);
        assert!(Catalog::parse(&file("{}")).is_ok());
        for bad in [
            r#"{"Nie ma {jid}":"No account"}"#,
            r#"{"Koniec":"End {x}"}"#,
            r#"{"a|b|c":{"one":"x"}}"#,
            r#"{"a|b|c":{"other":"x","dużo":"y"}}"#,
            r#"{"a|b|c":{"other":"{n}"}}"#,
            r#"{"a":1}"#,
        ] {
            assert!(Catalog::parse(&file(bad)).is_err(), "{bad}");
        }
        assert!(Catalog::parse(r#"{"language":"../x","name":"E","texts":{}}"#).is_err());
        assert!(Catalog::parse("{").is_err());
    }
}
