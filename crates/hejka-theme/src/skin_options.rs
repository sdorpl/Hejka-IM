//! Opcje skórki (`skin.options`): ustawienia, które skórka definiuje sama – włącz / wyłącz (`bool`)
//! albo wybór z listy (`choice`); wzór: zakładka „Aktywna kompozycja” okna dostosowania wyglądu
//! AQQ 3.0 (ustawienia kompozycji). Program rysuje pola w oknie „Dostosuj wygląd”, zapisuje wartości
//! osobno dla każdej skórki (`settings.skin_options`), a w oknach daje atrybuty
//! `data-hk-skin-<id>="on|off|<wybór>"`, które czyta arkusz skórki.

use hejka_core::tr;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Error, clean_text};

/// Najwięcej opcji w skórce.
pub const MAX_OPTIONS: usize = 32;
/// Najwięcej pozycji wyboru.
pub const MAX_CHOICES: usize = 16;

/// Rodzaj opcji.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OptionKind {
    Bool,
    Choice,
}

/// Opcja skórki po sprawdzeniu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkinOption {
    pub id: String,
    pub label: String,
    #[serde(rename = "type")]
    pub kind: OptionKind,
    /// Wybór: (identyfikator, napis) w kolejności z opisu.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<(String, String)>,
    /// Wartość domyślna jako atrybut: `on` / `off` albo identyfikator wyboru.
    pub default: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawOption {
    id: String,
    label: String,
    #[serde(rename = "type")]
    kind: OptionKind,
    #[serde(default)]
    choices: Vec<RawChoice>,
    #[serde(default)]
    default: Option<Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawChoice {
    id: String,
    label: String,
}

/// Identyfikator opcji albo wyboru: małe litery, cyfry i `-`, od litery, do 32 znaków (trafia do
/// nazwy i wartości atrybutu `data-hk-skin-*`).
pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 32
        && id.as_bytes()[0].is_ascii_lowercase()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn bad(msg: String) -> Error {
    Error::Package(tr!("opcje skórki: {msg}", msg = msg))
}

fn clean_label(raw: &str, what: &str) -> Result<String, Error> {
    let l = clean_text(raw, 80, false);
    if l.is_empty() {
        return Err(bad(tr!("{what} bez napisu", what = what)));
    }
    Ok(l)
}

/// Sprawdza opcje z opisu skórki.
pub(crate) fn parse(raw: Vec<RawOption>) -> Result<Vec<SkinOption>, Error> {
    if raw.len() > MAX_OPTIONS {
        return Err(bad(tr!("najwięcej {max} opcji", max = MAX_OPTIONS)));
    }
    let mut out: Vec<SkinOption> = Vec::with_capacity(raw.len());
    for o in raw {
        if !is_valid_id(&o.id) {
            return Err(bad(tr!(
                "niedozwolony identyfikator „{id}” (małe litery, cyfry, -)",
                id = o.id
            )));
        }
        if out.iter().any(|x| x.id == o.id) {
            return Err(bad(tr!("opcja „{id}” powtórzona", id = o.id)));
        }
        let what = tr!("opcja „{id}”", id = o.id);
        let label = clean_label(&o.label, &what)?;
        let (choices, default) = match o.kind {
            OptionKind::Bool => {
                if !o.choices.is_empty() {
                    return Err(bad(tr!(
                        "{what}: pole „choices” tylko przy wyborze",
                        what = what
                    )));
                }
                let default = match o.default {
                    None => false,
                    Some(Value::Bool(b)) => b,
                    Some(_) => {
                        return Err(bad(tr!(
                            "{what}: domyślna musi być true albo false",
                            what = what
                        )));
                    }
                };
                (Vec::new(), if default { "on" } else { "off" }.to_owned())
            }
            OptionKind::Choice => {
                if o.choices.len() < 2 || o.choices.len() > MAX_CHOICES {
                    return Err(bad(tr!(
                        "{what}: od 2 do {max} pozycji wyboru",
                        what = what,
                        max = MAX_CHOICES
                    )));
                }
                let mut choices: Vec<(String, String)> = Vec::new();
                for c in o.choices {
                    if !is_valid_id(&c.id) || choices.iter().any(|(id, _)| *id == c.id) {
                        return Err(bad(tr!(
                            "{what}: niedozwolona albo powtórzona pozycja „{id}”",
                            what = what,
                            id = c.id
                        )));
                    }
                    let l = clean_label(
                        &c.label,
                        &tr!("{what}, pozycja „{id}”", what = what, id = c.id),
                    )?;
                    choices.push((c.id, l));
                }
                let default = match o.default {
                    None => choices[0].0.clone(),
                    Some(Value::String(s)) if choices.iter().any(|(id, _)| *id == s) => s,
                    Some(_) => {
                        return Err(bad(tr!("{what}: domyślna spoza listy wyboru", what = what)));
                    }
                };
                (choices, default)
            }
        };
        out.push(SkinOption {
            id: o.id,
            label,
            kind: o.kind,
            choices,
            default,
        });
    }
    Ok(out)
}

impl SkinOption {
    /// Wartość zapisana (`true` / `false` albo identyfikator wyboru) jako atrybut; `None` – nie pasuje.
    pub fn check(&self, v: &Value) -> Option<String> {
        match (self.kind, v) {
            (OptionKind::Bool, Value::Bool(b)) => Some(if *b { "on" } else { "off" }.to_owned()),
            (OptionKind::Choice, Value::String(s))
                if self.choices.iter().any(|(id, _)| id == s) =>
            {
                Some(s.clone())
            }
            _ => None,
        }
    }

    /// Wartość do okna: zapisana, jeśli pasuje, inaczej domyślna.
    pub fn resolve(&self, v: Option<&Value>) -> String {
        v.and_then(|v| self.check(v))
            .unwrap_or_else(|| self.default.clone())
    }
}

/// Wartości dla okien: identyfikator opcji → `on` / `off` / wybór (zapisane albo domyślne).
pub fn resolve_all(
    options: &[SkinOption],
    saved: Option<&BTreeMap<String, Value>>,
) -> BTreeMap<String, String> {
    options
        .iter()
        .map(|o| (o.id.clone(), o.resolve(saved.and_then(|m| m.get(&o.id)))))
        .collect()
}

/// Sprawdza wartości z okna „Dostosuj wygląd”: każda opcja musi istnieć i pasować do swojego rodzaju.
/// Wynik – do zapisu w ustawieniach (`true` / `false` albo identyfikator wyboru).
pub fn check_values(
    options: &[SkinOption],
    values: &BTreeMap<String, Value>,
) -> Result<BTreeMap<String, Value>, String> {
    let mut out = BTreeMap::new();
    for (id, v) in values {
        let o = options
            .iter()
            .find(|o| o.id == *id)
            .ok_or_else(|| tr!("skórka nie ma opcji „{id}”", id = id))?;
        o.check(v)
            .ok_or_else(|| tr!("niedozwolona wartość opcji „{option}”", option = o.label))?;
        out.insert(id.clone(), v.clone());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(json: &str) -> Vec<RawOption> {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn options_are_checked_and_resolved() {
        let o = parse(raw(r#"[
            {"id":"tlo","label":" Tło okien ","type":"choice",
             "choices":[{"id":"plaskie","label":"Płaskie"},{"id":"rozjasnione","label":"Z rozjaśnieniem"}],
             "default":"rozjasnione"},
            {"id":"cienie","label":"Cienie","type":"bool","default":true},
            {"id":"ramki","label":"Ramki","type":"bool"}]"#))
        .unwrap();
        assert_eq!(o[0].label, "Tło okien");
        assert_eq!(o[0].default, "rozjasnione");
        assert_eq!(o[1].default, "on");
        assert_eq!(o[2].default, "off");
        let mut saved = BTreeMap::new();
        saved.insert("tlo".to_owned(), Value::from("plaskie"));
        saved.insert("cienie".to_owned(), Value::from("tak")); // zły rodzaj – domyślna
        saved.insert("nie-ma".to_owned(), Value::Bool(true));
        let r = resolve_all(&o, Some(&saved));
        assert_eq!(r["tlo"], "plaskie");
        assert_eq!(r["cienie"], "on");
        assert_eq!(r["ramki"], "off");
        assert_eq!(r.len(), 3);

        let ok = BTreeMap::from([
            ("tlo".to_owned(), Value::from("rozjasnione")),
            ("ramki".to_owned(), Value::Bool(true)),
        ]);
        assert_eq!(check_values(&o, &ok).unwrap(), ok);
        for bad in [
            ("tlo", Value::from("inne")),
            ("tlo", Value::Bool(true)),
            ("ramki", Value::from("on")),
            ("obca", Value::Bool(true)),
        ] {
            let v = BTreeMap::from([(bad.0.to_owned(), bad.1.clone())]);
            assert!(check_values(&o, &v).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn broken_options_are_rejected() {
        for bad in [
            r#"[{"id":"Tlo","label":"T","type":"bool"}]"#,
            r#"[{"id":"1tlo","label":"T","type":"bool"}]"#,
            r#"[{"id":"tlo","label":"  ","type":"bool"}]"#,
            r#"[{"id":"tlo","label":"T","type":"bool"},{"id":"tlo","label":"U","type":"bool"}]"#,
            r#"[{"id":"tlo","label":"T","type":"bool","default":"tak"}]"#,
            r#"[{"id":"tlo","label":"T","type":"bool","choices":[{"id":"a","label":"A"}]}]"#,
            r#"[{"id":"tlo","label":"T","type":"choice","choices":[{"id":"a","label":"A"}]}]"#,
            r#"[{"id":"tlo","label":"T","type":"choice","choices":[{"id":"a","label":"A"},{"id":"a","label":"B"}]}]"#,
            r#"[{"id":"tlo","label":"T","type":"choice","choices":[{"id":"a","label":"A"},{"id":"b","label":"B"}],"default":"c"}]"#,
            r#"[{"id":"tlo","label":"T","type":"choice","choices":[{"id":"a b","label":"A"},{"id":"b","label":"B"}]}]"#,
        ] {
            assert!(parse(raw(bad)).is_err(), "{bad}");
        }
        assert!(
            serde_json::from_str::<Vec<RawOption>>(r#"[{"id":"a","label":"A","type":"slider"}]"#)
                .is_err()
        );
        let many: Vec<String> = (0..=MAX_OPTIONS)
            .map(|i| format!(r#"{{"id":"o{i}","label":"O","type":"bool"}}"#))
            .collect();
        assert!(parse(raw(&format!("[{}]", many.join(",")))).is_err());
    }
}
