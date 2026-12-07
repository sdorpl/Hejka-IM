//! Skórka: zmienne `--hk-*` (kolory, czcionka) i opcjonalny arkusz CSS. Okna nakładają
//! zmienne na `:root` i dokładają arkusz jako arkusz konstruowany (bez `<style>` w HTML).
//!
//! Arkusz jest obcy, więc: bez `@import` i bez `\` (sekwencje ucieczki CSS mogłyby ukryć
//! `url(`), adresy `url()` tylko do obrazków z katalogu skórki – zamieniane na `data:`.
//! Zewnętrzne adresy są odrzucane (dodatkowo blokuje je polityka CSP okien).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::template::{self, Node};
use crate::{Error, Files, Manifest, data_uri, mime, zip::clean_path};

/// Identyfikator skórki wbudowanej (wygląd domyślny: Standard „2.6-modern”).
pub const BUILTIN: &str = "standard";

/// Pliki skórki wbudowanej – te same co w przykładowej paczce `docs/przyklady/standard-2-6-modern/`
/// (jedno źródło dla programu i dla autorów skórek).
const BUILTIN_MANIFEST: &[u8] =
    include_bytes!("../../../docs/przyklady/standard-2-6-modern/addon.json");
const BUILTIN_CSS: &[u8] = include_bytes!("../../../docs/przyklady/standard-2-6-modern/skin.css");

/// Największy arkusz.
pub const MAX_CSS: usize = 256 * 1024;
/// Najwięcej zmiennych i najdłuższa wartość.
pub const MAX_VARIABLES: usize = 200;
const MAX_VALUE: usize = 200;
/// Największy obrazek w arkuszu i suma obrazków.
pub const MAX_IMAGE: usize = 1024 * 1024;
pub const MAX_IMAGES_TOTAL: usize = 4 * 1024 * 1024;

/// Skórka gotowa dla okna.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Style {
    /// Pary (nazwa zmiennej, wartość), np. `--hk-bg` → `#101820`.
    pub variables: Vec<(String, String)>,
    /// Arkusz po zamianie obrazków na `data:`.
    pub css: String,
    /// Szablony skórki po sprawdzeniu (nazwa z kontraktu → drzewo); brakujące – wbudowane.
    pub templates: BTreeMap<String, Node>,
    /// Szablony skórki uszkodzone na dysku – zastąpione wbudowanymi (komunikat dla użytkownika).
    #[serde(skip)]
    pub template_errors: Vec<String>,
    /// Klasy i identyfikatory arkusza spoza kontraktu (ostrzeżenie instalatora, nie błąd).
    #[serde(skip)]
    pub outside_contract: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Section {
    #[serde(default)]
    variables: BTreeMap<String, String>,
    #[serde(default)]
    stylesheet: Option<String>,
    /// Szablony HTML: nazwa z kontraktu → plik w paczce.
    #[serde(default)]
    templates: BTreeMap<String, String>,
    /// Wersja kontraktu skórek, według której skórka powstała (brak = 1).
    #[serde(default)]
    contract: Option<u32>,
}

