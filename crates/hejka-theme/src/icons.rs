//! Ikony programu: zestaw wbudowany (`app/ui/icons/` – stany własne, akcje z Phosphor Duotone, MIT) i ikony
//! skórek (`skin.icons`, na razie tylko PNG). Do okna trafia spis nazwa → adres `data:` i sposób rysowania:
//! akcje wbudowane jako maska w kolorze tekstu (biorą barwę ze skórki), stany i ikony skórek jako obrazek.
//! Nazwy – kontrakt skórek (`app/ui/skin-contract.json`, część `icons`).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Serialize;

use crate::contract::{self, IconKind};

/// Największy plik ikony wbudowanej (SVG).
pub const MAX_BUILTIN_BYTES: usize = 4 * 1024;
/// Największa ikona skórki (PNG).
pub const MAX_SKIN_ICON: usize = 64 * 1024;
/// Największa ikona skórki w SVG (sprawdzana jak wbudowane).
pub const MAX_SKIN_SVG: usize = 16 * 1024;

/// Ikona gotowa dla okna.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Icon {
    /// Nazwa z kontraktu (zmienna `--hk-icon-<nazwa>`).
    pub name: String,
    /// Obrazek jako adres `data:`.
    pub url: String,
    /// `true` – maska w kolorze tekstu (akcje wbudowane); `false` – obrazek w swoich kolorach.
    pub mask: bool,
}

