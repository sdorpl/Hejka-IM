//! Ikony programu: zestaw wbudowany (`app/ui/icons/` – stany własne, akcje Flat Color, MIT, i własne) i ikony
//! skórek (`skin.icon_set`, `skin.icons` – PNG, SVG, GIF). Do okna trafia spis nazwa → adres `data:` i sposób rysowania:
//! kolorowe jako obrazek, jednobarwne (`currentColor` – przyciski ramki) jako maska w kolorze tekstu. Kilka akcji
//! ma też jednobarwny znak (`icons/glyph/`) na kolorowe tło: kółka rozmowy, przyciski akcentu, „Zamknij” ramki.
//! Nazwy – kontrakt skórek (`app/ui/skin-contract.json`, część `icons`).

use hejka_core::tr;
use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

use serde::Serialize;

use crate::contract;

/// Największy plik ikony wbudowanej (SVG).
pub const MAX_BUILTIN_BYTES: usize = 4 * 1024;
/// Największa ikona skórki (PNG).
pub const MAX_SKIN_ICON: usize = 64 * 1024;
/// Największa ikona skórki w SVG (sprawdzana jak wbudowane).
pub const MAX_SKIN_SVG: usize = 16 * 1024;

/// Największy bok ikony GIF w pikselach i najwięcej jej klatek.
pub const MAX_GIF_SIDE: u16 = 64;
pub const MAX_GIF_FRAMES: usize = 100;
/// Najwięcej podkatalogów dodatków w zestawie ikon skórki i ikon w jednym z nich.
pub const MAX_ADDON_DIRS: usize = 32;
pub const MAX_ADDON_ICONS: usize = 64;
/// Bok ikony programu i zasobnika (`app.png`, `tray.png` w zestawie ikon skórki).
pub const SYSTEM_ICON_SIDES: std::ops::RangeInclusive<u32> = 16..=512;

/// Ikona gotowa dla okna.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Icon {
    /// Nazwa z kontraktu (zmienna `--hk-icon-<nazwa>`).
    pub name: String,
    /// Obrazek jako adres `data:`.
    pub url: String,
    /// `true` – maska w kolorze tekstu (ikony jednobarwne); `false` – obrazek w swoich kolorach.
    pub mask: bool,
    /// Jednobarwny znak na kolorowe tło (`--hk-glyph-<nazwa>`, maska); brak – tam też ikona.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glyph: Option<String>,
    /// Duży PNG skórki pomniejszony do [`SMALL_SIDE`] px – dla ekranów o zwykłej gęstości (WebKit przy dużym
    /// pomniejszeniu gubi piksele i ikona jest poszarpana). Brak – wszędzie `url`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub small: Option<String>,
}

/// Bok pomniejszonej ikony; pomniejszane są pliki większe niż półtora takiego boku.
const SMALL_SIDE: u32 = 32;
/// Największy bok PNG, który warto rozkodować (plik do 64 KiB może udawać ogromny obraz).
const MAX_SMALL_SOURCE: u32 = 1024;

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
    ("camera", include_str!("../../../app/ui/icons/camera.svg")),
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
    (
        "language",
        include_str!("../../../app/ui/icons/language.svg"),
    ),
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

