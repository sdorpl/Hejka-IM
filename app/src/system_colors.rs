//! Barwy systemu dla wyglądu systemowego: kolor akcentu, a na Linuksie i Androidzie także tła i ramki.
//!
//! Silniki okien ich nie podają: WebKitGTK ma stałe barwy zamiast motywu GTK, a słowo CSS `AccentColor` jest
//! w nim i w Chromium stałe albo wyłączone. Źródła: Linux – portal pulpitu (`accent-color`) i nazwane kolory
//! motywu GTK, Windows – paleta akcentu z rejestru użytkownika, Android 12+ – kolory dynamiczne (Material You).
//! Odczyt idzie w tle, okna dostają ostatni wynik w `skin_style`; zmiana – zdarzenie `skin-changed`.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Manager};

type Rgb = [u8; 3];

/// Barwy jednego motywu (jasnego albo ciemnego). `None` – system nie podał, okno bierze kolor z arkusza.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Palette {
    /// Kolor akcentu – wypełnienia (zaznaczenie, przełączniki, przyciski).
    pub accent: Option<String>,
    /// Tekst na akcencie.
    pub accent_fg: Option<String>,
    /// Akcent czytelny jako tekst na tle okna (kontrast co najmniej 4,5).
    pub accent_text: Option<String>,
    /// Tło list i treści.
    pub bg: Option<String>,
    /// Tło pasków i ramek okna.
    pub bar: Option<String>,
    pub fg: Option<String>,
    pub border: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct SystemColors {
    pub light: Palette,
    pub dark: Palette,
    /// Motyw, do którego należą tła (`light` / `dark`), gdy system podaje tylko bieżące (GTK) – okno rysuje
    /// w nim także kontrolki. `None` – okno wybiera paletę samo.
    pub scheme: Option<&'static str>,
}

/// Barwy źródłowe przed wyliczeniem pozostałych.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Raw {
    accent: Option<Rgb>,
    bg: Option<Rgb>,
    bar: Option<Rgb>,
    fg: Option<Rgb>,
    border: Option<Rgb>,
}

const WHITE: Rgb = [255; 3];
const BLACK: Rgb = [0; 3];
/// Tła, wobec których liczy się kontrast, gdy system ich nie podaje (mniej więcej `Canvas` obu motywów).
const DARK_BG: Rgb = [30; 3];
/// Najmniejszy kontrast tekstu (WCAG AA).
const TEXT_CONTRAST: f64 = 4.5;

fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// Jasność względna (WCAG 2).
fn luminance(c: Rgb) -> f64 {
    let f = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
}

fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    std::array::from_fn(|i| {
        (f64::from(a[i]) * (1.0 - t) + f64::from(b[i]) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    })
}

/// `c` przesunięty ku bieli albo czerni tylko tyle, żeby był czytelny na `bg`.
fn readable(c: Rgb, bg: Rgb) -> Rgb {
    let to = if contrast(WHITE, bg) >= contrast(BLACK, bg) {
        WHITE
    } else {
        BLACK
    };
    (0..=20)
        .map(|i| mix(c, to, f64::from(i) / 20.0))
        .find(|c| contrast(*c, bg) >= TEXT_CONTRAST)
        .unwrap_or(to)
}

fn palette(raw: Raw, dark: bool) -> Palette {
    // Tekst nieczytelny na tle (uszkodzony motyw) – bez teł systemu, zostają barwy arkusza.
    let raw = match (raw.bg, raw.fg) {
        (Some(bg), Some(fg)) if contrast(bg, fg) >= TEXT_CONTRAST => raw,
        _ => Raw {
            accent: raw.accent,
            ..Raw::default()
        },
    };
    let bg = raw.bg.unwrap_or(if dark { DARK_BG } else { WHITE });
    let on = |c| {
        if contrast(WHITE, c) >= 3.0 {
            WHITE
        } else {
            BLACK
        }
    };
    Palette {
        accent: raw.accent.map(hex),
        accent_fg: raw.accent.map(|c| hex(on(c))),
        accent_text: raw.accent.map(|c| hex(readable(c, bg))),
        bg: raw.bg.map(hex),
        bar: raw.bar.map(hex),
        fg: raw.fg.map(hex),
        border: raw.border.map(hex),
    }
}

/// Akcent portalu: trzy liczby 0–1; inne wartości znaczą „nie ustawiono”.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn portal_accent(c: (f64, f64, f64)) -> Option<Rgb> {
    let f = |v: f64| (0.0..=1.0).contains(&v).then(|| (v * 255.0).round() as u8);
    Some([f(c.0)?, f(c.1)?, f(c.2)?])
}

