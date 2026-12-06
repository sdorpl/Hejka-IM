//! Ustawienia programu (`settings.json`). Plik pochodzi z dysku, więc po wczytaniu każda
//! wartość przechodzi przez [`Settings::sanitize`]: wartości spoza zakresu wracają do domyślnych
//! albo są przycinane. Nieznane pola są pomijane (zgodność z nowszymi wersjami).

use serde::{Deserialize, Serialize};

/// Najmniejszy i największy rozmiar okna listy kontaktów (piksele CSS).
pub const MAIN_WIDTH: (u32, u32) = (200, 4000);
pub const MAIN_HEIGHT: (u32, u32) = (300, 4000);
/// Najdłuższa nazwa skórki.
pub const MAX_SKIN_NAME: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Język interfejsu (na razie tylko „pl”).
    pub language: String,
    /// Nazwa katalogu skórki.
    pub skin: String,
    /// Pokazywanie niedostępnych kontaktów na liście.
    pub show_offline: bool,
    pub main_window: WindowGeometry,
}

/// Rozmiar i położenie okna. Położenie `None` – okno ustawia system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowGeometry {
    pub width: u32,
    pub height: u32,
    pub x: Option<i32>,
    pub y: Option<i32>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "pl".into(),
            skin: "standard".into(),
            show_offline: true,
            main_window: WindowGeometry::default(),
        }
    }
}

impl Default for WindowGeometry {
    fn default() -> Self {
        Self {
            width: 310,
            height: 640,
            x: None,
            y: None,
        }
    }
}

/// Nazwa skórki: litery, cyfry, `-`, `_`, spacja; bez ścieżek.
pub fn is_valid_skin_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_SKIN_NAME
        && name != "."
        && name != ".."
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' ' | '.'))
        && !name.starts_with('.')
}

impl Settings {
    /// Poprawia wartości wczytane z pliku. Zwraca `true`, gdy coś zmieniono.
    pub fn sanitize(&mut self) -> bool {
        let before = self.clone();
        let defaults = Settings::default();
        if self.language != "pl" {
            self.language = defaults.language;
        }
        if !is_valid_skin_name(&self.skin) {
            self.skin = defaults.skin;
        }
        let g = &mut self.main_window;
        g.width = g.width.clamp(MAIN_WIDTH.0, MAIN_WIDTH.1);
        g.height = g.height.clamp(MAIN_HEIGHT.0, MAIN_HEIGHT.1);
        // Położenie daleko poza ekranami – niech ustawi system.
        const FAR: i32 = 100_000;
        if g.x.is_some_and(|x| x.abs() > FAR) || g.y.is_some_and(|y| y.abs() > FAR) {
            g.x = None;
            g.y = None;
        }
        *self != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_and_unknown_fields() {
        let s: Settings = serde_json::from_str(r#"{"show_offline":false,"cos_nowego":1}"#).unwrap();
        assert!(!s.show_offline);
        assert_eq!(s.skin, "standard");
    }

    #[test]
    fn sanitize_fixes_out_of_range() {
        let mut s: Settings = serde_json::from_str(
            r#"{"language":"xx","skin":"../../etc","main_window":{"width":5,"height":99999,"x":999999,"y":3}}"#,
        )
        .unwrap();
        assert!(s.sanitize());
        assert_eq!(s.language, "pl");
        assert_eq!(s.skin, "standard");
        assert_eq!(s.main_window.width, MAIN_WIDTH.0);
        assert_eq!(s.main_window.height, MAIN_HEIGHT.1);
        assert_eq!((s.main_window.x, s.main_window.y), (None, None));
        assert!(!Settings::default().clone().sanitize());
    }

    #[test]
    fn skin_names() {
        assert!(is_valid_skin_name("standard"));
        assert!(is_valid_skin_name("Czarna Magia 2.0"));
        for bad in [
            "",
            ".",
            "..",
            ".ukryta",
            "a/b",
            "a\\b",
            &"x".repeat(MAX_SKIN_NAME + 1),
        ] {
            assert!(!is_valid_skin_name(bad), "{bad:?}");
        }
    }
}
