//! Pokoje rozmów (czaty grupowe, XEP-0045): uczestnicy, przynależności, role i formularz
//! konfiguracji (XEP-0004). Typy na podstawie AQQ-RS (`crates/aqq-core/src/model.rs`), MIT.
//! Wszystko, co przychodzi z sieci albo z okna, przechodzi przez funkcje `clean_*` z limitami.

use serde::{Deserialize, Serialize};

use crate::contact::{Availability, clean_text};

/// Najdłuższy pseudonim w pokoju (jak w oknach dołączania i tworzenia wzoru: 64 znaki).
pub const MAX_NICK: usize = 64;
/// Najdłuższy temat pokoju.
pub const MAX_SUBJECT: usize = 1024;
/// Najwięcej uczestników jednego pokoju trzymanych w pamięci.
pub const MAX_OCCUPANTS: usize = 2000;
/// Najwięcej pól formularza konfiguracji.
pub const MAX_FIELDS: usize = 200;
/// Najwięcej wartości i opcji jednego pola.
pub const MAX_VALUES: usize = 500;
/// Najdłuższa wartość, etykieta albo opis pola.
pub const MAX_FIELD_TEXT: usize = 4096;
/// Najwięcej pozycji listy przynależności.
pub const MAX_AFFILIATIONS: usize = 5000;

/// Przynależność do pokoju (trwała, związana z identyfikatorem).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Affiliation {
    Owner,
    Admin,
    Member,
    Outcast,
    #[default]
    None,
}

impl Affiliation {
    /// Nazwa w protokole.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Admin => "admin",
            Self::Member => "member",
            Self::Outcast => "outcast",
            Self::None => "none",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "owner" => Self::Owner,
            "admin" => Self::Admin,
            "member" => Self::Member,
            "outcast" => Self::Outcast,
            _ => Self::None,
        }
    }

    /// Przynależności, które da się wylistować (zakładka „Powiązania”).
    pub const LISTED: [Self; 4] = [Self::Owner, Self::Admin, Self::Member, Self::Outcast];
}

/// Rola w pokoju (na czas obecności).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Moderator,
    Participant,
    Visitor,
    #[default]
    None,
}

impl Role {
    pub fn parse(s: &str) -> Self {
        match s {
            "moderator" => Self::Moderator,
            "participant" => Self::Participant,
            "visitor" => Self::Visitor,
            _ => Self::None,
        }
    }
}

/// Uczestnik pokoju.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Occupant {
    pub nick: String,
    /// Prawdziwy identyfikator (bez zasobu), gdy pokój go ujawnia.
    pub jid: Option<String>,
    pub affiliation: Affiliation,
    pub role: Role,
    pub availability: Availability,
    pub status: String,
}

/// Pseudonim: bez znaków sterujących, przycięty, nie pusty.
pub fn clean_nick(nick: &str) -> Option<String> {
    let n = clean_text(nick, MAX_NICK);
    (!n.is_empty()).then_some(n)
}

/// Rodzaj pola formularza (XEP-0004).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FieldKind {
    Boolean,
    Fixed,
    Hidden,
    JidMulti,
    JidSingle,
    ListMulti,
    ListSingle,
    TextMulti,
    TextPrivate,
    #[default]
    TextSingle,
}