/// Jednobarwne znaki akcji stojących na kolorowym tle (Phosphor Duotone, MIT; mikrofon własny).
const GLYPHS: &[(&str, &str)] = &[
    ("call", include_str!("../../../app/ui/icons/glyph/call.svg")),
    (
        "call-video",
        include_str!("../../../app/ui/icons/glyph/call-video.svg"),
    ),
    (
        "call-end",
        include_str!("../../../app/ui/icons/glyph/call-end.svg"),
    ),
    (
        "mic-off",
        include_str!("../../../app/ui/icons/glyph/mic-off.svg"),
    ),
    (
        "microphone",
        include_str!("../../../app/ui/icons/glyph/microphone.svg"),
    ),
    (
        "camera-off",
        include_str!("../../../app/ui/icons/glyph/camera-off.svg"),
    ),
    (
        "sound",
        include_str!("../../../app/ui/icons/glyph/sound.svg"),
    ),
    (
        "close",
        include_str!("../../../app/ui/icons/glyph/close.svg"),
    ),
    (
        "contact-add",
        include_str!("../../../app/ui/icons/glyph/contact-add.svg"),
    ),
    (
        "room-add",
        include_str!("../../../app/ui/icons/glyph/room-add.svg"),
    ),
    (
        "rooms",
        include_str!("../../../app/ui/icons/glyph/rooms.svg"),
    ),
    ("save", include_str!("../../../app/ui/icons/glyph/save.svg")),
    (
        "search",
        include_str!("../../../app/ui/icons/glyph/search.svg"),
    ),
    (
        "avatar",
        include_str!("../../../app/ui/icons/glyph/avatar.svg"),
    ),
    (
        "block",
        include_str!("../../../app/ui/icons/glyph/block.svg"),
    ),
    (
        "group-add",
        include_str!("../../../app/ui/icons/glyph/group-add.svg"),
    ),
    (
        "notify",
        include_str!("../../../app/ui/icons/glyph/notify.svg"),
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

/// Ikony jednobarwne wyglądu systemowego: Phosphor Duotone (MIT), te same pliki co w skórce Różana –
/// zmiana jej katalogu zmienia też wygląd systemowy. Widoki (tam kolorowe) mają tu znaki konta, pokoi i dzwonka.
const MONO: &[(&str, &str)] = &[
    (
        "about",
        include_str!("../../../docs/przyklady/rozana/ikony/about.svg"),
    ),
    (
        "account",
        include_str!("../../../docs/przyklady/rozana/ikony/account.svg"),
    ),
    (
        "account-add",
        include_str!("../../../docs/przyklady/rozana/ikony/account-add.svg"),
    ),
    (
        "addons",
        include_str!("../../../docs/przyklady/rozana/ikony/addons.svg"),
    ),
    (
        "advanced",
        include_str!("../../../docs/przyklady/rozana/ikony/advanced.svg"),
    ),
    (
        "attention",
        include_str!("../../../docs/przyklady/rozana/ikony/attention.svg"),
    ),
    (
        "avatar",
        include_str!("../../../docs/przyklady/rozana/ikony/avatar.svg"),
    ),
    (
        "block",
        include_str!("../../../docs/przyklady/rozana/ikony/block.svg"),
    ),
    (
        "call",
        include_str!("../../../docs/przyklady/rozana/ikony/call.svg"),
    ),
    (
        "call-end",
        include_str!("../../../docs/przyklady/rozana/ikony/call-end.svg"),
    ),
    (
        "call-video",
        include_str!("../../../docs/przyklady/rozana/ikony/call-video.svg"),
    ),
    (
        "camera",
        include_str!("../../../docs/przyklady/rozana/ikony/camera.svg"),
    ),
    (
        "camera-off",
        include_str!("../../../docs/przyklady/rozana/ikony/camera-off.svg"),
    ),
    (
        "close",
        include_str!("../../../docs/przyklady/rozana/ikony/close.svg"),
    ),
    (
        "collapse",
        include_str!("../../../docs/przyklady/rozana/ikony/collapse.svg"),
    ),
    (
        "command",
        include_str!("../../../docs/przyklady/rozana/ikony/command.svg"),
    ),
    (
        "console",
        include_str!("../../../docs/przyklady/rozana/ikony/console.svg"),
    ),
    (
        "contact-add",
        include_str!("../../../docs/przyklady/rozana/ikony/contact-add.svg"),
    ),
    (
        "copy",
        include_str!("../../../docs/przyklady/rozana/ikony/copy.svg"),
    ),
    (
        "delete",
        include_str!("../../../docs/przyklady/rozana/ikony/delete.svg"),
    ),
    (
        "disconnect",
        include_str!("../../../docs/przyklady/rozana/ikony/disconnect.svg"),
    ),
    (
        "down",
        include_str!("../../../docs/przyklady/rozana/ikony/down.svg"),
    ),
    (
        "edit",
        include_str!("../../../docs/przyklady/rozana/ikony/edit.svg"),
    ),
    (
        "emoticons",
        include_str!("../../../docs/przyklady/rozana/ikony/emoticons.svg"),
    ),
    (
        "eraser",
        include_str!("../../../docs/przyklady/rozana/ikony/eraser.svg"),
    ),
    (
        "favorite",
        include_str!("../../../docs/przyklady/rozana/ikony/favorite.svg"),
    ),
    (
        "group-add",
        include_str!("../../../docs/przyklady/rozana/ikony/group-add.svg"),
    ),
    (
        "help",
        include_str!("../../../docs/przyklady/rozana/ikony/help.svg"),
    ),
    (
        "history",
        include_str!("../../../docs/przyklady/rozana/ikony/history.svg"),
    ),
    (
        "import-export",
        include_str!("../../../docs/przyklady/rozana/ikony/import-export.svg"),
    ),
    (
        "keyboard",
        include_str!("../../../docs/przyklady/rozana/ikony/keyboard.svg"),
    ),
    (
        "language",
        include_str!("../../../docs/przyklady/rozana/ikony/language.svg"),
    ),
    (
        "link",
        include_str!("../../../docs/przyklady/rozana/ikony/link.svg"),
    ),
    (
        "mark-read",
        include_str!("../../../docs/przyklady/rozana/ikony/mark-read.svg"),
    ),
    (
        "message",
        include_str!("../../../docs/przyklady/rozana/ikony/message.svg"),
    ),
    (
        "mic-off",
        include_str!("../../../docs/przyklady/rozana/ikony/mic-off.svg"),
    ),
    (
        "microphone",
        include_str!("../../../docs/przyklady/rozana/ikony/microphone.svg"),
    ),
    (
        "notice-error",
        include_str!("../../../docs/przyklady/rozana/ikony/notice-error.svg"),
    ),
    (
        "notice-info",
        include_str!("../../../docs/przyklady/rozana/ikony/notice-info.svg"),
    ),
    (
        "notice-ok",
        include_str!("../../../docs/przyklady/rozana/ikony/notice-ok.svg"),
    ),
    (
        "notice-secure",
        include_str!("../../../docs/przyklady/rozana/ikony/notice-secure.svg"),
    ),
    (
        "notice-wait",
        include_str!("../../../docs/przyklady/rozana/ikony/notice-wait.svg"),
    ),
    (
        "notice-warning",
        include_str!("../../../docs/przyklady/rozana/ikony/notice-warning.svg"),
    ),
    (
        "notify",
        include_str!("../../../docs/przyklady/rozana/ikony/notify.svg"),
    ),
    (
        "open",
        include_str!("../../../docs/przyklady/rozana/ikony/open.svg"),
    ),
    (
        "privacy",
        include_str!("../../../docs/przyklady/rozana/ikony/privacy.svg"),
    ),
    (
        "proxy",
        include_str!("../../../docs/przyklady/rozana/ikony/proxy.svg"),
    ),
    (
        "quit",
        include_str!("../../../docs/przyklady/rozana/ikony/quit.svg"),
    ),
    (
        "refresh",
        include_str!("../../../docs/przyklady/rozana/ikony/refresh.svg"),
    ),
    (
        "reopen",
        include_str!("../../../docs/przyklady/rozana/ikony/reopen.svg"),
    ),
    (
        "room-add",
        include_str!("../../../docs/przyklady/rozana/ikony/room-add.svg"),
    ),
    (
        "room-list",
        include_str!("../../../docs/przyklady/rozana/ikony/room-list.svg"),
    ),
    (
        "rooms",
        include_str!("../../../docs/przyklady/rozana/ikony/rooms.svg"),
    ),
    (
        "save",
        include_str!("../../../docs/przyklady/rozana/ikony/save.svg"),
    ),
    (
        "search",
        include_str!("../../../docs/przyklady/rozana/ikony/search.svg"),
    ),
    (
        "services",
        include_str!("../../../docs/przyklady/rozana/ikony/services.svg"),
    ),
    (
        "settings",
        include_str!("../../../docs/przyklady/rozana/ikony/settings.svg"),
    ),
    (
        "settings-accounts",
        include_str!("../../../docs/przyklady/rozana/ikony/settings-accounts.svg"),
    ),
    (
        "settings-basic",
        include_str!("../../../docs/przyklady/rozana/ikony/settings-basic.svg"),
    ),
    (
        "settings-look",
        include_str!("../../../docs/przyklady/rozana/ikony/settings-look.svg"),
    ),
    (
        "skin",
        include_str!("../../../docs/przyklady/rozana/ikony/skin.svg"),
    ),
    (
        "sort",
        include_str!("../../../docs/przyklady/rozana/ikony/sort.svg"),
    ),
    (
        "sound",
        include_str!("../../../docs/przyklady/rozana/ikony/sound.svg"),
    ),
    (
        "system-look",
        include_str!("../../../docs/przyklady/rozana/ikony/system-look.svg"),
    ),
    (
        "tab-list",
        include_str!("../../../docs/przyklady/rozana/ikony/tab-list.svg"),
    ),
    (
        "timer",
        include_str!("../../../docs/przyklady/rozana/ikony/timer.svg"),
    ),
    (
        "transfers",
        include_str!("../../../docs/przyklady/rozana/ikony/transfers.svg"),
    ),
    (
        "transport",
        include_str!("../../../docs/przyklady/rozana/ikony/transport.svg"),
    ),
    (
        "typing-active",
        include_str!("../../../docs/przyklady/rozana/ikony/typing-active.svg"),
    ),
    (
        "typing-composing",
        include_str!("../../../docs/przyklady/rozana/ikony/typing-composing.svg"),
    ),
    (
        "typing-gone",
        include_str!("../../../docs/przyklady/rozana/ikony/typing-gone.svg"),
    ),
    (
        "typing-inactive",
        include_str!("../../../docs/przyklady/rozana/ikony/typing-inactive.svg"),
    ),
    (
        "typing-paused",
        include_str!("../../../docs/przyklady/rozana/ikony/typing-paused.svg"),
    ),
    (
        "up",
        include_str!("../../../docs/przyklady/rozana/ikony/up.svg"),
    ),
    (
        "vcard",
        include_str!("../../../docs/przyklady/rozana/ikony/vcard.svg"),
    ),
    (
        "view-contacts",
        include_str!("../../../docs/przyklady/rozana/ikony/account.svg"),
    ),
    (
        "view-notifications",
        include_str!("../../../docs/przyklady/rozana/ikony/notify.svg"),
    ),
    (
        "view-rooms",
        include_str!("../../../docs/przyklady/rozana/ikony/rooms.svg"),
    ),
];

/// Sprawdza plik SVG ikony: korzeń `<svg>` z kwadratowym `viewBox`, rozmiar, bez elementów
/// i atrybutów zabronionych (`on*`, odnośniki, skrypty, obce treści).
pub fn check_svg(name: &str, src: &str) -> Result<(), String> {
    check_svg_max(name, src, MAX_BUILTIN_BYTES)
}

/// Jak `check_svg`, z własnym limitem rozmiaru (ikony skórek – `MAX_SKIN_SVG`).
pub fn check_svg_max(name: &str, src: &str, max: usize) -> Result<(), String> {
    if src.len() > max {
        return Err(tr!(
            "{name}: za duży ({size} B)",
            name = name,
            size = src.len()
        ));
    }
    let lower = src.to_ascii_lowercase();
    if !lower.trim_start().starts_with("<svg ") || !lower.trim_end().ends_with("</svg>") {
        return Err(tr!("{name}: korzeń to nie <svg>", name = name));
    }
    if let Some(bad) = FORBIDDEN.iter().find(|f| lower.contains(*f)) {
        return Err(tr!(
            "{name}: niedozwolone „{fragment}”",
            name = name,
            fragment = bad
        ));
    }
    // Atrybuty zdarzeń: spacja, „on” i litery aż do „=”.
    for (at, _) in lower.match_indices(" on") {
        let rest = &lower[at + 3..];
        let word: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphabetic())
            .collect();
        if !word.is_empty() && rest[word.len()..].trim_start().starts_with('=') {
            return Err(tr!(
                "{name}: atrybut zdarzenia on{word}",
                name = name,
                word = word
            ));
        }
    }
    let vb = lower
        .split_once("viewbox=\"")
        .and_then(|(_, r)| r.split_once('"'))
        .map(|(v, _)| v.split_whitespace().collect::<Vec<_>>())
        .ok_or_else(|| tr!("{name}: brak viewBox", name = name))?;
    if vb.len() != 4 || vb[0] != "0" || vb[1] != "0" || vb[2] != vb[3] {
        return Err(tr!(
            "{name}: viewBox nie jest kwadratem od 0 0",
            name = name
        ));
    }
    Ok(())
}

/// Obrazek ikony skórki po sprawdzeniu.
#[derive(Debug)]
pub(crate) struct SkinIcon {
    pub mime: &'static str,
    /// GIF: pierwsza klatka jako PNG – pokazywana przy wyłączonych animacjach.
    pub still: Option<Vec<u8>>,
}

/// Rodzaj ikony skórki rozpoznany po zawartości (PNG, GIF, SVG) i sprawdzony.
/// Ikona dodatku (`addon`) ma w SVG reguły jego paczki – szablon ikon zapisany z programu da się zainstalować.
pub(crate) fn check_skin_icon(path: &str, data: &[u8], addon: bool) -> Result<SkinIcon, String> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Ok(SkinIcon {
            mime: "image/png",
            still: None,
        });
    }
    if data.starts_with(b"GIF8") {
        return Ok(SkinIcon {
            mime: "image/gif",
            still: Some(check_gif(path, data)?),
        });
    }
    let text = std::str::from_utf8(data)
        .ok()
        .map(|t| t.strip_prefix('\u{feff}').unwrap_or(t))
        .filter(|t| t.trim_start().starts_with("<svg") || (addon && t.contains("<svg")))
        .ok_or_else(|| tr!("{path} nie jest obrazkiem PNG, SVG ani GIF", path = path))?;
    if !addon {
        check_svg_max(path, text, MAX_SKIN_SVG)?;
    } else if !crate::plugin::is_safe_svg(text) {
        return Err(tr!(
            "{path}: SVG ze skryptem albo odwołaniem do innych plików",
            path = path
        ));
    }
    Ok(SkinIcon {
        mime: "image/svg+xml",
        still: None,
    })
}

