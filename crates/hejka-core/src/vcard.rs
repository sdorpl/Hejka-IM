//! Wizytówka kontaktu albo własna (vCard). Pola jak w oknie wizytówki wzoru; wszystkie są
//! tekstem z sieci, więc [`VCard::clean`] przycina je i usuwa znaki sterujące. Awatar – osobno
//! (etap 6).

use serde::{Deserialize, Serialize};

use crate::contact::clean_text;

/// Najdłuższe pole wizytówki.
pub const MAX_FIELD: usize = 1024;
/// Najdłuższy opis (pole wielowierszowe).
pub const MAX_DESCRIPTION: usize = 8192;
/// Najwięcej adresów e-mail.
pub const MAX_EMAILS: usize = 8;

/// Adres (dom albo praca).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Address {
    pub street: String,
    pub extra: String,
    pub locality: String,
    pub region: String,
    pub postcode: String,
    pub country: String,
    pub phone: String,
    pub fax: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct VCard {
    pub full_name: String,
    pub nickname: String,
    pub given: String,
    pub middle: String,
    pub family: String,
    pub cell_phone: String,
    pub url: String,
    /// Zawód.
    pub role: String,
    /// Data urodzenia `RRRR-MM-DD` (albo tekst, jaki przysłał serwer).
    pub birthday: String,
    pub emails: Vec<String>,
    pub description: String,
    pub home: Address,
    pub work: Address,
    pub org_name: String,
    pub org_unit: String,
    pub title: String,
    /// Role osoby w konferencji, z której otwarto wizytówkę (sieć wtyczki, od 0.9.14; np. role
    /// na serwerze Discorda) – tylko do odczytu, do [`MAX_ROLES`] po [`MAX_ROLE`] znaków.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub roles: Vec<String>,
    /// Pola własne sieci wtyczki (od 0.9.21, akcja `vcard` z `extra`) – do [`MAX_EXTRA`].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub extra: Vec<Extra>,
}

/// Pole własne sieci w wizytówce: identyfikator (nadaje wtyczka), etykieta i wartość;
/// `editable` – we własnej wizytówce wartość można zmienić i zapisać.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Extra {
    pub id: String,
    pub label: String,
    pub value: String,
    pub editable: bool,
}

/// Najwięcej pól własnych sieci, najdłuższy identyfikator i etykieta.
pub const MAX_EXTRA: usize = 16;
pub const MAX_EXTRA_ID: usize = 32;
pub const MAX_EXTRA_LABEL: usize = 64;

impl Extra {
    /// Identyfikator pola: litery ASCII, cyfry, `_` i `-`, do [`MAX_EXTRA_ID`].
    pub fn id_ok(id: &str) -> bool {
        (1..=MAX_EXTRA_ID).contains(&id.len())
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    }
}

/// Najwięcej ról w wizytówce i najdłuższa nazwa roli.
pub const MAX_ROLES: usize = 20;
pub const MAX_ROLE: usize = 64;

fn field(s: &mut String) {
    *s = clean_text(s, MAX_FIELD);
}

impl Address {
    fn clean(&mut self) {
        for f in [
            &mut self.street,
            &mut self.extra,
            &mut self.locality,
            &mut self.region,
            &mut self.postcode,
            &mut self.country,
            &mut self.phone,
            &mut self.fax,
        ] {
            field(f);
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

impl VCard {
    /// Przycina pola do limitów i usuwa znaki sterujące (opis zachowuje nowe wiersze).
    pub fn clean(&mut self) {
        for f in [
            &mut self.full_name,
            &mut self.nickname,
            &mut self.given,
            &mut self.middle,
            &mut self.family,
            &mut self.cell_phone,
            &mut self.url,
            &mut self.role,
            &mut self.birthday,
            &mut self.org_name,
            &mut self.org_unit,
            &mut self.title,
        ] {
            field(f);
        }
        self.description = self
            .description
            .chars()
            .filter(|c| *c == '\n' || !c.is_control())
            .take(MAX_DESCRIPTION)
            .collect::<String>()
            .trim()
            .to_owned();
        let mut emails = Vec::new();
        for e in self.emails.drain(..) {
            let e = clean_text(&e, MAX_FIELD);
            if !e.is_empty() && !emails.contains(&e) && emails.len() < MAX_EMAILS {
                emails.push(e);
            }
        }
        self.emails = emails;
        let mut roles = Vec::new();
        for r in self.roles.drain(..) {
            let r = clean_text(&r, MAX_ROLE);
            if !r.is_empty() && !roles.contains(&r) && roles.len() < MAX_ROLES {
                roles.push(r);
            }
        }
        self.roles = roles;
        let mut extra: Vec<Extra> = Vec::new();
        for mut e in self.extra.drain(..) {
            e.label = clean_text(&e.label, MAX_EXTRA_LABEL);
            field(&mut e.value);
            let ok = Extra::id_ok(&e.id) && !e.label.is_empty();
            if ok && extra.len() < MAX_EXTRA && extra.iter().all(|x| x.id != e.id) {
                extra.push(e);
            }
        }
        self.extra = extra;
        self.home.clean();
        self.work.clean();
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_limits_fields() {
        let mut v = VCard {
            nickname: format!("Ola\u{7}{}", "x".repeat(2000)),
            description: "linia 1\nlinia 2\u{0}".into(),
            emails: vec![" a@x.pl ".into(), "a@x.pl".into(), String::new()],
            ..Default::default()
        };
        v.emails.extend((0..20).map(|i| format!("{i}@x.pl")));
        v.home.locality = "Kraków\r".into();
        v.clean();
        assert!(v.nickname.starts_with("Ola "));
        assert_eq!(v.nickname.chars().count(), MAX_FIELD);
        assert_eq!(v.description, "linia 1\nlinia 2");
        assert_eq!(v.emails[0], "a@x.pl");
        assert_eq!(v.emails.len(), MAX_EMAILS);
        assert_eq!(v.home.locality, "Kraków");
        assert!(VCard::default().is_empty());
    }

    #[test]
    fn extra_fields_are_limited() {
        let one = |id: &str, label: &str| Extra {
            id: id.into(),
            label: label.into(),
            value: "a\u{7}b".into(),
            editable: true,
        };
        let mut v = VCard {
            extra: vec![
                one("wiek", "Wiek"),
                one("wiek", "Drugi"),
                one("zły id", "X"),
                one("y", " "),
            ],
            ..Default::default()
        };
        v.extra
            .extend((0..40).map(|i| one(&format!("p{i}"), &"x".repeat(200))));
        v.clean();
        assert_eq!(v.extra.len(), MAX_EXTRA);
        assert_eq!(
            (v.extra[0].id.as_str(), v.extra[1].id.as_str()),
            ("wiek", "p0")
        );
        assert!(!v.extra[0].value.contains('\u{7}'));
        assert_eq!(v.extra[1].label.chars().count(), MAX_EXTRA_LABEL);
    }

    #[test]
    fn unknown_fields_from_window_are_rejected() {
        assert!(serde_json::from_str::<VCard>(r#"{"nickname":"a","photo":"x"}"#).is_err());
        assert!(serde_json::from_str::<VCard>(r#"{"nickname":"a"}"#).is_ok());
    }
}
