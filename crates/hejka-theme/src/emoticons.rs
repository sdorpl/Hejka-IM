//! Zestawy emotikon: każda emotka ma wyzwalacze (np. `:)`, `:-)`) i obrazek z dodatku albo
//! znak Unicode. Zestaw wbudowany używa znaków Unicode – bez grafik. Zamianę w treści robi
//! okno (węzły DOM, nigdy HTML z tekstu), według [`Emoticon::codes`].

use hejka_core::tr;
use serde::{Deserialize, Serialize};

use crate::{Error, Files, Manifest, data_uri, mime, zip::clean_path};

/// Identyfikator zestawu wbudowanego.
pub const BUILTIN: &str = "standard";
/// Najwięcej emotek w zestawie, wyzwalaczy jednej emotki i najdłuższy wyzwalacz (znaki).
pub const MAX_ITEMS: usize = 1000;
pub const MAX_CODES: usize = 10;
pub const MAX_CODE: usize = 16;
/// Najdłuższy tekst emotki tekstowej (znaki).
pub const MAX_TEXT: usize = 16;
/// Największy obrazek i suma obrazków zestawu.
pub const MAX_IMAGE: usize = 256 * 1024;
pub const MAX_TOTAL: usize = 8 * 1024 * 1024;

/// Emotka gotowa dla okna: obrazek (`data:`) albo tekst.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Emoticon {
    pub codes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawItem {
    codes: Vec<String>,
    #[serde(default)]
    image: Option<String>,
    #[serde(default)]
    text: Option<String>,
}