/// Sprawdza GIF (wszystkie klatki dają się odczytać, rozmiar i liczba w granicach); wynik – pierwsza klatka
/// na całym polu obrazka jako PNG.
fn check_gif(path: &str, data: &[u8]) -> Result<Vec<u8>, String> {
    let bad =
        |e: &dyn std::fmt::Display| tr!("{path}: uszkodzony GIF ({error})", path = path, error = e);
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    options.check_frame_consistency(true);
    // Pełna klatka to najwyżej 64×64×4 bajty.
    options.set_memory_limit(gif::MemoryLimit::Bytes(
        std::num::NonZeroU64::new(1024 * 1024).expect("stała większa od zera"),
    ));
    let mut decoder = options.read_info(data).map_err(|e| bad(&e))?;
    let (w, h) = (decoder.width(), decoder.height());
    if w == 0 || h == 0 || w > MAX_GIF_SIDE || h > MAX_GIF_SIDE {
        return Err(tr!(
            "{path}: GIF {width}×{height} – najwięcej {max}×{max} pikseli",
            path = path,
            width = w,
            height = h,
            max = MAX_GIF_SIDE
        ));
    }
    let mut first = None;
    let mut frames = 0;
    while let Some(frame) = decoder.read_next_frame().map_err(|e| bad(&e))? {
        frames += 1;
        if frames > MAX_GIF_FRAMES {
            return Err(tr!(
                "{path}: GIF ma ponad {max} klatek",
                path = path,
                max = MAX_GIF_FRAMES
            ));
        }
        if first.is_none() {
            let (w, fw) = (usize::from(w), usize::from(frame.width));
            let (left, top) = (usize::from(frame.left), usize::from(frame.top));
            let mut canvas = vec![0u8; w * usize::from(h) * 4];
            for (y, row) in frame.buffer.chunks_exact(fw.max(1) * 4).enumerate() {
                let at = ((top + y) * w + left) * 4;
                canvas
                    .get_mut(at..at + row.len())
                    .ok_or_else(|| bad(&tr!("klatka poza obrazkiem")))?
                    .copy_from_slice(row);
            }
            first = Some(canvas);
        }
    }
    let first = first.ok_or_else(|| bad(&&tr!("brak klatek")))?;
    encode_png(&first, u32::from(w), u32::from(h)).map_err(|e| bad(&e))
}

