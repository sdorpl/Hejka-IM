//! Kontrakt okien wtyczki (od 0.9.20, `docs/PLAN.md`, „Widoki dodatków 2”, część E): co skórka może
//! zmienić w widokach dodatku – zmienne, części, stany i hooki (miejsca na szablony).
//!
//! Plik `ui-contract.json` z paczki wtyczki; nazwy są krótkie (`role-row`), a pełne – w przestrzeni wtyczki
//! (`--px-<wtyczka>-<nazwa>`, `<wtyczka>.<nazwa>`) – składa program. Kontrakt jest obcy: każde pole jest
//! sprawdzane, błąd odrzuca paczkę. Ten sam kontrakt sprawdza widoki (`part`, `state`, `hook`, `vars`).

use crate::tr;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Największy plik kontraktu.
pub const MAX_BYTES: usize = 64 * 1024;
pub const MAX_VARIABLES: usize = 64;
pub const MAX_PARTS: usize = 64;
pub const MAX_STATES: usize = 32;
pub const MAX_HOOKS: usize = 32;
/// Najwięcej znaczników jednego hooka.
pub const MAX_MARKERS: usize = 32;
/// Najdłuższa nazwa i opis (znaki).
pub const MAX_NAME: usize = 32;
pub const MAX_DESCRIPTION: usize = 200;
/// Najdłuższa wartość zmiennej (znaki).
pub const MAX_VALUE: usize = 200;

/// Miejsca `<hk-slot>` hooka, które program umie wypełnić: treść bloku, obrazek, przełącznik wiersza,
/// menu „⋮”, uchwyt przeciągania.
pub const SLOTS: &[&str] = &["content", "image", "toggle", "menu", "handle"];
/// Akcje `data-hk-action` hooka, które program zamienia na `view-event`.
pub const ACTIONS: &[&str] = &["select", "menu", "toggle", "open"];
/// Nazwa zajęta przez oczekiwanie programu (`busy: "wait"`).
pub const BUSY_WAIT: &str = "wait";

/// Rodzaj wartości zmiennej.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VarType {
    Color,
    Length,
    Number,
    Font,
    Image,
}

/// Zmienna okien wtyczki.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Variable {
    #[serde(rename = "type")]
    pub kind: VarType,
    /// Wartość bez skórki; może odwoływać się do zmiennych programu (`var(--hk-accent)`), a dla
    /// `image` to plik z paczki wtyczki albo `none`.
    pub default: String,
    #[serde(default)]
    pub description: String,
    /// Wtyczka może podać wartość w widoku (`vars`) – kolor, długość albo liczbę.
    #[serde(default)]
    pub runtime: bool,
}

/// Hook – fragment okna, który skórka może zastąpić szablonem.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hook {
    #[serde(default)]
    pub description: String,
    /// Znaczniki `{{nazwa}}` → opis; wartości są zawsze tekstem.
    #[serde(default)]
    pub markers: BTreeMap<String, String>,
    /// Miejsca z [`SLOTS`] → opis.
    #[serde(default)]
    pub slots: BTreeMap<String, String>,
    /// Akcje z [`ACTIONS`] → opis.
    #[serde(default)]
    pub actions: BTreeMap<String, String>,
    /// Znaczniki i miejsca, bez których szablon jest odrzucany.
    #[serde(default)]
    pub required: Vec<String>,
}

/// Kontrakt okien wtyczki po sprawdzeniu ([`Contract::parse`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    /// Podnoszona przy zmianach niezgodnych (usunięta albo zmieniona nazwa).
    pub version: u32,
    #[serde(default)]
    pub variables: BTreeMap<String, Variable>,
    /// Część → opis (`data-hk-part="<wtyczka>.<nazwa>"`).
    #[serde(default)]
    pub parts: BTreeMap<String, String>,
    /// Stan → opis (`data-hk-state`).
    #[serde(default)]
    pub states: BTreeMap<String, String>,
    #[serde(default)]
    pub hooks: BTreeMap<String, Hook>,
}

/// Kontrakt razem z identyfikatorem wtyczki – do sprawdzania jej widoków.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ViewUi {
    pub plugin: String,
    pub contract: Contract,
}

