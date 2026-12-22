//! Ekran powitalny skórki (`skin.splash`): obrazek i napis z wersją programu w miejscu, kolorze
//! i rozmiarze z opisu skórki. Wzór: ekran powitalny kompozycji AQQ 3.0 (plik opisu z obrazem,
//! położeniem i kolorem napisu); działanie na podstawie AQQ-RS (`app/src/theme_options.rs`,
//! `SplashView`), MIT.

use hejka_core::tr;
use serde::{Deserialize, Serialize};

use crate::{Error, Files};

/// Największa współrzędna napisu (piksele od lewego górnego rogu obrazka).
pub const MAX_POS: i32 = 2000;
/// Rozmiar napisu w punktach.
pub const FONT_SIZES: std::ops::RangeInclusive<u8> = 8..=24;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawSplash {
    image: String,
    #[serde(default)]
    text: RawText,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawText {
    x: Option<i32>,
    y: Option<i32>,
    color: Option<String>,
    size: Option<u8>,
    bold: Option<bool>,
}

/// Napis z wersją programu na ekranie powitalnym.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SplashText {
    pub x: i32,
    pub y: i32,
    /// `#rgb` albo `#rrggbb`.
    pub color: String,
    pub size: u8,
    pub bold: bool,
}

/// Ekran powitalny po sprawdzeniu: ścieżka obrazka w paczce i napis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Splash {
    pub image: String,
    pub text: SplashText,
}

/// Ekran powitalny dla okna: obrazek jako `data:` i napis.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SplashView {
    pub image: String,
    pub text: SplashText,
}

fn bad(msg: String) -> Error {
    Error::Package(tr!("ekran powitalny: {error}", error = msg))
}

fn is_hex_color(c: &str) -> bool {
    c.strip_prefix('#')
        .is_some_and(|h| (h.len() == 3 || h.len() == 6) && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Sprawdza opis; `strict` (instalacja) – sprawdza też obrazek, skórka na dysku – dopiero przy
/// wyświetlaniu (`view`).
pub(crate) fn parse(raw: RawSplash, files: &dyn Files, strict: bool) -> Result<Splash, Error> {
    let image = crate::zip::clean_path(&raw.image).ok_or_else(|| {
        bad(tr!(
            "niedozwolona ścieżka obrazka {image}",
            image = raw.image
        ))
    })?;
    if strict {
        view_image(files, &image)?;
    }
    let t = raw.text;
    let pos = |v: Option<i32>, what: &str| match v.unwrap_or(12) {
        p @ 0..=MAX_POS => Ok(p),
        p => Err(bad(tr!(
            "położenie napisu {what}={position} poza 0–{max}",
            what = what,
            position = p,
            max = MAX_POS
        ))),
    };
    let color = t.color.unwrap_or_else(|| "#000000".into());
    if !is_hex_color(&color) {
        return Err(bad(tr!("kolor napisu – tylko #rgb albo #rrggbb")));
    }
    let size = t.size.unwrap_or(10);
    if !FONT_SIZES.contains(&size) {
        return Err(bad(tr!(
            "rozmiar napisu {size} poza {min}–{max}",
            size = size,
            min = FONT_SIZES.start(),
            max = FONT_SIZES.end()
        )));
    }
    Ok(Splash {
        image,
        text: SplashText {
            x: pos(t.x, "x")?,
            y: pos(t.y, "y")?,
            color,
            size,
            bold: t.bold.unwrap_or(false),
        },
    })
}

fn view_image(files: &dyn Files, path: &str) -> Result<String, Error> {
    crate::skin::picture(files, path, &tr!("obrazek ekranu powitalnego"))
}

/// Ekran powitalny do wyświetlenia (obrazek sprawdzany przy każdym odczycie).
pub(crate) fn view(splash: &Splash, files: &dyn Files) -> Result<SplashView, Error> {
    Ok(SplashView {
        image: view_image(files, &splash.image)?,
        text: splash.text.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    struct Mem(BTreeMap<&'static str, Vec<u8>>);
    impl Files for Mem {
        fn read(&self, path: &str, max: usize) -> Option<Vec<u8>> {
            self.0.get(path).filter(|d| d.len() <= max).cloned()
        }
    }

    fn raw(json: &str) -> RawSplash {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn splash_is_checked() {
        let mut f = Mem(BTreeMap::new());
        f.0.insert("powitanie.png", b"\x89PNG\r\n\x1a\nreszta".to_vec());
        f.0.insert("udaje.png", b"<svg onload=x>".to_vec());

        let s = parse(raw(r#"{"image":"powitanie.png"}"#), &f, true).unwrap();
        assert_eq!(
            s.text,
            SplashText {
                x: 12,
                y: 12,
                color: "#000000".into(),
                size: 10,
                bold: false
            }
        );
        let s = parse(
            raw(r##"{"image":"powitanie.png","text":{"x":20,"y":140,"color":"#fff","size":12,"bold":true}}"##),
            &f,
            true,
        )
        .unwrap();
        assert_eq!(
            (s.text.x, s.text.y, s.text.size, s.text.bold),
            (20, 140, 12, true)
        );
        assert!(
            view(&s, &f)
                .unwrap()
                .image
                .starts_with("data:image/png;base64,")
        );

        for bad in [
            r#"{"image":"../powitanie.png"}"#,
            r#"{"image":"brak.png"}"#,
            r#"{"image":"udaje.png"}"#,
            r#"{"image":"powitanie.png","text":{"x":-1}}"#,
            r#"{"image":"powitanie.png","text":{"y":2001}}"#,
            r#"{"image":"powitanie.png","text":{"color":"red"}}"#,
            r##"{"image":"powitanie.png","text":{"color":"#12345g"}}"##,
            r#"{"image":"powitanie.png","text":{"size":30}}"#,
        ] {
            assert!(parse(raw(bad), &f, true).is_err(), "{bad}");
        }
        // Nieznane pole – błąd odczytu opisu.
        assert!(serde_json::from_str::<RawSplash>(r#"{"image":"a.png","sound":"b.wav"}"#).is_err());
        // Skórka na dysku: obrazek sprawdza dopiero wyświetlenie.
        let s = parse(raw(r#"{"image":"udaje.png"}"#), &f, false).unwrap();
        assert!(view(&s, &f).is_err());
    }
}