impl FieldKind {
    /// Pole z wieloma wartościami.
    pub fn is_multi(self) -> bool {
        matches!(self, Self::JidMulti | Self::ListMulti | Self::TextMulti)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldOption {
    pub label: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormField {
    pub var: String,
    pub label: String,
    pub kind: FieldKind,
    pub desc: String,
    pub required: bool,
    pub values: Vec<String>,
    pub options: Vec<FieldOption>,
}

/// Formularz z serwera (konfiguracja pokoju).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Form {
    pub title: String,
    pub instructions: String,
    pub fields: Vec<FormField>,
}

fn text(s: &str) -> String {
    clean_text(s, MAX_FIELD_TEXT)
}

/// Wartość pola wielowierszowego: zachowuje tylko nowe wiersze.
fn multiline(s: &str) -> String {
    s.chars()
        .filter(|c| *c == '\n' || !c.is_control())
        .take(MAX_FIELD_TEXT)
        .collect()
}

impl FormField {
    /// Oczyszcza pole z sieci; pole bez `var` (poza „fixed”) jest bez znaczenia – `None`.
    pub fn clean(mut self) -> Option<Self> {
        self.var = text(&self.var);
        if self.var.is_empty() && self.kind != FieldKind::Fixed {
            return None;
        }
        self.label = text(&self.label);
        self.desc = text(&self.desc);
        self.values = self
            .values
            .iter()
            .take(MAX_VALUES)
            .map(|v| multiline(v))
            .collect();
        self.options = self
            .options
            .into_iter()
            .take(MAX_VALUES)
            .map(|o| FieldOption {
                label: text(&o.label),
                value: text(&o.value),
            })
            .collect();
        Some(self)
    }
}

impl Form {
    pub fn clean(mut self) -> Self {
        self.title = text(&self.title);
        self.instructions = multiline(&self.instructions);
        self.fields = self
            .fields
            .into_iter()
            .take(MAX_FIELDS)
            .filter_map(FormField::clean)
            .collect();
        self
    }
}

/// Odpowiedź na formularz z okna: pary `(var, wartości)`. Przyjmujemy tylko pola, które były
/// w formularzu serwera (bez „fixed”), wartości przycięte; pole pojedyncze – najwyżej jedna wartość.
pub fn clean_answer(form: &Form, answer: Vec<(String, Vec<String>)>) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for (var, values) in answer.into_iter().take(MAX_FIELDS) {
        let Some(field) = form
            .fields
            .iter()
            .find(|f| f.var == var && f.kind != FieldKind::Fixed)
        else {
            continue;
        };
        if out.iter().any(|(v, _)| *v == var) {
            continue;
        }
        let limit = if field.kind.is_multi() { MAX_VALUES } else { 1 };
        let values = values
            .iter()
            .take(limit)
            .map(|v| multiline(v))
            .collect::<Vec<_>>();
        out.push((var, values));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(var: &str, kind: FieldKind) -> FormField {
        FormField {
            var: var.into(),
            label: String::new(),
            kind,
            desc: String::new(),
            required: false,
            values: Vec::new(),
            options: Vec::new(),
        }
    }

    #[test]
    fn names_round_trip() {
        for a in Affiliation::LISTED {
            assert_eq!(Affiliation::parse(a.as_str()), a);
        }
        assert_eq!(Affiliation::parse("cokolwiek"), Affiliation::None);
        assert_eq!(Role::parse("visitor"), Role::Visitor);
        assert_eq!(clean_nick(" \u{7} "), None);
        assert_eq!(clean_nick(&"x".repeat(100)).unwrap().len(), MAX_NICK);
    }

    #[test]
    fn form_is_cleaned_and_answer_limited() {
        let mut long = field("muc#roomconfig_roomdesc", FieldKind::TextSingle);
        long.values = vec!["a\u{0}b".into(); 2000];
        let form = Form {
            title: "T\r".into(),
            instructions: "x\ny".into(),
            fields: vec![
                field("", FieldKind::TextSingle),
                field("", FieldKind::Fixed),
                long,
                field("muc#roomconfig_roomadmins", FieldKind::JidMulti),
            ],
        }
        .clean();
        assert_eq!(form.title, "T");
        assert_eq!(form.instructions, "x\ny");
        assert_eq!(form.fields.len(), 3);
        assert_eq!(form.fields[1].values.len(), MAX_VALUES);
        assert_eq!(form.fields[1].values[0], "ab");

        let answer = clean_answer(
            &form,
            vec![
                (
                    "muc#roomconfig_roomdesc".into(),
                    vec!["1".into(), "2".into()],
                ),
                ("muc#roomconfig_roomdesc".into(), vec!["3".into()]),
                (
                    "muc#roomconfig_roomadmins".into(),
                    vec!["a@x".into(), "b@x".into()],
                ),
                ("obce".into(), vec!["?".into()]),
            ],
        );
        assert_eq!(
            answer,
            vec![
                ("muc#roomconfig_roomdesc".to_string(), vec!["1".to_string()]),
                (
                    "muc#roomconfig_roomadmins".to_string(),
                    vec!["a@x".to_string(), "b@x".to_string()]
                ),
            ]
        );
    }
}