fn encode_png(rgba: &[u8], w: u32, h: u32) -> Result<Vec<u8>, png::EncodingError> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header()?;
    writer.write_image_data(rgba)?;
    writer.finish()?;
    Ok(out)
}

/// Sprawdza ikonę programu albo zasobnika: kwadratowy PNG (bok [`SYSTEM_ICON_SIDES`]), który daje się odczytać.
pub(crate) fn check_system_icon(path: &str, data: &[u8]) -> Result<(), String> {
    let bad = |e: &dyn std::fmt::Display| {
        tr!(
            "{path}: to nie jest poprawny PNG ({error})",
            path = path,
            error = e
        )
    };
    let limits = png::Limits {
        bytes: 4 * 1024 * 1024,
    };
    let mut reader = png::Decoder::new_with_limits(std::io::Cursor::new(data), limits)
        .read_info()
        .map_err(|e| bad(&e))?;
    let (w, h) = reader.info().size();
    if w != h || !SYSTEM_ICON_SIDES.contains(&w) {
        return Err(tr!(
            "{path}: ikona programu to kwadrat o boku od {min} do {max} pikseli (jest {width}×{height})",
            path = path,
            min = SYSTEM_ICON_SIDES.start(),
            max = SYSTEM_ICON_SIDES.end(),
            width = w,
            height = h
        ));
    }
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| bad(&tr!("za duży obrazek")))?;
    reader.next_frame(&mut vec![0; size]).map_err(|e| bad(&e))?;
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
                icons.get(*name)?;
                let glyph = GLYPHS
                    .iter()
                    .find(|(n, g)| n == name && check_svg(n, g).is_ok());
                Some(Icon {
                    name: (*name).to_owned(),
                    url: crate::data_uri("image/svg+xml", src.as_bytes()),
                    mask: is_mono(src),
                    glyph: glyph.map(|(_, g)| crate::data_uri("image/svg+xml", g.as_bytes())),
                    small: None,
                })
            })
            .collect()
    })
}