/// Pliki zestawu wbudowanego (nazwa z kontraktu → SVG).
const BUILTIN: &[(&str, &str)] = &[
    (
        "state-available",
        include_str!("../../../app/ui/icons/state-available.svg"),
    ),
    (
        "state-chatty",
        include_str!("../../../app/ui/icons/state-chatty.svg"),
    ),
    (
        "state-away",
        include_str!("../../../app/ui/icons/state-away.svg"),
    ),
    (
        "state-extended-away",
        include_str!("../../../app/ui/icons/state-extended-away.svg"),
    ),
    (
        "state-busy",
        include_str!("../../../app/ui/icons/state-busy.svg"),
    ),
    (
        "state-unavailable",
        include_str!("../../../app/ui/icons/state-unavailable.svg"),
    ),
    (
        "state-unknown",
        include_str!("../../../app/ui/icons/state-unknown.svg"),
    ),
    (
        "state-connecting",
        include_str!("../../../app/ui/icons/state-connecting.svg"),
    ),
    (
        "state-unread",
        include_str!("../../../app/ui/icons/state-unread.svg"),
    ),
    (
        "view-notifications",
        include_str!("../../../app/ui/icons/view-notifications.svg"),
    ),
    (
        "view-contacts",
        include_str!("../../../app/ui/icons/view-contacts.svg"),
    ),
    (
        "view-rooms",
        include_str!("../../../app/ui/icons/view-rooms.svg"),
    ),
    (
        "emoticons",
        include_str!("../../../app/ui/icons/emoticons.svg"),
    ),
    ("eraser", include_str!("../../../app/ui/icons/eraser.svg")),
    (
        "attention",
        include_str!("../../../app/ui/icons/attention.svg"),
    ),
    ("history", include_str!("../../../app/ui/icons/history.svg")),
    (
        "contact-add",
        include_str!("../../../app/ui/icons/contact-add.svg"),
    ),
    ("rooms", include_str!("../../../app/ui/icons/rooms.svg")),
    (
        "frame-minimize",
        include_str!("../../../app/ui/icons/frame-minimize.svg"),
    ),
    (
        "frame-maximize",
        include_str!("../../../app/ui/icons/frame-maximize.svg"),
    ),
    (
        "frame-restore",
        include_str!("../../../app/ui/icons/frame-restore.svg"),
    ),
    (
        "tab-list",
        include_str!("../../../app/ui/icons/tab-list.svg"),
    ),
    (
        "typing-active",
        include_str!("../../../app/ui/icons/typing-active.svg"),
    ),
    (
        "typing-composing",
        include_str!("../../../app/ui/icons/typing-composing.svg"),
    ),
    (
        "typing-paused",
        include_str!("../../../app/ui/icons/typing-paused.svg"),
    ),
    (
        "typing-inactive",
        include_str!("../../../app/ui/icons/typing-inactive.svg"),
    ),
    (
        "typing-gone",
        include_str!("../../../app/ui/icons/typing-gone.svg"),
    ),
    ("vcard", include_str!("../../../app/ui/icons/vcard.svg")),
    (
        "settings",
        include_str!("../../../app/ui/icons/settings.svg"),
    ),
    ("console", include_str!("../../../app/ui/icons/console.svg")),
    (
        "services",
        include_str!("../../../app/ui/icons/services.svg"),
    ),
    (
        "transport",
        include_str!("../../../app/ui/icons/transport.svg"),
    ),
    (
        "disconnect",
        include_str!("../../../app/ui/icons/disconnect.svg"),
    ),
    ("quit", include_str!("../../../app/ui/icons/quit.svg")),
    ("close", include_str!("../../../app/ui/icons/close.svg")),
    ("message", include_str!("../../../app/ui/icons/message.svg")),
    (
        "favorite",
        include_str!("../../../app/ui/icons/favorite.svg"),
    ),
    ("search", include_str!("../../../app/ui/icons/search.svg")),
    ("block", include_str!("../../../app/ui/icons/block.svg")),
    ("refresh", include_str!("../../../app/ui/icons/refresh.svg")),
    ("edit", include_str!("../../../app/ui/icons/edit.svg")),
    ("copy", include_str!("../../../app/ui/icons/copy.svg")),
    ("delete", include_str!("../../../app/ui/icons/delete.svg")),
    ("up", include_str!("../../../app/ui/icons/up.svg")),
    ("down", include_str!("../../../app/ui/icons/down.svg")),
    ("open", include_str!("../../../app/ui/icons/open.svg")),
    (
        "microphone",
        include_str!("../../../app/ui/icons/microphone.svg"),
    ),
    ("call", include_str!("../../../app/ui/icons/call.svg")),
    (
        "call-video",
        include_str!("../../../app/ui/icons/call-video.svg"),
    ),
    (
        "call-end",
        include_str!("../../../app/ui/icons/call-end.svg"),
    ),
    ("mic-off", include_str!("../../../app/ui/icons/mic-off.svg")),
    (
        "camera-off",
        include_str!("../../../app/ui/icons/camera-off.svg"),
    ),
    ("save", include_str!("../../../app/ui/icons/save.svg")),
    ("help", include_str!("../../../app/ui/icons/help.svg")),
    ("about", include_str!("../../../app/ui/icons/about.svg")),
    ("addons", include_str!("../../../app/ui/icons/addons.svg")),
    ("privacy", include_str!("../../../app/ui/icons/privacy.svg")),
    (
        "notice-info",
        include_str!("../../../app/ui/icons/notice-info.svg"),
    ),
    (
        "notice-warning",
        include_str!("../../../app/ui/icons/notice-warning.svg"),
    ),
    (
        "notice-error",
        include_str!("../../../app/ui/icons/notice-error.svg"),
    ),
    (
        "notice-wait",
        include_str!("../../../app/ui/icons/notice-wait.svg"),
    ),
    (
        "notice-secure",
        include_str!("../../../app/ui/icons/notice-secure.svg"),
    ),
    (
        "notice-ok",
        include_str!("../../../app/ui/icons/notice-ok.svg"),
    ),
    (
        "account-add",
        include_str!("../../../app/ui/icons/account-add.svg"),
    ),
    (
        "advanced",
        include_str!("../../../app/ui/icons/advanced.svg"),
    ),
    ("command", include_str!("../../../app/ui/icons/command.svg")),
    (
        "transfers",
        include_str!("../../../app/ui/icons/transfers.svg"),
    ),
    ("avatar", include_str!("../../../app/ui/icons/avatar.svg")),
    (
        "system-look",
        include_str!("../../../app/ui/icons/system-look.svg"),
    ),
    (
        "room-add",
        include_str!("../../../app/ui/icons/room-add.svg"),
    ),
    (
        "room-list",
        include_str!("../../../app/ui/icons/room-list.svg"),
    ),
    ("sort", include_str!("../../../app/ui/icons/sort.svg")),
    (
        "group-add",
        include_str!("../../../app/ui/icons/group-add.svg"),
    ),
    (
        "collapse",
        include_str!("../../../app/ui/icons/collapse.svg"),
    ),
    (
        "import-export",
        include_str!("../../../app/ui/icons/import-export.svg"),
    ),
    (
        "mark-read",
        include_str!("../../../app/ui/icons/mark-read.svg"),
    ),
    ("reopen", include_str!("../../../app/ui/icons/reopen.svg")),
    ("timer", include_str!("../../../app/ui/icons/timer.svg")),
    ("notify", include_str!("../../../app/ui/icons/notify.svg")),
    (
        "keyboard",
        include_str!("../../../app/ui/icons/keyboard.svg"),
    ),
    ("link", include_str!("../../../app/ui/icons/link.svg")),
    ("account", include_str!("../../../app/ui/icons/account.svg")),
    ("proxy", include_str!("../../../app/ui/icons/proxy.svg")),
    ("skin", include_str!("../../../app/ui/icons/skin.svg")),
    ("sound", include_str!("../../../app/ui/icons/sound.svg")),
    (
        "settings-basic",
        include_str!("../../../app/ui/icons/settings-basic.svg"),
    ),
    (
        "settings-accounts",
        include_str!("../../../app/ui/icons/settings-accounts.svg"),
    ),
    (
        "settings-look",
        include_str!("../../../app/ui/icons/settings-look.svg"),
    ),
];