/// Pełna nazwa zmiennej wtyczki.
pub fn var_name(plugin: &str, name: &str) -> String {
    format!("--px-{plugin}-{name}")
}

/// Pełna nazwa części wtyczki.
pub fn part_name(plugin: &str, name: &str) -> String {
    format!("{plugin}.{name}")
}

/// Krótka nazwa z kontraktu: litera, potem małe litery, cyfry i `-`.
pub fn is_name(name: &str) -> bool {
    name.len() <= MAX_NAME
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

impl Contract {
    /// Kontrakt z bajtów `ui-contract.json`; błąd nazywa pole.
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_BYTES {
            return Err(tr!(
                "kontrakt okien jest za duży (najwięcej {max} KiB)",
                max = MAX_BYTES / 1024
            ));
        }
        let mut c: Contract =
            serde_json::from_slice(bytes).map_err(|e| tr!("kontrakt okien: {error}", error = e))?;
        if c.version == 0 {
            return Err(tr!("kontrakt okien: „version” – od 1"));
        }
        limit("variables", c.variables.len(), MAX_VARIABLES)?;
        limit("parts", c.parts.len(), MAX_PARTS)?;
        limit("states", c.states.len(), MAX_STATES)?;
        limit("hooks", c.hooks.len(), MAX_HOOKS)?;
        for (name, v) in &mut c.variables {
            let what = format!("variables.{name}");
            check_name(name, &what)?;
            describe(&mut v.description);
            if v.runtime && matches!(v.kind, VarType::Font | VarType::Image) {
                return Err(tr!(
                    "kontrakt okien: {what}: „runtime” – tylko color, length i number",
                    what = what
                ));
            }
            v.default = check_value(v.kind, &v.default)
                .ok_or_else(|| tr!("kontrakt okien: {what}: zła wartość „default”", what = what))?;
        }
        for (field, map) in [("parts", &mut c.parts), ("states", &mut c.states)] {
            described(field, map)?;
        }
        for (name, h) in &mut c.hooks {
            let what = format!("hooks.{name}");
            check_name(name, &what)?;
            if name == BUSY_WAIT {
                return Err(tr!(
                    "kontrakt okien: {what}: nazwa zajęta przez program",
                    what = what
                ));
            }
            describe(&mut h.description);
            limit(&format!("{what}.markers"), h.markers.len(), MAX_MARKERS)?;
            described(&format!("{what}.markers"), &mut h.markers)?;
            for (field, map, known) in [
                ("slots", &mut h.slots, SLOTS),
                ("actions", &mut h.actions, ACTIONS),
            ] {
                described(&format!("{what}.{field}"), map)?;
                if let Some(bad) = map.keys().find(|k| !known.contains(&k.as_str())) {
                    return Err(tr!(
                        "kontrakt okien: {what}.{field}: „{value}” – dozwolone: {known}",
                        what = what,
                        field = field,
                        value = bad,
                        known = known.join(", ")
                    ));
                }
            }
            for r in &h.required {
                if !h.markers.contains_key(r) && !h.slots.contains_key(r) {
                    return Err(tr!(
                        "kontrakt okien: {what}.required: „{name}” nie jest znacznikiem ani miejscem",
                        what = what,
                        name = r.chars().take(MAX_NAME).collect::<String>()
                    ));
                }
            }
        }
        Ok(c)
    }
}

fn limit(what: &str, len: usize, max: usize) -> Result<(), String> {
    if len > max {
        return Err(tr!(
            "kontrakt okien: „{what}” – najwyżej {max}",
            what = what,
            max = max
        ));
    }
    Ok(())
}

fn check_name(name: &str, what: &str) -> Result<(), String> {
    if !is_name(name) {
        let what: String = what.chars().filter(|c| !c.is_control()).take(80).collect();
        return Err(tr!(
            "kontrakt okien: {what}: nazwa – małe litery, cyfry i „-”, od litery, do {max} znaków",
            what = what,
            max = MAX_NAME
        ));
    }
    Ok(())
}