/// Zestaw jednobarwny (nazwa → adres `data:`) dla wyglądu systemowego – jak ikony skórki, do [`for_window`].
/// Stany i przyciski ramki zostają wbudowane.
pub fn mono() -> &'static BTreeMap<String, String> {
    static M: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    M.get_or_init(|| {
        MONO.iter()
            .map(|(name, src)| {
                let url = crate::data_uri("image/svg+xml", src.as_bytes());
                ((*name).to_owned(), url)
            })
            .collect()
    })
}

/// Plik jednobarwny: każdy podany kolor to `currentColor` (albo `none`) – rysowany jako maska w kolorze tekstu.
fn is_mono(src: &str) -> bool {
    src.contains("currentColor")
        && !src.contains("style=")
        && ["fill=\"", "stroke=\"", "stop-color=\""]
            .iter()
            .all(|attr| {
                src.split(attr)
                    .skip(1)
                    .all(|rest| rest.starts_with("currentColor\"") || rest.starts_with("none\""))
            })
}

/// Ikona skórki (adres `data:`) to jednobarwny SVG.
fn is_mono_uri(url: &str) -> bool {
    use base64::Engine;
    url.strip_prefix("data:image/svg+xml;base64,")
        .and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok())
        .and_then(|b| String::from_utf8(b).ok())
        .is_some_and(|s| is_mono(&s))
}