/// Elementy SVG, których plik ikony nie może mieć (skrypty, obce treści, odnośniki, animacje).
const FORBIDDEN: &[&str] = &[
    "<script",
    "<foreignobject",
    "<iframe",
    "<image",
    "<use",
    "<a ",
    "<style",
    "<animate",
    "<set",
    "href",
    "javascript:",
    "url(http",
    "<!entity",
    "<!doctype",
];

/// Sprawdza plik SVG ikony: korzeń `<svg>` z kwadratowym `viewBox`, rozmiar, bez elementów
/// i atrybutów zabronionych (`on*`, odnośniki, skrypty, obce treści).
pub fn check_svg(name: &str, src: &str) -> Result<(), String> {
    check_svg_max(name, src, MAX_BUILTIN_BYTES)
}

/// Jak `check_svg`, z własnym limitem rozmiaru (ikony skórek – `MAX_SKIN_SVG`).
pub fn check_svg_max(name: &str, src: &str, max: usize) -> Result<(), String> {
    if src.len() > max {
        return Err(format!("{name}: za duży ({} B)", src.len()));
    }
    let lower = src.to_ascii_lowercase();
    if !lower.trim_start().starts_with("<svg ") || !lower.trim_end().ends_with("</svg>") {
        return Err(format!("{name}: korzeń to nie <svg>"));
    }
    if let Some(bad) = FORBIDDEN.iter().find(|f| lower.contains(*f)) {
        return Err(format!("{name}: niedozwolone „{bad}”"));
    }
    // Atrybuty zdarzeń: spacja, „on” i litery aż do „=”.
    for (at, _) in lower.match_indices(" on") {
        let rest = &lower[at + 3..];
        let word: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphabetic())
            .collect();
        if !word.is_empty() && rest[word.len()..].trim_start().starts_with('=') {
            return Err(format!("{name}: atrybut zdarzenia on{word}"));
        }
    }
    let vb = lower
        .split_once("viewbox=\"")
        .and_then(|(_, r)| r.split_once('"'))
        .map(|(v, _)| v.split_whitespace().collect::<Vec<_>>())
        .ok_or_else(|| format!("{name}: brak viewBox"))?;
    if vb.len() != 4 || vb[0] != "0" || vb[1] != "0" || vb[2] != vb[3] {
        return Err(format!("{name}: viewBox nie jest kwadratem od 0 0"));
    }
    Ok(())
}