/// `AccentPalette` Windows: osiem barw RGBA – trzy jaśniejsze, akcent, trzy ciemniejsze i dodatkowa. Jak w WinUI
/// jasny motyw bierze pierwszą ciemniejszą, a ciemny – drugą jaśniejszą.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn windows_accents(data: &[u8]) -> Option<(Rgb, Rgb)> {
    let at = |i: usize| data.get(i * 4..i * 4 + 3)?.try_into().ok();
    (data.len() == 32).then_some(())?;
    Some((at(4)?, at(1)?))
}

/// Kolor `#rrggbb` z Kotlina.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn parse_hex(s: &str) -> Option<Rgb> {
    let s = s
        .strip_prefix('#')
        .filter(|s| s.len() == 6 && s.is_ascii())?;
    let at = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok();
    Some([at(0)?, at(2)?, at(4)?])
}

/// Barwy obu motywów, gdy system podaje tło tylko bieżącego.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn from_current(raw: Raw) -> SystemColors {
    let dark = raw.bg.is_some_and(|c| luminance(c) < 0.18);
    let p = palette(raw, dark);
    if p.bg.is_none() {
        return SystemColors {
            light: palette(raw, false),
            dark: palette(raw, true),
            scheme: None,
        };
    }
    SystemColors {
        light: p.clone(),
        dark: p,
        scheme: Some(if dark { "dark" } else { "light" }),
    }
}

#[cfg(target_os = "linux")]
mod source {
    use super::*;
    use gtk::prelude::*;
    use gtk::{gio, glib};

    /// Akcent z portalu pulpitu (KDE Plasma, GNOME 47+). Wątek w tle – czeka na D-Bus.
    fn accent() -> Option<Rgb> {
        let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
        let reply = bus
            .call_sync(
                Some("org.freedesktop.portal.Desktop"),
                "/org/freedesktop/portal/desktop",
                "org.freedesktop.portal.Settings",
                "Read",
                Some(&("org.freedesktop.appearance", "accent-color").to_variant()),
                None,
                gio::DBusCallFlags::NONE,
                2000,
                gio::Cancellable::NONE,
            )
            .ok()?;
        // Odpowiedź `(v)`; starsze portale pakują wartość dwa razy.
        let mut v: glib::Variant = reply.try_child_value(0)?;
        while v.is_type(glib::VariantTy::VARIANT) {
            v = v.try_child_value(0)?;
        }
        portal_accent(v.get::<(f64, f64, f64)>()?)
    }

    /// Nazwane kolory motywu GTK (Breeze – barwy schematu KDE). Wątek główny.
    fn gtk_colors() -> Raw {
        if !gtk::is_initialized_main_thread() {
            return Raw::default();
        }
        let ctx = gtk::StyleContext::new();
        let get = |name: &str| {
            let c = ctx.lookup_color(name)?;
            (c.alpha() > 0.99).then(|| {
                [c.red(), c.green(), c.blue()].map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8)
            })
        };
        Raw {
            accent: get("theme_selected_bg_color"),
            bg: get("theme_base_color"),
            bar: get("theme_bg_color"),
            fg: get("theme_text_color"),
            border: get("borders"),
        }
    }

    pub fn read(app: &AppHandle, done: impl FnOnce(SystemColors) + Send + 'static) {
        let app2 = app.clone();
        std::thread::spawn(move || {
            let accent = accent();
            let _ = app2.run_on_main_thread(move || {
                let mut raw = gtk_colors();
                raw.accent = accent.or(raw.accent);
                done(from_current(raw));
            });
        });
    }
}

#[cfg(target_os = "windows")]
mod source {
    use super::*;

    pub fn read(_app: &AppHandle, done: impl FnOnce(SystemColors) + Send + 'static) {
        std::thread::spawn(move || {
            let data = windows_registry::CURRENT_USER
                .open(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent")
                .and_then(|k| k.get_value("AccentPalette"));
            let accents = data.ok().and_then(|v| windows_accents(&v));
            let one = |accent, dark| {
                palette(
                    Raw {
                        accent,
                        ..Raw::default()
                    },
                    dark,
                )
            };
            done(SystemColors {
                light: one(accents.map(|a| a.0), false),
                dark: one(accents.map(|a| a.1), true),
                scheme: None,
            });
        });
    }
}

#[cfg(target_os = "android")]
mod source {
    use super::*;