/// Ikona PNG (adres `data:`) pomniejszona do [`SMALL_SIDE`]; `None` – nie PNG, mała albo nie do odczytania.
fn small(url: &str) -> Option<String> {
    use base64::Engine;
    use image::{ImageFormat, ImageReader, Limits, Rgba32FImage, imageops};
    let data = base64::engine::general_purpose::STANDARD
        .decode(url.strip_prefix("data:image/png;base64,")?)
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SMALL_SOURCE);
    limits.max_image_height = Some(MAX_SMALL_SOURCE);
    let mut reader = ImageReader::with_format(std::io::Cursor::new(data), ImageFormat::Png);
    reader.limits(limits);
    let mut src: Rgba32FImage = reader.decode().ok()?.into_rgba32f();
    let (w, h) = src.dimensions();
    let side = w.max(h);
    if side <= SMALL_SIDE * 3 / 2 {
        return None;
    }
    // Barwy pomnożone przez krycie – inaczej przezroczyste piksele przyciemniają brzegi.
    for p in src.pixels_mut() {
        let a = p[3];
        p.0 = [p[0] * a, p[1] * a, p[2] * a, a];
    }
    let scaled = |v: u32| (v * SMALL_SIDE / side).max(1);
    let (sw, sh) = (scaled(w), scaled(h));
    let out = imageops::resize(&src, sw, sh, imageops::FilterType::CatmullRom);
    let rgba: Vec<u8> = out
        .pixels()
        .flat_map(|p| {
            let a = p[3].clamp(0.0, 1.0);
            let c = |v: f32| if a > 0.0 { v / a } else { 0.0 };
            [c(p[0]), c(p[1]), c(p[2]), a].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
        })
        .collect();
    let png = encode_png(&rgba, sw, sh).ok()?;
    Some(crate::data_uri("image/png", &png))
}