/// Wyzwalacz: 1–16 znaków, bez odstępów i znaków sterujących.
pub fn is_valid_code(code: &str) -> bool {
    let n = code.chars().count();
    (1..=MAX_CODE).contains(&n) && !code.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Zestaw wbudowany: popularne wyzwalacze tekstowe → znaki Unicode.
pub fn builtin() -> Vec<Emoticon> {
    const SET: &[(&str, &[&str])] = &[
        ("🙂", &[":)", ":-)"]),
        ("😀", &[":D", ":-D"]),
        ("😉", &[";)", ";-)"]),
        ("🙁", &[":(", ":-("]),
        ("😛", &[":P", ":-P", ":p", ":-p"]),
        ("😮", &[":O", ":-O", ":o", ":-o"]),
        ("😢", &[";(", ";-(", ":'("]),
        ("😐", &[":|", ":-|"]),
        ("😕", &[":/", ":-/"]),
        ("😎", &["8)", "8-)", "B)"]),
        ("😠", &[">:(", ">:-("]),
        ("😇", &["O:)", "O:-)"]),
        ("😘", &[":*", ":-*"]),
        ("😂", &["xD", "XD"]),
        ("😳", &[":$", ":-$"]),
        ("❤️", &["<3"]),
        ("💔", &["</3"]),
        ("👍", &["(y)", "(Y)"]),
        ("👎", &["(n)", "(N)"]),
        ("🌹", &["@}->--", "(F)"]),
        ("☕", &["(C)", "(c)"]),
        ("🍺", &["(B)", "(b)"]),
        ("⭐", &["(*)"]),
        ("😴", &["|-)"]),
        ("🤔", &[":-?"]),
    ];
    SET.iter()
        .map(|(text, codes)| Emoticon {
            codes: codes.iter().map(|c| (*c).to_owned()).collect(),
            image: None,
            text: Some((*text).to_owned()),
        })
        .collect()
}

/// Wczytuje zestaw z opisu i plików dodatku.
pub(crate) fn load(m: &Manifest, files: &dyn Files) -> Result<Vec<Emoticon>, Error> {
    let raw: Vec<RawItem> = serde_json::from_value(
        m.section("emoticons")
            .cloned()
            .ok_or_else(|| Error::Package(tr!("zestaw bez części „emoticons”")))?,
    )
    .map_err(|e| Error::Package(tr!("część „emoticons”: {error}", error = e)))?;
    if raw.is_empty() || raw.len() > MAX_ITEMS {
        return Err(Error::Package(tr!(
            "zestaw musi mieć od 1 do {max} emotek",
            max = MAX_ITEMS
        )));
    }
    let mut total = 0usize;
    let mut out = Vec::with_capacity(raw.len());
    for (i, item) in raw.into_iter().enumerate() {
        let n = i + 1;
        if item.codes.is_empty() || item.codes.len() > MAX_CODES {
            return Err(Error::Package(tr!(
                "emotka {number}: od 1 do {max} wyzwalaczy",
                number = n,
                max = MAX_CODES
            )));
        }
        if let Some(bad) = item.codes.iter().find(|c| !is_valid_code(c)) {
            return Err(Error::Package(tr!(
                "emotka {number}: niedozwolony wyzwalacz „{trigger}”",
                number = n,
                trigger = bad
            )));
        }
        let (image, text) = match (item.image, item.text) {
            (Some(path), None) => {
                let path = clean_path(&path).ok_or_else(|| {
                    Error::Package(tr!("emotka {number}: niedozwolona ścieżka", number = n))
                })?;
                let mime = mime(&path)
                    .filter(|m| m.starts_with("image/"))
                    .ok_or_else(|| Error::Package(tr!("{path} nie jest obrazkiem", path = path)))?;
                let data = files.read(&path, MAX_IMAGE).ok_or_else(|| {
                    Error::Package(tr!("brak obrazka {path} albo jest za duży", path = path))
                })?;
                total += data.len();
                if total > MAX_TOTAL {
                    return Err(Error::Package(tr!("obrazki zestawu są za duże")));
                }
                (Some(data_uri(mime, &data)), None)
            }
            (None, Some(t)) => {
                let t = crate::clean_text(&t, MAX_TEXT, false);
                if t.is_empty() {
                    return Err(Error::Package(tr!(
                        "emotka {number}: pusty tekst",
                        number = n
                    )));
                }
                (None, Some(t))
            }
            _ => {
                return Err(Error::Package(tr!(
                    "emotka {number}: podaj obrazek („image”) albo tekst („text”)",
                    number = n
                )));
            }
        };
        out.push(Emoticon {
            codes: item.codes,
            image,
            text,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct One;
    impl Files for One {
        fn read(&self, path: &str, _max: usize) -> Option<Vec<u8>> {
            (path == "usmiech.png").then(|| b"PNG".to_vec())
        }
    }

    fn set(items: &str) -> Result<Vec<Emoticon>, Error> {
        let json =
            format!(r#"{{"format":1,"kind":"emoticons","id":"e","name":"E","emoticons":{items}}}"#);
        load(&Manifest::parse(json.as_bytes()).unwrap(), &One)
    }

    #[test]
    fn loads_images_and_text() {
        let s =
            set(r#"[{"codes":[":)"],"image":"usmiech.png"},{"codes":["<3"],"text":"❤"}]"#).unwrap();
        assert!(
            s[0].image
                .as_deref()
                .unwrap()
                .starts_with("data:image/png;base64,")
        );
        assert_eq!(s[1].text.as_deref(), Some("❤"));
    }

    #[test]
    fn rejects_bad_items() {
        for bad in [
            "[]",
            r#"[{"codes":[],"text":"x"}]"#,
            r#"[{"codes":["a b"],"text":"x"}]"#,
            r#"[{"codes":[":)"]}]"#,
            r#"[{"codes":[":)"],"image":"brak.png"}]"#,
            r#"[{"codes":[":)"],"image":"usmiech.exe"}]"#,
            r#"[{"codes":[":)"],"image":"../usmiech.png"}]"#,
        ] {
            assert!(set(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn builtin_is_valid() {
        let b = builtin();
        assert!(b.iter().all(|e| e.codes.iter().all(|c| is_valid_code(c))));
    }
}
