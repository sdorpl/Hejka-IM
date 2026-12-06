//! Ustawienia programu (`settings.json`). Plik pochodzi z dysku, więc po wczytaniu każda
//! wartość przechodzi przez [`Settings::sanitize`]: wartości spoza zakresu wracają do domyślnych
//! albo są przycinane. Nieznane pola są pomijane (zgodność z nowszymi wersjami).

use serde::{Deserialize, Serialize};

use crate::contact::{MAX_NAME, clean_text};
use crate::roster::SortKey;

/// Najmniejszy i największy rozmiar okna listy kontaktów (piksele CSS).
pub const MAIN_WIDTH: (u32, u32) = (200, 4000);
pub const MAIN_HEIGHT: (u32, u32) = (300, 4000);
/// Najdłuższy identyfikator dodatku (skórki, zestawu emotikon, zestawu dźwięków).
pub const MAX_ADDON_ID: usize = 64;
/// Najwięcej zestawów emotikon i wyłączonych zdarzeń dźwiękowych w ustawieniach.
pub const MAX_ADDON_LIST: usize = 64;
/// Najdłuższy próg automatycznej zmiany stanu (minuty).
pub const MAX_AUTO_MINUTES: u32 = 999;
/// Najwięcej pozycji na listach grup w ustawieniach.
pub const MAX_GROUP_LIST: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Język interfejsu (na razie tylko „pl”).
    pub language: String,
    /// Identyfikator skórki (dodatek albo wbudowana „standard”).
    pub skin: String,
    /// Pokazywanie niedostępnych kontaktów na liście.
    pub show_offline: bool,
    /// Opisy kontaktów pod nazwą na liście.
    pub show_descriptions: bool,
    /// Klucze sortowania kontaktów (okno sortowania).
    pub sort: Vec<SortKey>,
    /// Grupy na szczycie listy, w tej kolejności.
    pub group_order: Vec<String>,
    /// Zwinięte grupy.
    pub collapsed_groups: Vec<String>,
    /// Grupy dodane bez kontaktów (serwer XMPP pustych grup nie przechowuje).
    pub extra_groups: Vec<String>,
    pub chat: ChatSettings,
    pub emoticons: EmoticonSettings,
    pub sounds: SoundSettings,
    pub auto: AutoSettings,
    pub main_window: WindowGeometry,
}

/// Emotikony (strona „Emotikony”).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmoticonSettings {
    /// Emotki w treści rozmów.
    pub in_chat: bool,
    /// Emotki w opisach kontaktów na liście.
    pub in_descriptions: bool,
    /// Restrykcyjnie: emotka tylko jako osobne słowo (nie wewnątrz wyrażeń).
    pub strict: bool,
    /// Włączone zestawy, od najwyższego priorytetu.
    pub sets: Vec<String>,
}

impl Default for EmoticonSettings {
    fn default() -> Self {
        Self {
            in_chat: true,
            in_descriptions: true,
            strict: false,
            sets: vec!["standard".into()],
        }
    }
}

/// Dźwięki (strona „Dźwięki”).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundSettings {
    pub enabled: bool,
    /// Głośność 0–100.
    pub volume: u8,
    /// Zestaw dźwięków.
    pub set: String,
    /// Zdarzenia bez dźwięku.
    pub muted: Vec<String>,
}

impl Default for SoundSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            volume: 70,
            set: "standard".into(),
            muted: vec!["message_out".into(), "room_out".into()],
        }
    }
}

/// Automatyczna zmiana stanu przy bezczynności (minuty; 0 – wyłączone).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoSettings {
    /// Po tylu minutach „Połączony”/„Wolny” przechodzi w „Oddalony”.
    pub away_minutes: u32,
    /// Po tylu minutach – w „Nieobecny”.
    pub xa_minutes: u32,
}

impl Default for AutoSettings {
    fn default() -> Self {
        Self {
            away_minutes: 5,
            xa_minutes: 15,
        }
    }
}

/// Ustawienia rozmowy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatSettings {
    /// Enter wysyła (Ctrl+Enter – nowy wiersz); inaczej odwrotnie.
    pub send_on_enter: bool,
    /// Wysyłanie rozmówcy informacji, że piszemy.
    pub send_typing: bool,
    /// Pokazywanie, że rozmówca pisze.
    pub show_typing: bool,
    /// Nowa wiadomość otwiera okno rozmów na wierzchu (inaczej w tle).
    pub focus_on_message: bool,
    /// Zapisywanie rozmów w archiwum.
    pub archive: bool,
    /// Ile ostatnich wiadomości z archiwum pokazać przy otwarciu rozmowy (0 – żadnej).
    pub recent_lines: u32,
}

/// Najwięcej wiadomości z archiwum przy otwarciu rozmowy.
pub const MAX_RECENT_LINES: u32 = 100;