/// Pomniejszone ikony ostatnio użytej skórki (adres → wynik), żeby nie liczyć ich przy każdym oknie.
fn small_cached(skin: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    type Cache = (BTreeMap<String, String>, BTreeMap<String, String>);
    static LAST: Mutex<Option<Cache>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((icons, done)) = &*last
        && icons == skin
    {
        return done.clone();
    }
    let done: BTreeMap<_, _> = skin
        .iter()
        .filter_map(|(name, url)| Some((name.clone(), small(url)?)))
        .collect();
    *last = Some((skin.clone(), done.clone()));
    done
}

/// Ikony dla okna: zestaw wbudowany, a nazwy podane przez skórkę – z jej plików (obrazek, a jednobarwny SVG –
/// od 0.9.34 – maska jak wbudowane).
pub fn for_window(skin: &BTreeMap<String, String>) -> Vec<Icon> {
    let mut small = small_cached(skin);
    builtin()
        .iter()
        .map(|i| match skin.get(&i.name) {
            Some(url) => Icon {
                name: i.name.clone(),
                url: url.clone(),
                mask: is_mono_uri(url),
                glyph: None,
                small: small.remove(&i.name),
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
        for (name, src) in GLYPHS {
            check_svg(name, src).unwrap();
            assert!(
                src.contains("currentColor"),
                "{name}: znak nie jest jednobarwny"
            );
            assert!(icons.contains_key(*name), "{name} spoza kontraktu");
        }
        // Stany i akcje – obrazek (kolorowe), przyciski ramki – maska.
        let get = |n: &str| builtin().iter().find(|i| i.name == n).unwrap();
        assert!(!get("state-available").mask);
        assert!(!get("settings").mask && get("settings").glyph.is_none());
        assert!(get("frame-minimize").mask);
        assert!(!get("close").mask && get("close").glyph.is_some());
        assert!(
            get("settings")
                .url
                .starts_with("data:image/svg+xml;base64,")
        );
    }

    #[test]
    fn mono_set_covers_the_contract_without_colors() {
        let icons = for_window(mono());
        for (name, src) in MONO {
            check_svg_max(name, src, MAX_SKIN_SVG).unwrap();
            assert!(
                icons.iter().any(|i| i.name == *name),
                "{name} spoza kontraktu"
            );
        }
        for i in icons.iter().filter(|i| !i.name.starts_with("state-")) {
            assert!(i.mask, "{}: ikona nie jest jednobarwna", i.name);
        }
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
    fn big_png_icons_get_a_small_version() {
        let icon = |side: u32, px: [u8; 4]| {
            let mut data = px.repeat((side * side) as usize);
            // Lewa połowa przezroczysta, z czarnym kolorem pod spodem.
            for (i, p) in data.chunks_exact_mut(4).enumerate() {
                if (i as u32 % side) < side / 2 {
                    p.copy_from_slice(&[0, 0, 0, 0]);
                }
            }
            crate::data_uri("image/png", &encode_png(&data, side, side).unwrap())
        };
        let mut skin = BTreeMap::new();
        skin.insert("settings".to_owned(), icon(96, [200, 40, 40, 255]));
        skin.insert("history".to_owned(), icon(32, [200, 40, 40, 255]));
        skin.insert("search".to_owned(), icon(1500, [200, 40, 40, 255]));
        let icons = for_window(&skin);
        let small = |name: &str| icons.iter().find(|i| i.name == name).unwrap().small.clone();
        assert!(small("history").is_none());
        assert!(small("search").is_none());
        assert!(small("call").is_none());
        let url = small("settings").unwrap();
        let data = base64::Engine::decode(
            &base64::engine::general_purpose::STANDARD,
            url.strip_prefix("data:image/png;base64,").unwrap(),
        )
        .unwrap();
        let im = image::load_from_memory(&data).unwrap().into_rgba8();
        assert_eq!(im.dimensions(), (32, 32));
        // Brzeg przy przezroczystej części ma pełny kolor, bez ciemnej obwódki.
        for p in im.pixels().filter(|p| p[3] > 8) {
            assert!((198..=202).contains(&p[0]), "{p:?}");
        }
        assert_eq!(for_window(&skin), icons);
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
        assert!(s.glyph.is_none());
        assert!(!s.mask);
        assert_eq!(icons.len(), builtin().len());
        // Jednobarwny SVG skórki – maska w kolorze tekstu; z innym kolorem – obrazek.
        for (src, mask) in [
            (
                r#"<svg viewBox="0 0 8 8" fill="currentColor"><path/></svg>"#,
                true,
            ),
            (
                r##"<svg viewBox="0 0 8 8" fill="currentColor"><path fill="#f00"/></svg>"##,
                false,
            ),
            (r#"<svg viewBox="0 0 8 8"><path/></svg>"#, false),
        ] {
            let url = crate::data_uri("image/svg+xml", src.as_bytes());
            let icons = for_window(&BTreeMap::from([("settings".to_owned(), url)]));
            let s = icons.iter().find(|i| i.name == "settings").unwrap();
            assert_eq!(s.mask, mask, "{src}");
        }
    }
}