/// Zestaw wbudowany gotowy dla okna (plik błędny pomijany – pilnuje tego test).
pub fn builtin() -> &'static Vec<Icon> {
    static B: OnceLock<Vec<Icon>> = OnceLock::new();
    B.get_or_init(|| {
        let icons = &contract::contract().icons;
        BUILTIN
            .iter()
            .filter(|(name, src)| check_svg(name, src).is_ok())
            .filter_map(|(name, src)| {
                let spec = icons.get(*name)?;
                Some(Icon {
                    name: (*name).to_owned(),
                    url: crate::data_uri("image/svg+xml", src.as_bytes()),
                    mask: spec.kind == IconKind::Action,
                })
            })
            .collect()
    })
}

/// Ikony dla okna: zestaw wbudowany, a nazwy podane przez skórkę – z jej plików (obrazek, nie maska).
pub fn for_window(skin: &BTreeMap<String, String>) -> Vec<Icon> {
    builtin()
        .iter()
        .map(|i| match skin.get(&i.name) {
            Some(url) => Icon {
                name: i.name.clone(),
                url: url.clone(),
                mask: false,
            },
            None => i.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_contract_icon_has_a_valid_builtin_file() {
        let icons = &contract::contract().icons;
        assert!(icons.len() >= 50, "{}", icons.len());
        for (name, src) in BUILTIN {
            check_svg(name, src).unwrap();
            assert!(icons.contains_key(*name), "{name} spoza kontraktu");
        }
        for name in icons.keys() {
            assert!(BUILTIN.iter().any(|(n, _)| n == name), "{name}: brak pliku");
        }
        assert_eq!(builtin().len(), icons.len());
        // Stany – obrazek (kolorowe), akcje – maska.
        let get = |n: &str| builtin().iter().find(|i| i.name == n).unwrap();
        assert!(!get("state-available").mask);
        assert!(get("settings").mask);
        assert!(
            get("settings")
                .url
                .starts_with("data:image/svg+xml;base64,")
        );
    }

    #[test]
    fn svg_check_refuses_scripts_links_and_events() {
        let ok = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M0 0h1"/></svg>"#;
        check_svg("ok", ok).unwrap();
        for bad in [
            r#"<svg viewBox="0 0 16 16"><script>alert(1)</script></svg>"#,
            r#"<svg viewBox="0 0 16 16"><foreignObject/></svg>"#,
            r#"<svg viewBox="0 0 16 16"><image href="http://x/y.png"/></svg>"#,
            r##"<svg viewBox="0 0 16 16"><use xlink:href="#a"/></svg>"##,
            r#"<svg viewBox="0 0 16 16" onload="x()"><path/></svg>"#,
            r#"<svg viewBox="0 0 16 16"><path ONCLICK = "x()"/></svg>"#,
            r#"<svg viewBox="0 0 16 16"><style>*{}</style></svg>"#,
            r#"<svg viewBox="0 0 16 8"><path/></svg>"#,
            r#"<svg><path/></svg>"#,
            r#"<div viewBox="0 0 16 16"></div>"#,
        ] {
            assert!(check_svg("zły", bad).is_err(), "{bad}");
        }
        let big = format!(
            r#"<svg viewBox="0 0 16 16">{}</svg>"#,
            "<path d=\"M0 0\"/>".repeat(400)
        );
        assert!(check_svg("duży", &big).is_err());
    }

    #[test]
    fn skin_icons_replace_builtin_as_images() {
        let mut skin = BTreeMap::new();
        skin.insert(
            "settings".to_owned(),
            "data:image/png;base64,AAAA".to_owned(),
        );
        let icons = for_window(&skin);
        let s = icons.iter().find(|i| i.name == "settings").unwrap();
        assert_eq!(s.url, "data:image/png;base64,AAAA");
        assert!(!s.mask);
        assert_eq!(icons.len(), builtin().len());
    }
}