/// Nazwa zmiennej: `--hk-` i małe litery, cyfry, `-` (do 48 znaków).
pub fn is_valid_variable(name: &str) -> bool {
    name.len() <= 48
        && name.strip_prefix("--hk-").is_some_and(|rest| {
            !rest.is_empty()
                && rest
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

/// Wartość zmiennej: bez znaków kończących deklarację i bez adresów.
pub fn is_valid_value(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    !value.trim().is_empty()
        && value.chars().count() <= MAX_VALUE
        && !value
            .chars()
            .any(|c| c.is_control() || matches!(c, ';' | '{' | '}' | '<' | '>' | '\\' | '@'))
        && !lower.contains("url(")
        && !lower.contains("image(")
        && !lower.contains("image-set(")
}

struct BuiltinFiles;

impl Files for BuiltinFiles {
    fn read(&self, path: &str, max: usize) -> Option<Vec<u8>> {
        (path == "skin.css" && BUILTIN_CSS.len() <= max).then(|| BUILTIN_CSS.to_vec())
    }
}

/// Skórka wbudowana, sprawdzana jak każda paczka (błąd – wygląd z samych arkuszy okien).
pub fn builtin() -> Result<Style, Error> {
    load(&Manifest::parse(BUILTIN_MANIFEST)?, &BuiltinFiles)
}

/// Najwięcej szablonów w skórce.
pub const MAX_TEMPLATES: usize = 32;

/// Wczytuje skórkę z opisu i plików dodatku (instalacja: każdy błąd – odmowa).
pub(crate) fn load(m: &Manifest, files: &dyn Files) -> Result<Style, Error> {
    load_with(m, files, true)
}

/// Wczytuje skórkę zainstalowaną: szablon uszkodzony na dysku nie psuje całej skórki – zostaje
/// szablon wbudowany, a błąd trafia do `template_errors`.
pub(crate) fn load_installed(m: &Manifest, files: &dyn Files) -> Result<Style, Error> {
    load_with(m, files, false)
}

fn load_with(m: &Manifest, files: &dyn Files, strict: bool) -> Result<Style, Error> {
    let section: Section = serde_json::from_value(
        m.section("skin")
            .cloned()
            .ok_or_else(|| Error::Package("skórka bez części „skin”".into()))?,
    )
    .map_err(|e| Error::Package(format!("część „skin”: {e}")))?;
    let contract = section.contract.unwrap_or(1);
    if contract == 0 {
        return Err(Error::Package("niedozwolona wersja kontraktu 0".into()));
    }
    if contract > crate::contract::VERSION {
        return Err(Error::Package(format!(
            "skórka wymaga nowszej wersji programu (kontrakt skórek {contract}, program obsługuje do {})",
            crate::contract::VERSION
        )));
    }
    if section.variables.len() > MAX_VARIABLES {
        return Err(Error::Package(format!(
            "za dużo zmiennych (najwięcej {MAX_VARIABLES})"
        )));
    }
    let mut variables = Vec::with_capacity(section.variables.len());
    for (name, value) in section.variables {
        if !is_valid_variable(&name) {
            return Err(Error::Package(format!(
                "niedozwolona nazwa zmiennej „{name}” (tylko --hk-…)"
            )));
        }
        if !is_valid_value(&value) {
            return Err(Error::Package(format!(
                "niedozwolona wartość zmiennej {name}"
            )));
        }
        variables.push((name, value.trim().to_owned()));
    }
    let mut images = 0usize;
    let css = match section.stylesheet {
        Some(path) => {
            let path = clean_path(&path)
                .ok_or_else(|| Error::Package(format!("niedozwolona ścieżka arkusza {path}")))?;
            let bytes = files
                .read(&path, MAX_CSS)
                .ok_or_else(|| Error::Package(format!("brak arkusza {path} albo jest za duży")))?;
            let text = String::from_utf8(bytes)
                .map_err(|_| Error::Package(format!("arkusz {path} nie jest w UTF-8")))?;
            let dir = path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
            process_css(&text, dir, files, &mut images)?
        }
        None => String::new(),
    };
    if section.templates.len() > MAX_TEMPLATES {
        return Err(Error::Package(format!(
            "za dużo szablonów (najwięcej {MAX_TEMPLATES})"
        )));
    }
    let mut templates = BTreeMap::new();
    let mut template_errors = Vec::new();
    for (name, path) in &section.templates {
        let Some(spec) = crate::contract::contract().templates.get(name) else {
            return Err(Error::Package(format!(
                "nieznany szablon „{name}” (spis szablonów – kontrakt skórek w DODATKI.md)"
            )));
        };
        let result = clean_path(path)
            .ok_or_else(|| Error::Package(format!("niedozwolona ścieżka szablonu {path}")))
            .and_then(|path| {
                let bytes = files.read(&path, template::MAX_BYTES).ok_or_else(|| {
                    Error::Package(format!("brak szablonu {path} albo jest za duży"))
                })?;
                let text = String::from_utf8(bytes)
                    .map_err(|_| Error::Package(format!("szablon {path} nie jest w UTF-8")))?;
                let dir = path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
                template::parse(&path, &text, spec, files, dir, &mut images)
            });
        match result {
            Ok(tree) => {
                templates.insert(name.clone(), tree);
            }
            Err(e) if strict => return Err(e),
            Err(e) => template_errors.push(e.to_string()),
        }
    }
    if variables.is_empty() && css.is_empty() && section.templates.is_empty() {
        return Err(Error::Package(
            "skórka nie ma zmiennych, arkusza ani szablonów".into(),
        ));
    }
    let outside_contract = crate::contract::outside_contract(&css);
    Ok(Style {
        variables,
        css,
        templates,
        template_errors,
        outside_contract,
    })
}

/// Sprawdza arkusz i zamienia `url(obrazek)` na `data:`; `dir` – katalog arkusza w dodatku.
fn process_css(
    css: &str,
    dir: &str,
    files: &dyn Files,
    total: &mut usize,
) -> Result<String, Error> {
    let stripped = strip_comments(css)?;
    let css = stripped.as_str();
    let lower = css.to_ascii_lowercase();
    if lower.contains("@import") {
        return Err(Error::Package("arkusz nie może używać @import".into()));
    }
    if css.contains('\\') {
        return Err(Error::Package(
            "arkusz nie może zawierać znaku „\\” (zamiast sekwencji wpisz sam znak)".into(),
        ));
    }
    if css.contains('\0') {
        return Err(Error::Package("arkusz zawiera znak NUL".into()));
    }
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(at) = rest.to_ascii_lowercase().find("url(") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 4..];
        let end = after
            .find(')')
            .ok_or_else(|| Error::Package("niezamknięte url( w arkuszu".into()))?;
        let arg = after[..end]
            .trim()
            .trim_matches(|c| c == '"' || c == '\'')
            .trim();
        let uri = if arg.to_ascii_lowercase().starts_with("data:image/") {
            if arg.len() > MAX_IMAGE * 2 {
                return Err(Error::Package("za duży obrazek data: w arkuszu".into()));
            }
            *total += arg.len();
            arg.to_owned()
        } else {
            let rel = if dir.is_empty() {
                arg.to_owned()
            } else {
                format!("{dir}/{arg}")
            };
            let path = clean_path(&rel)
                .filter(|_| !arg.contains(':'))
                .ok_or_else(|| {
                    Error::Package(format!(
                        "adres „{arg}” w arkuszu – dozwolone tylko obrazki z katalogu skórki"
                    ))
                })?;
            let mime = mime(&path)
                .filter(|m| m.starts_with("image/"))
                .ok_or_else(|| Error::Package(format!("{path} nie jest obrazkiem")))?;
            let data = files
                .read(&path, MAX_IMAGE)
                .ok_or_else(|| Error::Package(format!("brak obrazka {path} albo jest za duży")))?;
            *total += data.len();
            data_uri(mime, &data)
        };
        if *total > MAX_IMAGES_TOTAL {
            return Err(Error::Package("za dużo obrazków w arkuszu".into()));
        }
        out.push_str("url(\"");
        out.push_str(&uri.replace('"', "%22"));
        out.push_str("\")");
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Arkusz bez komentarzy `/* … */` (sprawdzamy tylko to, co przeglądarka wykona).
fn strip_comments(css: &str) -> Result<String, Error> {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(at) = rest.find("/*") {
        out.push_str(&rest[..at]);
        let end = rest[at + 2..]
            .find("*/")
            .ok_or_else(|| Error::Package("niezamknięty komentarz w arkuszu".into()))?;
        out.push(' ');
        rest = &rest[at + 2 + end + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct Mem(HashMap<&'static str, Vec<u8>>);
    impl Files for Mem {
        fn read(&self, path: &str, max: usize) -> Option<Vec<u8>> {
            self.0.get(path).filter(|d| d.len() <= max).cloned()
        }
    }

    fn manifest(skin: &str) -> Manifest {
        let json =
            format!(r#"{{"format":1,"kind":"skin","id":"test","name":"Test","skin":{skin}}}"#);
        Manifest::parse(json.as_bytes()).unwrap()
    }

    fn files() -> Mem {
        Mem(HashMap::from([
            (
                "skin.css",
                b"body { background: url('img/tlo.png') }".to_vec(),
            ),
            ("img/tlo.png", b"\x89PNG".to_vec()),
            (
                "evil.css",
                b"a { background: url(https://zly.pl/x.png) }".to_vec(),
            ),
            ("imp.css", b"@IMPORT 'x.css';".to_vec()),
            ("esc.css", b"a { b: u\\72l(x) }".to_vec()),
            ("up.css", b"a { b: url(../x.png) }".to_vec()),
            (
                "comment.css",
                b"/* @import i url(http://x) */ a { b: c }".to_vec(),
            ),
            ("open.css", b"a { b: c } /* bez ko\xc5\x84ca".to_vec()),
        ]))
    }

    #[test]
    fn variables_and_images() {
        let s = load(
            &manifest(r##"{"variables":{"--hk-bg":"#101820"},"stylesheet":"skin.css"}"##),
            &files(),
        )
        .unwrap();
        assert_eq!(s.variables, [("--hk-bg".into(), "#101820".into())]);
        assert!(s.css.contains("url(\"data:image/png;base64,iVBORw==\")"));
    }

    #[test]
    fn rejects_dangerous_css() {
        let ok = load(&manifest(r#"{"stylesheet":"comment.css"}"#), &files()).unwrap();
        assert_eq!(ok.css.trim(), "a { b: c }");
        for css in [
            "evil.css", "imp.css", "esc.css", "up.css", "brak.css", "open.css",
        ] {
            let m = manifest(&format!(r#"{{"stylesheet":"{css}"}}"#));
            assert!(load(&m, &files()).is_err(), "{css}");
        }
    }

    #[test]
    fn builtin_is_standard_2_6_modern() {
        let s = builtin().unwrap();
        assert!(s.variables.iter().any(|(n, _)| n == "--hk-accent"));
        assert!(s.css.contains("@media (pointer: coarse)"));
        assert!(!s.css.contains("url("), "skórka wbudowana bez obrazków");
    }

    #[test]
    fn rejects_bad_variables() {
        for v in [
            r#"{"--inne":"red"}"#,
            r#"{"--hk-bg":"red; } body { x: y"}"#,
            r#"{"--hk-bg":"url(x.png)"}"#,
            r#"{"--hk-bg":""}"#,
        ] {
            let m = manifest(&format!(r#"{{"variables":{v}}}"#));
            assert!(load(&m, &files()).is_err(), "{v}");
        }
        assert!(load(&manifest("{}"), &files()).is_err());
        assert!(load(&manifest(r#"{"inne":1}"#), &files()).is_err());
    }

    #[test]
    fn contract_version_is_checked() {
        let vars = r##""variables":{"--hk-bg":"#000"}"##;
        assert!(load(&manifest(&format!("{{{vars}}}")), &files()).is_ok());
        assert!(load(&manifest(&format!("{{{vars},\"contract\":1}}")), &files()).is_ok());
        let e = load(&manifest(&format!("{{{vars},\"contract\":99}}")), &files()).unwrap_err();
        assert!(e.to_string().contains("nowszej wersji programu"), "{e}");
        assert!(load(&manifest(&format!("{{{vars},\"contract\":0}}")), &files()).is_err());
    }

    #[test]
    fn parts_outside_contract_are_listed() {
        let m = manifest(r#"{"stylesheet":"skin.css"}"#);
        let mut f = files();
        f.0.insert("skin.css", b".contact, .obca { color: red }".to_vec());
        assert_eq!(load(&m, &f).unwrap().outside_contract, [".obca"]);
    }

    #[test]
    fn templates_are_checked_strictly_on_install_and_leniently_on_disk() {
        let m = manifest(r#"{"templates":{"group":"t/grupa.html","contact":"t/kontakt.html"}}"#);
        let mut f = files();
        f.0.insert(
            "t/grupa.html",
            b"<div class=\"sk-linia\">{{name}}</div>".to_vec(),
        );
        f.0.insert(
            "t/kontakt.html",
            b"<div>{{name}}<script></script></div>".to_vec(),
        );
        let e = load(&m, &f).unwrap_err().to_string();
        assert!(
            e.contains("t/kontakt.html, wiersz 1: niedozwolony element <script>"),
            "{e}"
        );
        let style = load_installed(&m, &f).unwrap();
        assert!(style.templates.contains_key("group"));
        assert!(!style.templates.contains_key("contact"));
        assert_eq!(style.template_errors.len(), 1);
        // Obrazek szablonu – z katalogu pliku szablonu.
        f.0.insert(
            "t/kontakt.html",
            b"<div>{{name}}<img src=\"tlo.png\" alt=\"\"></div>".to_vec(),
        );
        f.0.insert("t/tlo.png", b"\x89PNG".to_vec());
        let style = load(&m, &f).unwrap();
        let json = serde_json::to_string(&style.templates["contact"]).unwrap();
        assert!(json.contains("data:image/png;base64,"), "{json}");
    }

    #[test]
    fn template_names_paths_and_counts() {
        let e = load(&manifest(r#"{"templates":{"frmMain":"x.html"}}"#), &files()).unwrap_err();
        assert!(e.to_string().contains("nieznany szablon"), "{e}");
        let e = load(
            &manifest(r#"{"templates":{"group":"../x.html"}}"#),
            &files(),
        )
        .unwrap_err();
        assert!(e.to_string().contains("ścieżka"), "{e}");
        let e = load(
            &manifest(r#"{"templates":{"group":"brak.html"}}"#),
            &files(),
        )
        .unwrap_err();
        assert!(e.to_string().contains("brak szablonu"), "{e}");
    }
}