    pub fn read(app: &AppHandle, done: impl FnOnce(SystemColors) + Send + 'static) {
        let app = app.clone();
        std::thread::spawn(move || {
            let c = crate::platform::android::system_colors(&app).unwrap_or_default();
            let set = |prefix: &str| {
                let get = |k: &str| parse_hex(c.get(&format!("{prefix}_{k}"))?);
                Raw {
                    accent: get("accent"),
                    bg: get("bg"),
                    bar: get("bar"),
                    fg: get("fg"),
                    border: get("border"),
                }
            };
            done(SystemColors {
                light: palette(set("light"), false),
                dark: palette(set("dark"), true),
                scheme: None,
            });
        });
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "android")))]
mod source {
    use super::*;

    pub fn read(_app: &AppHandle, _done: impl FnOnce(SystemColors) + Send + 'static) {}
}

#[derive(Default)]
pub struct State {
    now: Mutex<SystemColors>,
    /// Ostatni odczyt – okna proszą o niego przy każdym uaktywnieniu.
    asked: Mutex<Option<Instant>>,
}

const MIN_INTERVAL: Duration = Duration::from_secs(1);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Ostatnio odczytane barwy (puste – jeszcze nie ma albo system ich nie podaje).
pub fn current(app: &AppHandle) -> SystemColors {
    lock(&app.state::<State>().now).clone()
}

/// Odczyt w tle; okna dowiadują się tylko o zmianie.
pub fn refresh(app: &AppHandle) {
    {
        let state = app.state::<State>();
        let mut asked = lock(&state.asked);
        if asked.is_some_and(|t| t.elapsed() < MIN_INTERVAL) {
            return;
        }
        *asked = Some(Instant::now());
    }
    let handle = app.clone();
    source::read(app, move |new| {
        let changed = {
            let state = handle.state::<State>();
            let mut now = lock(&state.now);
            let changed = *now != new;
            *now = new;
            changed
        };
        if changed {
            crate::addons::skin_changed(&handle);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accent_text_is_readable_and_keeps_good_colors() {
        // Żółty na białym – przyciemniony, na ciemnym bez zmian; zielony KDE na ciemnym tle Breeze.
        let yellow = [255, 214, 0];
        assert!(contrast(readable(yellow, WHITE), WHITE) >= TEXT_CONTRAST);
        assert_eq!(readable(yellow, DARK_BG), yellow);
        for bg in [WHITE, BLACK, DARK_BG, [128; 3], [20, 22, 24]] {
            for c in [yellow, [48, 155, 33], WHITE, BLACK] {
                assert!(
                    contrast(readable(c, bg), bg) >= TEXT_CONTRAST,
                    "{c:?} {bg:?}"
                );
            }
        }
    }

    #[test]
    fn colors_outside_the_range_mean_unset() {
        assert_eq!(
            portal_accent((0.188235, 0.607843, 0.129412)),
            Some([48, 155, 33])
        );
        assert_eq!(portal_accent((-1.0, 0.0, 0.0)), None);
        assert_eq!(portal_accent((f64::NAN, 0.0, 0.0)), None);
        assert_eq!(parse_hex("#30a0ff"), Some([48, 160, 255]));
        for bad in ["", "#fff", "30a0ff", "#30a0fg", "#żółty", "#30a0ff00"] {
            assert_eq!(parse_hex(bad), None, "{bad}");
        }
        let data: Vec<u8> = (0..32).collect();
        assert_eq!(windows_accents(&data), Some(([16, 17, 18], [4, 5, 6])));
        assert_eq!(windows_accents(&data[..31]), None);
    }

    #[test]
    fn theme_colors_choose_the_scheme() {
        let breeze = Raw {
            accent: Some([48, 155, 33]),
            bg: Some([20, 22, 24]),
            bar: Some([32, 35, 38]),
            fg: Some([252, 252, 252]),
            border: Some([76, 78, 81]),
        };
        let c = from_current(breeze);
        assert_eq!(c.scheme, Some("dark"));
        assert_eq!(c.dark.bg.as_deref(), Some("#141618"));
        assert_eq!(c.dark.accent.as_deref(), Some("#309b21"));
        // Motyw z tekstem w kolorze tła – sam akcent, tła z arkusza.
        let broken = from_current(Raw {
            fg: breeze.bg,
            ..breeze
        });
        assert_eq!((broken.scheme, broken.light.bg), (None, None));
        assert!(broken.light.accent.is_some());
        assert_eq!(from_current(Raw::default()), SystemColors::default());
    }
}