impl Default for ChatSettings {
    fn default() -> Self {
        Self {
            send_on_enter: true,
            send_typing: true,
            show_typing: true,
            focus_on_message: false,
            archive: true,
            recent_lines: 10,
        }
    }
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
            show_descriptions: true,
            sort: vec![SortKey::Status, SortKey::Name],
            group_order: Vec::new(),
            collapsed_groups: Vec::new(),
            extra_groups: Vec::new(),
            chat: ChatSettings::default(),
            emoticons: EmoticonSettings::default(),
            sounds: SoundSettings::default(),
            auto: AutoSettings::default(),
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

/// Identyfikator dodatku: małe litery ASCII, cyfry, `-`, `_`; zaczyna się literą lub cyfrą
/// (ta sama reguła co w `hejka-theme` – to nazwa katalogu dodatku).
pub fn is_valid_addon_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ADDON_ID
        && id.as_bytes()[0].is_ascii_alphanumeric()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// Lista identyfikatorów: poprawne, bez powtórzeń, najwyżej [`MAX_ADDON_LIST`].
pub fn clean_id_list(list: &mut Vec<String>, valid: impl Fn(&str) -> bool) {
    let mut out: Vec<String> = Vec::new();
    for id in list.drain(..) {
        if valid(&id) && !out.contains(&id) && out.len() < MAX_ADDON_LIST {
            out.push(id);
        }
    }
    *list = out;
}

impl Settings {
    /// Poprawia wartości wczytane z pliku. Zwraca `true`, gdy coś zmieniono.
    pub fn sanitize(&mut self) -> bool {
        let before = self.clone();
        let defaults = Settings::default();
        if self.language != "pl" {
            self.language = defaults.language;
        }
        if !is_valid_addon_id(&self.skin) {
            self.skin = defaults.skin;
        }
        clean_id_list(&mut self.emoticons.sets, is_valid_addon_id);
        if !is_valid_addon_id(&self.sounds.set) {
            self.sounds.set = defaults.sounds.set;
        }
        self.sounds.volume = self.sounds.volume.min(100);
        clean_id_list(&mut self.sounds.muted, |e| {
            !e.is_empty() && e.len() <= 32 && e.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
        });
        self.auto.away_minutes = self.auto.away_minutes.min(MAX_AUTO_MINUTES);
        self.auto.xa_minutes = self.auto.xa_minutes.min(MAX_AUTO_MINUTES);
        self.chat.recent_lines = self.chat.recent_lines.min(MAX_RECENT_LINES);
        // Każdy klucz sortowania najwyżej raz.
        let mut keys = Vec::new();
        for k in self.sort.drain(..) {
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
        self.sort = keys;
        for list in [
            &mut self.group_order,
            &mut self.collapsed_groups,
            &mut self.extra_groups,
        ] {
            clean_group_list(list);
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

/// Lista nazw grup: oczyszczone, bez pustych i powtórzeń, najwyżej [`MAX_GROUP_LIST`].
pub fn clean_group_list(list: &mut Vec<String>) {
    let mut out: Vec<String> = Vec::new();
    for g in list.drain(..) {
        let g = clean_text(&g, MAX_NAME);
        if !g.is_empty() && !out.contains(&g) && out.len() < MAX_GROUP_LIST {
            out.push(g);
        }
    }
    *list = out;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_lists_and_sort_keys_are_cleaned() {
        let mut s: Settings = serde_json::from_str(
            r#"{"sort":["name","name","status"],"group_order":["A"," ","A","B\u0007"],"extra_groups":[]}"#,
        )
        .unwrap();
        assert!(s.sanitize());
        assert_eq!(s.sort, [SortKey::Name, SortKey::Status]);
        assert_eq!(s.group_order, ["A", "B"]);
        let many: Vec<String> = (0..1000).map(|i| format!("g{i}")).collect();
        s.collapsed_groups = many;
        s.sanitize();
        assert_eq!(s.collapsed_groups.len(), MAX_GROUP_LIST);
    }

    #[test]
    fn addon_settings_are_cleaned() {
        let mut s: Settings = serde_json::from_str(
            r#"{"emoticons":{"sets":["standard","../x","standard","Duze","moje"]},
                "sounds":{"volume":250,"set":"a/b","muted":["message_in","ZLE",""]},
                "auto":{"away_minutes":5000}}"#,
        )
        .unwrap();
        assert!(s.sanitize());
        assert_eq!(s.emoticons.sets, ["standard", "moje"]);
        assert_eq!(s.sounds.volume, 100);
        assert_eq!(s.sounds.set, "standard");
        assert_eq!(s.sounds.muted, ["message_in"]);
        assert_eq!(s.auto.away_minutes, MAX_AUTO_MINUTES);
        assert!(is_valid_addon_id("nocny-granat"));
        assert!(!is_valid_addon_id("Nocny granat"));
    }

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
    fn recent_lines_are_limited() {
        let mut s = Settings::default();
        s.chat.recent_lines = 100_000;
        assert!(s.sanitize());
        assert_eq!(s.chat.recent_lines, MAX_RECENT_LINES);
    }

    #[test]
    fn addon_ids() {
        assert!(is_valid_addon_id("standard"));
        assert!(is_valid_addon_id("czarna-magia_2"));
        for bad in [
            "",
            ".",
            "..",
            ".ukryta",
            "a/b",
            "a\\b",
            "Czarna Magia 2.0",
            "-a",
            &"x".repeat(MAX_ADDON_ID + 1),
        ] {
            assert!(!is_valid_addon_id(bad), "{bad:?}");
        }
    }
}