fn describe(text: &mut String) {
    *text = crate::contact::clean_text(text, MAX_DESCRIPTION);
}

fn described(what: &str, map: &mut BTreeMap<String, String>) -> Result<(), String> {
    for (name, text) in map {
        check_name(name, &format!("{what}.{name}"))?;
        describe(text);
    }
    Ok(())
}

/// Wartość, której nie da się wyjść poza deklarację ani wczytać adresu z sieci.
fn is_safe(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    let mut depth = 0i32;
    let mut quote = None;
    for c in value.chars() {
        match (quote, c) {
            (Some(q), _) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(') => depth += 1,
            (None, ')') => depth -= 1,
            _ => {}
        }
        if depth < 0 {
            return false;
        }
    }
    depth == 0
        && quote.is_none()
        && !value.is_empty()
        && value.chars().count() <= MAX_VALUE
        && !value
            .chars()
            .any(|c| c.is_control() || matches!(c, ';' | '{' | '}' | '<' | '>' | '\\' | '@' | '!'))
        && !lower.contains("/*")
        && !["url(", "image(", "image-set(", "src(", "expression("]
            .iter()
            .any(|f| lower.contains(f))
}

fn call(value: &str, names: &[&str]) -> bool {
    value
        .split_once('(')
        .is_some_and(|(f, rest)| names.contains(&f) && rest.ends_with(')'))
}

fn dimension(value: &str, units: &[&str]) -> bool {
    units.iter().any(|u| {
        value
            .strip_suffix(u)
            .is_some_and(|n| n.parse::<f64>().is_ok_and(f64::is_finite) && !n.contains(['e', 'E']))
    })
}

/// Wartość zmiennej z opisu (domyślna wtyczki albo ze skórki) dla rodzaju `kind`; `None` – zła.
/// Obrazek: `none` albo ścieżka pliku – czy plik jest w paczce, sprawdza wczytujący.
pub fn check_value(kind: VarType, value: &str) -> Option<String> {
    let v = value.trim();
    if !is_safe(v) {
        return None;
    }
    let lower = v.to_ascii_lowercase();
    let ok = call(&lower, &["var"])
        || match kind {
            VarType::Color => {
                lower.strip_prefix('#').is_some_and(|h| {
                    matches!(h.len(), 3 | 4 | 6 | 8) && h.bytes().all(|b| b.is_ascii_hexdigit())
                }) || lower.bytes().all(|b| b.is_ascii_alphabetic())
                    || call(
                        &lower,
                        &[
                            "rgb",
                            "rgba",
                            "hsl",
                            "hsla",
                            "hwb",
                            "color-mix",
                            "oklch",
                            "oklab",
                        ],
                    )
            }
            VarType::Length => {
                lower == "0"
                    || dimension(&lower, &["px", "rem", "em", "%"])
                    || call(&lower, &["calc", "min", "max", "clamp"])
            }
            VarType::Number => {
                v.parse::<f64>().is_ok_and(f64::is_finite) || call(&lower, &["calc"])
            }
            VarType::Font => true,
            VarType::Image => lower == "none" || !v.contains([':', '"', '\'', '(']),
        };
    ok.then(|| v.to_owned())
}

/// Wartość zmiennej `runtime` z widoku: kolor `#rrggbb`, długość 0–2000 `px` albo 0–100 `em`, liczba
/// w granicach ±100000. `None` – zła.
pub fn check_runtime(kind: VarType, value: &str) -> Option<String> {
    let v = value.trim();
    let num = |t: &str, lo: f64, hi: f64| {
        (t.len() <= 16 && t.bytes().all(|b| b.is_ascii_digit() || b"+-.".contains(&b)))
            .then(|| t.parse::<f64>().ok())
            .flatten()
            .filter(|n| (lo..=hi).contains(n))
    };
    match kind {
        VarType::Color => {
            (v.len() == 7 && v.starts_with('#') && v.bytes().skip(1).all(|b| b.is_ascii_hexdigit()))
                .then(|| v.to_ascii_lowercase())
        }
        VarType::Length => [("px", 2000.0), ("em", 100.0)]
            .iter()
            .find_map(|(u, max)| num(v.strip_suffix(u)?, 0.0, *max).map(|n| format!("{n}{u}"))),
        VarType::Number => num(v, -100_000.0, 100_000.0).map(|n| n.to_string()),
        VarType::Font | VarType::Image => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn parse(v: &Value) -> Result<Contract, String> {
        Contract::parse(v.to_string().as_bytes())
    }

    #[test]
    fn api3_ui_contract_is_validated() {
        let ok = json!({ "version": 2,
            "variables": {
                "row-bg": { "type": "color", "default": " var(--hk-card) ", "description": "Tło\u{7}wiersza" },
                "role": { "type": "color", "default": "#99aab5", "runtime": true },
                "gap": { "type": "length", "default": "8px" },
                "logo": { "type": "image", "default": "ui/logo.png" } },
            "parts": { "role-row": "Wiersz roli" }, "states": { "active": "Wybrana" },
            "hooks": { "role-row": { "markers": { "label": "Nazwa" }, "slots": { "toggle": "" },
                "actions": { "select": "" }, "required": ["label", "toggle"] } } });
        let c = parse(&ok).unwrap();
        assert_eq!(c.variables["row-bg"].default, "var(--hk-card)");
        assert_eq!(c.variables["row-bg"].description, "Tło wiersza");
        // Każde pole: zła wartość – odmowa z nazwą pola.
        for (path, bad, name) in [
            ("/version", json!(0), "version"),
            ("/variables/gap/default", json!("8 px"), "variables.gap"),
            (
                "/variables/gap/default",
                json!("8px;color:red"),
                "variables.gap",
            ),
            (
                "/variables/role/default",
                json!("url(http://x)"),
                "variables.role",
            ),
            (
                "/variables/role/default",
                json!("rgb(1,2,3"),
                "variables.role",
            ),
            ("/variables/role/type", json!("url"), "url"),
            ("/variables/logo/runtime", json!(true), "variables.logo"),
            (
                "/variables",
                json!({ "Row": { "type": "number", "default": "1" } }),
                "variables.Row",
            ),
            ("/parts", json!({ "a_b": "" }), "parts.a_b"),
            ("/states", json!({ "": "" }), "states."),
            ("/hooks/role-row/slots", json!({ "okno": "" }), "okno"),
            ("/hooks/role-row/actions", json!({ "script": "" }), "script"),
            ("/hooks/role-row/required", json!(["brak"]), "brak"),
            ("/hooks", json!({ "wait": {} }), "hooks.wait"),
        ] {
            let mut v = ok.clone();
            match v.pointer_mut(path) {
                Some(slot) => *slot = bad.clone(),
                None => v["variables"]["logo"]["runtime"] = bad.clone(),
            }
            let e = parse(&v).unwrap_err();
            assert!(e.contains(name), "{path} {bad}: {e}");
        }
        assert!(parse(&json!({ "version": 1, "skrypty": [] })).is_err());
        let many: serde_json::Map<String, Value> = (0..=MAX_PARTS)
            .map(|i| (format!("p{i}"), json!("")))
            .collect();
        assert!(parse(&json!({ "version": 1, "parts": many })).is_err());
        assert!(Contract::parse(&vec![b' '; MAX_BYTES + 1]).is_err());
    }

    #[test]
    fn api3_ui_runtime_values() {
        use VarType::*;
        let ok = |k, v: &str| check_runtime(k, v);
        assert_eq!(ok(Color, "#AABBCC").as_deref(), Some("#aabbcc"));
        assert_eq!(ok(Length, "12.5px").as_deref(), Some("12.5px"));
        assert_eq!(ok(Number, "-3").as_deref(), Some("-3"));
        for (k, bad) in [
            (Color, "red"),
            (Color, "#abc"),
            (Color, "var(--hk-bg)"),
            (Length, "2001px"),
            (Length, "-1px"),
            (Length, "1vw"),
            (Length, "px"),
            (Number, "1e9"),
            (Number, "NaN"),
            (Font, "serif"),
            (Image, "x.png"),
        ] {
            assert_eq!(ok(k, bad), None, "{bad}");
        }
    }
}
