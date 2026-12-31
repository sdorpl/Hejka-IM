//! Różnice okien między systemami stacjonarnymi (Linux, Windows) a Androidem.
//!
//! Na komputerze każde okno programu (rozmowa, ustawienia, usługi) jest osobnym oknem Tauri. Na Androidzie
//! Tauri 2 ma jedną aktywność z jednym WebView – okna są **widokami** w oknie głównym: ramkami `<iframe>`
//! na stosie (`main.js`, „Widoki”), z paskiem tytułu i Wstecz. Rdzeń otwiera, szuka i zamyka okna tylko
//! przez ten moduł, a zdarzenia do okien wysyła przez [`emit_to`] – na Androidzie trafiają do okna
//! głównego, w którym słuchają ramki widoków. Na podstawie AQQ-RS (`app/src/platform.rs`), MIT.

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewWindow};

use hejka_core::settings::{AppearanceSettings, Fluent};

use crate::model::ConnState;
use crate::net::lock;

/// Tryb telefonu na komputerze – tylko do testu okna (`tools/screenshots.sh`, scenariusz `telefon`):
/// `HEJKA_TEST_PHONE=1` działa wyłącznie razem z osobnym katalogiem danych (`HEJKA_DATA_DIR`), więc
/// zwykłe uruchomienie programu go nie włączy. Okna dostają wtedy znacznik [`TEST_PHONE_SCRIPT`]
/// (`common.js` – klasa `mobile` jak na Androidzie), okno główne jest wąskie, a styl okna – Kompaktowy.
pub const TEST_PHONE_ENV: &str = "HEJKA_TEST_PHONE";

/// Skrypt okna w trybie telefonu na komputerze (przed skryptami strony).
#[cfg_attr(mobile, allow(dead_code))]
pub const TEST_PHONE_SCRIPT: &str = "window.__HEJKA_TEST_PHONE__ = true;";

/// Rozmiar okna głównego w trybie telefonu na komputerze (px logiczne).
#[cfg_attr(mobile, allow(dead_code))]
pub const TEST_PHONE_SIZE: (f64, f64) = (360.0, 680.0);

/// Czy zmienne środowiska włączają tryb telefonu na komputerze (dokładnie „1” i niepusty katalog danych).
fn test_phone_from(phone: Option<&std::ffi::OsStr>, data_dir: Option<&std::ffi::OsStr>) -> bool {
    phone.is_some_and(|p| p == "1") && data_dir.is_some_and(|d| !d.is_empty())
}

/// Tryb telefonu na komputerze (test okna) – zob. [`TEST_PHONE_ENV`]; na Androidzie zawsze `false`.
pub fn test_phone() -> bool {
    if cfg!(mobile) {
        return false;
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        test_phone_from(
            std::env::var_os(TEST_PHONE_ENV).as_deref(),
            std::env::var_os(crate::DATA_DIR_ENV).as_deref(),
        )
    })
}

/// Domyślne rozmiary okien pochodzą z formularzy wzoru (piksele przy 96 dpi i czcionce 8 pt) – treść
/// Hejki (czcionka i odstępy skórek) potrzebuje więcej miejsca, więc okno otwiera się tyle razy
/// większe (zgłoszenie użytkownika 2026-12-15). Najmniejszy rozmiar okna bez zmian.
#[cfg_attr(mobile, allow(dead_code))]
pub const WINDOW_SCALE: f64 = 1.5;

/// Część ekranu, której okno najwyżej zajmuje przy otwarciu.
#[cfg_attr(mobile, allow(dead_code))]
const MAX_SCREEN_SHARE: f64 = 0.9;

/// Test okna (z osobnym katalogiem danych): `HEJKA_TEST_WINDOW_SCALE` – inna skala domyślnych
/// rozmiarów (scenariusze zrzutów klikają we współrzędne liczone dla rozmiarów wzoru – `1`).
pub const TEST_WINDOW_SCALE_ENV: &str = "HEJKA_TEST_WINDOW_SCALE";

/// Skala z wartości zmiennej testowej: liczba 0,5–3 i niepusty katalog danych; inaczej `None`.
fn test_window_scale_from(
    v: Option<&std::ffi::OsStr>,
    data_dir: Option<&std::ffi::OsStr>,
) -> Option<f64> {
    data_dir.filter(|d| !d.is_empty())?;
    v?.to_str()?
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|f| (0.5..=3.0).contains(f))
}

/// Test okna: `HEJKA_TEST_OWN_POPUPS` – dymki programu zamiast systemowych (z osobnym katalogiem danych).
pub const TEST_OWN_POPUPS_ENV: &str = "HEJKA_TEST_OWN_POPUPS";

/// Dymki programu wymuszone w teście okien (zmienna i niepusty katalog danych).
#[cfg_attr(mobile, allow(dead_code))]
pub fn test_own_popups() -> bool {
    std::env::var_os(TEST_OWN_POPUPS_ENV).is_some_and(|v| v == "1")
        && std::env::var_os(crate::DATA_DIR_ENV).is_some_and(|d| !d.is_empty())
}

/// Skala domyślnych rozmiarów okien ([`WINDOW_SCALE`] albo testowa).
#[cfg_attr(mobile, allow(dead_code))]
pub fn window_scale() -> f64 {
    static SCALE: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *SCALE.get_or_init(|| {
        test_window_scale_from(
            std::env::var_os(TEST_WINDOW_SCALE_ENV).as_deref(),
            std::env::var_os(crate::DATA_DIR_ENV).as_deref(),
        )
        .unwrap_or(WINDOW_SCALE)
    })
}

/// Domyślne rozmiary okien (px logiczne) większe niż rozmiar wzoru razy skala (przegląd 2026-12-27). Okno
/// rozmów: 16:9 (decyzja użytkownika 2026-12-19) z miejscem na drzewo kanałów i uczestników.
#[cfg_attr(mobile, allow(dead_code))]
const DEFAULT_SIZES: &[(&str, (f64, f64))] = &[("chat", (1200.0, 675.0)), ("call", (840.0, 720.0))];

/// Rozmiar otwieranego okna: rozmiar ze wzoru razy `scale`, nie mniejszy niż `min` i nie większy niż
/// [`MAX_SCREEN_SHARE`] ekranu `screen` (gdy znany) – zmniejszany z zachowaniem proporcji.
#[cfg_attr(mobile, allow(dead_code))]
pub fn opening_size(
    base: (f64, f64),
    min: (f64, f64),
    scale: f64,
    screen: Option<(f64, f64)>,
) -> (f64, f64) {
    let mut w = base.0 * scale;
    let mut h = base.1 * scale;
    if let Some((sw, sh)) = screen {
        let fit = ((sw * MAX_SCREEN_SHARE) / w)
            .min((sh * MAX_SCREEN_SHARE) / h)
            .min(1.0);
        w *= fit;
        h *= fit;
    }
    (w.floor().max(min.0), h.floor().max(min.1))
}

/// Rozmiar dla okna `label` przed skalą `scale`: z [`DEFAULT_SIZES`] albo ze wzoru (w teście okien
/// ze skalą wzoru – zawsze ze wzoru – scenariusze zrzutów klikają we współrzędne rozmiaru wzoru).
#[cfg_attr(mobile, allow(dead_code))]
fn base_size(label: &str, size: (f64, f64), scale: f64) -> (f64, f64) {
    let own = DEFAULT_SIZES.iter().find(|(l, _)| *l == label);
    match own {
        Some((_, (w, h))) if scale == WINDOW_SCALE => (w / scale, h / scale),
        _ => size,
    }
}

/// Zapisany rozmiar pochodzi sprzed zmiany domyślnych (`rev`) i jest w obu kierunkach nie większy niż
/// domyślny `now` – to najpewniej dawny rozmiar domyślny, nie wybór użytkownika.
#[cfg_attr(mobile, allow(dead_code))]
fn outdated(g: &hejka_core::settings::WindowGeometry, now: (f64, f64)) -> bool {
    g.rev < hejka_core::settings::WINDOW_REV
        && f64::from(g.width) <= now.0
        && f64::from(g.height) <= now.1
}

/// Rozmiar ekranu głównego (px logiczne), gdy system go podaje.
#[cfg(desktop)]
pub fn screen_size(app: &AppHandle) -> Option<(f64, f64)> {
    let m = app.primary_monitor().ok().flatten()?;
    let s = m.size().to_logical::<f64>(m.scale_factor());
    Some((s.width, s.height))
}

/// Ekran telefonu: Android albo tryb telefonu w teście okna.
pub fn is_phone() -> bool {
    cfg!(mobile) || test_phone()
}

/// Okno programu do otwarcia.
#[cfg_attr(mobile, allow(dead_code))]
pub struct Win<'a> {
    pub label: &'a str,
    pub title: &'a str,
    /// Strona z `app/ui` (z ewentualnym `#fragmentem`).
    pub url: String,
    /// Rozmiar na komputerze (na Androidzie widok zajmuje cały ekran).
    pub size: (f64, f64),
    pub min_size: (f64, f64),
}

/// Styl ramki okna jak w DFM wzoru (`BorderStyle`, `BorderIcons`): zmiana rozmiaru i przyciski paska
/// tytułu. Zamknięcie (✕) mają wszystkie okna.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Frame {
    pub resizable: bool,
    pub minimizable: bool,
    pub maximizable: bool,
}

impl Frame {
    /// `bsSizeable` z trzema przyciskami – też okna bez wzoru (np. wtyczek).
    const SIZEABLE: Frame = Frame {
        resizable: true,
        minimizable: true,
        maximizable: true,
    };
    /// `bsDialog` albo `bsSingle` z samym `biSystemMenu`: ✕, rozmiar stały.
    const DIALOG: Frame = Frame {
        resizable: false,
        minimizable: false,
        maximizable: false,
    };
}

/// Ramka okna według etykiety. Wzór (DFM AQQ 3.0, `target/analysis/aqq3/dfm/`): okno główne
/// (`frmMain`) – `[biSystemMenu]`, rozmiar zmienny; ustawienia i przeglądarka usług (`bsSingle`,
/// `[biSystemMenu, biMinimize]`) – minimalizuj i ✕; Dostosuj wygląd i instalator dodatków (`bsSingle`,
/// `[biSystemMenu]`) oraz okna `bsDialog` – ✕, rozmiar stały. Opis – `docs/ANALIZA.md` § „Ramka okien”.
pub fn frame_of(label: &str) -> Frame {
    match label {
        "main" => Frame {
            resizable: true,
            minimizable: false,
            maximizable: false,
        },
        "settings" | "disco" => Frame {
            resizable: false,
            minimizable: true,
            maximizable: false,
        },
        "appearance" | "addon-install" | "vcard" | "blocked" | "room-join" | "room-create"
        | "room-config" | "cert" | "register" | "favorites" | "adhoc" | "impexp" | "tasks"
        | "delivery" | "avatar" | "profile-avatar" | "plugin-dialog" | "omemo" | "location" => {
            Frame::DIALOG
        }
        _ => Frame::SIZEABLE,
    }
}

/// Okna bez ramki w ogóle (dymek – `bsNone` wzoru, ekran powitalny, okienko przychodzącej rozmowy):
/// własnej ramki nie dostają.
pub fn has_frame(label: &str) -> bool {
    !matches!(label, "popup" | "splash" | "ringing") && !crate::prompts::is_prompt(label)
}

/// O tyle okno z własną ramką jest większe od treści (px logiczne): obramowanie 1 px z każdej strony
/// i pasek tytułu 26 px (`common.js`, `main.css`).
pub const FRAME_EXTRA: (f64, f64) = (2.0, 28.0);

/// Okna mają teraz własną ramkę (stan po ostatnim [`sync_frames`]).
static FRAMED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Cień ramki skórki (px logiczne), o który okna są teraz większe z każdej strony – stan po ostatnim
/// [`sync_frames`]. Cień leży w oknie, poza widoczną ramką (przezroczyste tło). Na podstawie AQQ-RS
/// (`app/src/skin.rs`, `sync_shadow`), MIT.
static SHADOW: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Ramka skórki jest przezroczysta (`skin.frame_transparent`) – za szkłem rozmyte tło, gdzie system to umie.
#[cfg(target_os = "linux")]
static GLASS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Okna mogą być przezroczyste: na Linuksie (X11) tylko z kompozytorem okien – bez niego przezroczysty
/// margines cienia i zaokrąglenia ramki skórki są czarne, więc skórka z `frame_transparent` dostaje
/// wtedy zwykłą, nieprzezroczystą ramkę bez cienia. Inne systemy – zawsze.
static COMPOSITED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Przezroczystość okien działa (stan po ostatnim sprawdzeniu w wątku głównym).
pub fn composited() -> bool {
    COMPOSITED.load(std::sync::atomic::Ordering::Relaxed)
}

/// Sprawdza kompozytor (wątek główny – GTK).
#[cfg(desktop)]
fn check_composited() {
    #[cfg(target_os = "linux")]
    if gtk::is_initialized_main_thread()
        && let Some(screen) = gtk::gdk::Screen::default()
    {
        COMPOSITED.store(screen.is_composited(), std::sync::atomic::Ordering::Relaxed);
    }
}

fn framed() -> bool {
    FRAMED.load(std::sync::atomic::Ordering::Relaxed)
}

/// Cień ramki, o który okna są teraz większe z każdej strony (px logiczne; 0 – bez cienia).
pub fn frame_shadow() -> u32 {
    if framed() {
        SHADOW.load(std::sync::atomic::Ordering::Relaxed)
    } else {
        0
    }
}

/// O ile okno z ramką `framed` i cieniem `shadow` jest większe od treści.
fn extra_for(framed: bool, shadow: u32) -> (f64, f64) {
    if !framed {
        return (0.0, 0.0);
    }
    let sh = 2.0 * f64::from(shadow);
    (FRAME_EXTRA.0 + sh, FRAME_EXTRA.1 + sh)
}

/// O ile okna są teraz większe od treści (własna ramka i cień) – zapis rozmiaru okna listy.
#[cfg_attr(mobile, allow(dead_code))]
pub fn frame_extra() -> (f64, f64) {
    extra_for(framed(), frame_shadow())
}

/// Ramka okien według skórki i ustawień – we wszystkich otwartych oknach, bez restartu: ramka systemu
/// znika albo wraca, a okno rośnie albo maleje o [`FRAME_EXTRA`], żeby treść miała ten sam rozmiar.
/// Okna odświeżą pasek tytułu po zdarzeniu `skin-changed`.
pub fn sync_frames(app: &AppHandle) {
    sync_frames_keep(app, true);
}

/// Jak [`sync_frames`]; `keep_position` – po zmianie cienia okna przesuwają się tak, żeby widoczna
/// ramka została na miejscu (przy starcie bez zapisanego położenia – nie, położenie wybiera system).
pub fn sync_frames_keep(app: &AppHandle, keep_position: bool) {
    #[cfg(desktop)]
    {
        use std::sync::atomic::Ordering;
        check_composited();
        let current = crate::addons::current_frame(app);
        let want = current.is_some();
        let shadow = current.map_or(0, |f| f.shadow);
        #[cfg(target_os = "linux")]
        GLASS.store(current.is_some_and(|f| f.transparent), Ordering::Relaxed);
        let before = (frame_extra(), frame_shadow());
        FRAMED.store(want, Ordering::Relaxed);
        SHADOW.store(shadow, Ordering::Relaxed);
        let after = (frame_extra(), frame_shadow());
        let d = (after.0.0 - before.0.0, after.0.1 - before.0.1);
        let shift = if keep_position {
            f64::from(after.1) - f64::from(before.1)
        } else {
            0.0
        };
        for (label, w) in app.webview_windows() {
            if !has_frame(&label) {
                continue;
            }
            set_frame(&w, want, shadow);
            if d != (0.0, 0.0) {
                grow(&w, &label, d, shift);
            }
        }
        #[cfg(target_os = "linux")]
        sync_blur(app);
    }
    #[cfg(mobile)]
    let _ = (app, keep_position);
}

/// Okno nie zbudowało paska tytułu – wraca do ramki systemu (zawsze da się je przesunąć i zamknąć).
#[tauri::command]
pub fn frame_failed(window: WebviewWindow) {
    #[cfg(desktop)]
    set_frame(&window, false, 0);
    #[cfg(mobile)]
    let _ = window;
}

/// Ramka systemu albo własna (bez dekoracji; na Windows 11 – cień i zaokrąglenia systemu, chyba że
/// skórka rysuje własny cień – wtedy cień systemu objąłby też przezroczysty margines). Windows 8 i 10 rysują
/// cień prostokątny, z linią na krawędzi, która zostałaby w rogach zaokrąglonych przez okno (`frameRound`
/// w `common.js`) – tam bez cienia systemu.
#[cfg(desktop)]
fn set_frame(w: &WebviewWindow, custom: bool, shadow: u32) {
    let _ = w.set_decorations(!custom);
    #[cfg(target_os = "windows")]
    let _ = w.set_shadow(custom && shadow == 0 && fluent_support().mica);
    #[cfg(not(target_os = "windows"))]
    let _ = shadow;
}

/// Zmienia rozmiar okna o różnicę ramki i cienia `d` (px logiczne, ujemna – zmniejsza); okno o stałym
/// rozmiarze dostaje też nowy najmniejszy i największy rozmiar. `shift` – zmiana cienia: okno
/// przesuwa się o nią w lewo i w górę, żeby widoczna ramka została na miejscu (zmaksymalizowane – nie).
#[cfg(desktop)]
fn grow(w: &WebviewWindow, label: &str, d: (f64, f64), shift: f64) {
    use tauri::LogicalSize;
    let scale = w.scale_factor().unwrap_or(1.0);
    let Ok(size) = w.inner_size() else { return };
    let size = size.to_logical::<f64>(scale);
    let new = LogicalSize::new(
        (size.width + d.0).max(100.0),
        (size.height + d.1).max(100.0),
    );
    if shift != 0.0
        && !w.is_maximized().unwrap_or(false)
        && let Ok(pos) = w.outer_position()
    {
        let px = (shift * scale).round() as i32;
        let _ = w.set_position(tauri::PhysicalPosition::new(pos.x - px, pos.y - px));
    }
    if !frame_of(label).resizable {
        let _ = w.set_min_size(None::<LogicalSize<f64>>);
        let _ = w.set_max_size(None::<LogicalSize<f64>>);
        let _ = w.set_size(new);
        let _ = w.set_min_size(Some(new));
        let _ = w.set_max_size(Some(new));
    } else {
        let _ = w.set_size(new);
    }
}

/// Otwarte widoki (Android): etykiety od najstarszego do wierzchniego.
#[derive(Default)]
pub struct Views {
    stack: Mutex<Vec<String>>,
}

/// Najwięcej widoków na stosie (jak w AQQ-RS) – najstarszy wypada.
#[cfg_attr(desktop, allow(dead_code))]
pub const MAX_VIEWS: usize = 8;

#[cfg_attr(desktop, allow(dead_code))]
#[derive(Clone, Serialize)]
struct ViewOpen<'a> {
    label: &'a str,
    title: &'a str,
    /// Strona widoku – zawsze, także dla widoku, który już jest: okno główne buduje ramkę, gdy jej nie ma
    /// (strona okna głównego wczytana od nowa, np. po odtworzeniu aktywności Androida).
    url: &'a str,
}

#[cfg_attr(desktop, allow(dead_code))]
impl Views {
    fn contains(&self, label: &str) -> bool {
        lock(&self.stack).iter().any(|l| l == label)
    }

    /// Widok na wierzch stosu (nowy albo przeniesiony); zwraca etykietę, która wypadła ze stosu.
    fn push(&self, label: &str) -> Option<String> {
        let mut stack = lock(&self.stack);
        stack.retain(|l| l != label);
        stack.push(label.to_owned());
        (stack.len() > MAX_VIEWS).then(|| stack.remove(0))
    }

    /// Zamknięty widok; `false` – takiego nie było.
    fn remove(&self, label: &str) -> bool {
        let mut stack = lock(&self.stack);
        let before = stack.len();
        stack.retain(|l| l != label);
        stack.len() != before
    }

    fn top(&self) -> Option<String> {
        lock(&self.stack).last().cloned()
    }

    /// Wszystkie widoki znikają naraz (strona okna głównego wczytana od nowa); zwraca ich etykiety.
    fn clear(&self) -> Vec<String> {
        std::mem::take(&mut *lock(&self.stack))
    }
}

/// Okna, których rozmiar i położenie program pamięta ([`hejka_core::settings::Settings::windows`]): wszystkie
/// okna komputera poza listą (zapisywaną osobno), dymkiem, okienkiem dzwonienia i ekranem powitalnym.
#[cfg_attr(mobile, allow(dead_code))]
pub fn remembered(label: &str) -> bool {
    !matches!(label, "main" | "popup" | "ringing" | "splash")
        && !crate::prompts::is_prompt(label)
        && hejka_core::settings::valid_window_label(label)
        && !is_phone()
}

/// Zapisuje rozmiar treści (bez własnej ramki) i położenie okna – przy zamykaniu i wyjściu z programu.
/// Zminimalizowane – bez zapisu; zmaksymalizowane – tylko położenie (rozmiar sprzed maksymalizacji zostaje).
#[cfg(desktop)]
pub fn remember_window(app: &AppHandle, w: &tauri::Window) {
    let label = w.label();
    if !remembered(label) || w.is_minimized().unwrap_or(false) {
        return;
    }
    let (Ok(size), Ok(pos), Ok(scale)) = (w.inner_size(), w.outer_position(), w.scale_factor())
    else {
        return;
    };
    let state = app.state::<crate::state::AppState>();
    let old = state.settings().windows.get(label).cloned();
    let size = size.to_logical::<f64>(scale);
    let pos = pos.to_logical::<f64>(scale);
    let (ew, eh) = if framed() && has_frame(label) {
        frame_extra()
    } else {
        (0.0, 0.0)
    };
    let (width, height) = match (&old, w.is_maximized().unwrap_or(false)) {
        (Some(o), true) => (o.width, o.height),
        _ => (
            (size.width - ew).max(1.0).round() as u32,
            (size.height - eh).max(1.0).round() as u32,
        ),
    };
    let g = hejka_core::settings::WindowGeometry {
        width,
        height,
        x: Some(pos.x.round() as i32),
        y: Some(pos.y.round() as i32),
        rev: hejka_core::settings::WINDOW_REV,
    };
    if let Err(e) = state.save_window(label, g) {
        eprintln!("Hejka IM: nie zapisano położenia okna {label}: {e}");
    }
}

/// Zapis wszystkich otwartych okien (wyjście z programu – okna znikają bez zamykania).
#[cfg(desktop)]
pub fn remember_all_windows(app: &AppHandle) {
    for w in app.webview_windows().values() {
        remember_window(app, &w.as_ref().window());
    }
}

/// Punkt (px logiczne) na którymś z ekranów – zapamiętane położenie po odłączeniu monitora pomijamy.
#[cfg(desktop)]
fn on_screen(app: &AppHandle, x: f64, y: f64) -> bool {
    let Ok(monitors) = app.available_monitors() else {
        return false;
    };
    // Kawałek paska tytułu musi być widoczny (lewy górny róg okna z marginesem).
    let (px, py) = (x + 40.0, y + 16.0);
    monitors.iter().any(|m| {
        let s = m.scale_factor();
        let p = m.position().to_logical::<f64>(s);
        let z = m.size().to_logical::<f64>(s);
        px >= p.x && py >= p.y && px < p.x + z.width && py < p.y + z.height
    })
}

/// Okno do zbudowania (dane własne – budowa może przejść do wątku głównego).
#[cfg(desktop)]
#[derive(Clone)]
struct WindowSpec {
    label: String,
    title: String,
    url: String,
    size: (f64, f64),
    min_size: (f64, f64),
    focus: bool,
}

/// Okno programu: rozmiar, ramka (systemowa albo własna skórki), przezroczyste tło.
#[cfg(desktop)]
fn window_builder<'a>(
    app: &'a AppHandle,
    spec: &WindowSpec,
) -> tauri::WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    let frame = frame_of(&spec.label);
    // Rozmiar ze wzoru – większy o skalę okien, w granicach ekranu.
    let scale = window_scale();
    // Zapamiętane okno: rozmiar treści (okno o zmiennym rozmiarze) i położenie, gdy jest na ekranie.
    let saved = remembered(&spec.label)
        .then(|| {
            app.state::<crate::state::AppState>()
                .settings()
                .windows
                .get(&spec.label)
                .cloned()
        })
        .flatten();
    let default = opening_size(
        base_size(&spec.label, spec.size, scale),
        spec.min_size,
        scale,
        screen_size(app),
    );
    // Położenie dobrane do mniejszego okna mogłoby wysunąć większe poza ekran – ustawia je system.
    let saved = saved.filter(|g| !frame.resizable || !outdated(g, default));
    let base = match &saved {
        Some(g) if frame.resizable => (
            f64::from(g.width).max(spec.min_size.0),
            f64::from(g.height).max(spec.min_size.1),
        ),
        _ => default,
    };
    let position = saved
        .and_then(|g| Some((f64::from(g.x?), f64::from(g.y?))))
        .filter(|(x, y)| on_screen(app, *x, *y));
    // Rozmiar stały = rozmiar okna (najmniejszy nie ma znaczenia).
    let min = if frame.resizable { spec.min_size } else { base };
    // Własna ramka: treść ma ten sam rozmiar co przy ramce systemu.
    let custom = framed() && has_frame(&spec.label);
    let extra = if custom { frame_extra() } else { (0.0, 0.0) };
    let mut size = (base.0 + extra.0, base.1 + extra.1);
    let mut min = (min.0 + extra.0, min.1 + extra.1);
    // Test okna w trybie telefonu: każde okno w rozmiarze ekranu telefonu (na Androidzie okna to
    // widoki na cały ekran) – zrzuty pokazują widok mobilny także okien dodatkowych.
    if test_phone() {
        size = TEST_PHONE_SIZE;
        min = (min.0.min(size.0), min.1.min(size.1));
    }
    let b = tauri::WebviewWindowBuilder::new(
        app,
        spec.label.clone(),
        tauri::WebviewUrl::App(spec.url.clone().into()),
    )
    .title(&spec.title)
    .inner_size(size.0, size.1)
    .min_inner_size(min.0, min.1)
    .decorations(!custom)
    .resizable(frame.resizable)
    .minimizable(frame.minimizable)
    .maximizable(frame.maximizable)
    .focused(spec.focus);
    let b = crate::i18n::with_language(b);
    let b = if test_phone() {
        b.initialization_script(TEST_PHONE_SCRIPT)
    } else {
        b
    };
    let b = match position {
        Some((x, y)) if !test_phone() => b.position(x, y),
        _ => b,
    };
    // Tło WebView może być przezroczyste: efekt Fluent za oknem (Windows) i przezroczysta ramka
    // skórki (`skin.frame_transparent`). Przezroczystości nie da się włączyć po utworzeniu okna, więc
    // ma ją każde okno; nieprzezroczyste tło `<html>` daje zwykłe okno. Na podstawie AQQ-RS
    // (`app/src/platform.rs`, `apply_builder`), MIT.
    b.transparent(true)
}

/// Po zbudowaniu okna: cień własnej ramki i efekt Fluent.
#[cfg(desktop)]
fn window_built(app: &AppHandle, w: &WebviewWindow) {
    check_composited();
    if framed() && has_frame(w.label()) {
        set_frame(w, true, frame_shadow());
    }
    apply_fluent(w, current_fluent(app));
    #[cfg(target_os = "linux")]
    watch_window(app, w);
    crate::mic::allow_microphone(w);
    crate::skin_icons::new_window(w);
}

/// Linux: okno przyklejone do krawędzi ekranu (zdarzenie `frame-tiled` – ramka bez cienia i zaokrągleń,
/// jak zmaksymalizowana; stan podaje Wayland, na X11 tylko niektóre menedżery okien) i kompozytor włączony
/// albo wyłączony w czasie pracy (bez niego przezroczyste miejsca są czarne).
#[cfg(target_os = "linux")]
pub fn watch_window(app: &AppHandle, w: &WebviewWindow) {
    use gtk::gdk::WindowState;
    use gtk::prelude::{Cast, MonitorExt, ObjectExt, WidgetExt};
    let (app, window) = (app.clone(), w.clone());
    let _ = w.with_webview(move |view| {
        static COMPOSITOR: std::sync::Once = std::sync::Once::new();
        COMPOSITOR.call_once(|| {
            if let Some(screen) = gtk::gdk::Screen::default() {
                screen.connect_composited_changed(move |_| {
                    sync_frames(&app);
                    crate::addons::skin_changed(&app);
                });
            }
        });
        let Some(top) = view
            .inner()
            .toplevel()
            .and_then(|t| t.downcast::<gtk::Window>().ok())
        else {
            return;
        };
        crate::blur::watch(
            &top,
            has_frame(window.label()),
            blur_area(window.app_handle()),
        );
        let tiled = WindowState::TILED
            | WindowState::TOP_TILED
            | WindowState::RIGHT_TILED
            | WindowState::BOTTOM_TILED
            | WindowState::LEFT_TILED;
        // KWin na X11 nie podaje stanu przyklejenia – tam rozstrzyga położenie okna.
        if top.display().type_().name() == "GdkX11Display" {
            let on = std::cell::Cell::new(false);
            let window = window.clone();
            top.connect_configure_event(move |top, ev| {
                let ((x, y), (w, h)) = (ev.position(), ev.size());
                let area = top
                    .window()
                    .and_then(|gdk| top.display().monitor_at_window(&gdk))
                    .map(|m| m.workarea());
                let (w, h) = (w.cast_signed(), h.cast_signed());
                let now = area
                    .is_some_and(|a| snapped((x, y, w, h), (a.x(), a.y(), a.width(), a.height())));
                if on.replace(now) != now {
                    let _ = window.emit_to(window.label(), "frame-tiled", now);
                }
                false
            });
        }
        top.connect_window_state_event(move |_, ev| {
            if ev.changed_mask().intersects(tiled) {
                let on = ev.new_window_state().intersects(tiled);
                let _ = window.emit_to(window.label(), "frame-tiled", on);
            }
            gtk::glib::Propagation::Proceed
        });
    });
}

/// Czy okno (x, y, szerokość, wysokość) zajmuje połowę albo ćwiartkę obszaru roboczego ekranu, jak po przyklejeniu
/// do krawędzi. Połowa może mieć dowolny podział (KWin pozwala go przesunąć), ćwiartka – środek ekranu.
#[cfg(target_os = "linux")]
fn snapped(win: (i32, i32, i32, i32), area: (i32, i32, i32, i32)) -> bool {
    /// Zaokrąglenia przy skalowaniu ekranu i nieparzystych wymiarach.
    const SLACK: i32 = 2;
    let near = |a: i32, b: i32| (a - b).abs() <= SLACK;
    let ((x, y, w, h), (ax, ay, aw, ah)) = (win, area);
    if w <= 0 || h <= 0 || w > aw + SLACK || h > ah + SLACK {
        return false;
    }
    let (left, right) = (near(x, ax), near(x + w, ax + aw));
    let (top, bottom) = (near(y, ay), near(y + h, ay + ah));
    let (full_w, full_h) = (left && right, top && bottom);
    // Cały obszar to maksymalizacja – ma własny stan.
    match (full_w, full_h) {
        (true, true) => false,
        (false, true) => left || right,
        (true, false) => top || bottom,
        (false, false) => (left || right) && (top || bottom) && near(w, aw / 2) && near(h, ah / 2),
    }
}

/// Otwiera okno albo pokazuje otwarte (`focus` – na wierzch). `Ok(true)` – okno już było.
///
/// Na Androidzie nowe okno bez skupienia (np. rozmowa po wiadomości przychodzącej) się nie otwiera,
/// żeby nie zasłonić bieżącego widoku – wiadomość czeka na liście kontaktów.
pub fn open(app: &AppHandle, win: Win<'_>, focus: bool) -> Result<bool, String> {
    #[cfg(desktop)]
    {
        if let Some(w) = app.get_webview_window(win.label) {
            let _ = w.show();
            if focus {
                bring_to_front(&w);
            }
            return Ok(true);
        }
        let spec = WindowSpec {
            label: win.label.to_owned(),
            title: win.title.to_owned(),
            url: win.url,
            size: win.size,
            min_size: win.min_size,
            focus,
        };
        // Linux: nowe okno w procesie WebKit okna listy (`related_view`) – bez tego każde okno uruchamiało
        // własny proces (WebKitWebProcess z piaskownicą), a strona zaczynała się wczytywać ~0,65 s po
        // kliknięciu (pomiar 2026-12-10, okno rozmowy i ustawień). Okno budowane w wątku głównym (tam jest
        // widok okna listy); stąd czekamy na wynik.
        #[cfg(target_os = "linux")]
        if let Some(main) = app.get_webview_window("main")
            && win.label != "main"
        {
            let (tx, rx) = std::sync::mpsc::channel();
            let (app2, spec2) = (app.clone(), spec.clone());
            let sent = main.with_webview(move |pw| {
                let built = window_builder(&app2, &spec2)
                    .with_related_view(pw.inner())
                    .build()
                    .map_err(|e| e.to_string());
                let _ = tx.send(built);
            });
            if sent.is_ok() {
                let w = rx
                    .recv_timeout(std::time::Duration::from_secs(10))
                    .map_err(|_| {
                        tr!(
                            "okno {window}: brak odpowiedzi wątku okien",
                            window = spec.label
                        )
                    })??;
                window_built(app, &w);
                return Ok(false);
            }
        }
        let w = window_builder(app, &spec)
            .build()
            .map_err(|e| e.to_string())?;
        window_built(app, &w);
        Ok(false)
    }
    #[cfg(mobile)]
    {
        let views = app.state::<Views>();
        let existed = views.contains(win.label);
        if !existed && !focus {
            return Ok(false);
        }
        if focus || !existed {
            if let Some(dropped) = views.push(win.label) {
                // Najstarszy widok wypada ze stosu – także jego ramka w oknie głównym.
                let _ = app.emit_to("main", "view-close", &dropped);
                crate::window_closed(app, &dropped);
            }
            let _ = app.emit_to(
                "main",
                "view-open",
                ViewOpen {
                    label: win.label,
                    title: win.title,
                    url: win.url.as_str(),
                },
            );
        }
        Ok(existed)
    }
}

/// Czy okno (widok) jest otwarte.
pub fn is_open(app: &AppHandle, label: &str) -> bool {
    #[cfg(desktop)]
    {
        app.get_webview_window(label).is_some()
    }
    #[cfg(mobile)]
    {
        label == "main" || app.state::<Views>().contains(label)
    }
}

/// Program na ekranie (Android: `visibilitychange` okna głównego, [`app_visible`]).
static VISIBLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Okno główne widoczne albo schowane (Android – program zszedł do tła; komputer – okno
/// zwinięte albo schowane do zasobnika). W tle serwery dostają stan „nieaktywny” (CSI, XEP-0352).
#[tauri::command]
pub fn app_visible(app: AppHandle, visible: bool) {
    let was = VISIBLE.swap(visible, std::sync::atomic::Ordering::Relaxed);
    if was != visible {
        app.state::<crate::net::Net>().set_inactive(!visible);
        #[cfg(mobile)]
        {
            crate::calls::visibility_changed(&app, visible);
            if visible {
                crate::news::on_visible(&app);
            }
        }
    }
}

/// Sieć urządzenia (Android: `HejkaPushService.kt`); bez zgłoszeń systemu – jest.
static ONLINE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn network_online() -> bool {
    ONLINE.load(std::sync::atomic::Ordering::Relaxed)
}

/// Zgłoszenie systemu: sieć pojawiła się albo zmieniła (`true`), albo jej nie ma.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn network_changed(app: &AppHandle, online: bool) {
    ONLINE.store(online, std::sync::atomic::Ordering::Relaxed);
    app.state::<crate::net::Net>().set_network(online);
}

/// Program w tle (okno główne schowane).
pub fn in_background() -> bool {
    !VISIBLE.load(std::sync::atomic::Ordering::Relaxed)
}

/// Czy okno ma skupienie (na Androidzie – widok na wierzchu, gdy program jest na ekranie).
pub fn is_focused(app: &AppHandle, label: &str) -> bool {
    #[cfg(desktop)]
    {
        app.get_webview_window(label)
            .and_then(|w| w.is_focused().ok())
            .unwrap_or(false)
    }
    #[cfg(mobile)]
    {
        VISIBLE.load(std::sync::atomic::Ordering::Relaxed)
            && app.state::<Views>().top().as_deref() == Some(label)
    }
}

/// Zwraca uwagę na okno (miganie na pasku zadań); na Androidzie – nic (dźwięk i dymek wystarczą).
pub fn request_attention(app: &AppHandle, label: &str) {
    #[cfg(desktop)]
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.request_user_attention(Some(tauri::UserAttentionType::Critical));
    }
    #[cfg(mobile)]
    let _ = (app, label);
}

/// Zdarzenie do okna o etykiecie `label` (na Androidzie – do okna głównego, gdy widok jest otwarty).
pub fn emit_to<S: Serialize + Clone>(
    app: &AppHandle,
    label: &str,
    event: &str,
    payload: S,
) -> tauri::Result<()> {
    #[cfg(desktop)]
    {
        app.emit_to(label, event, payload)
    }
    #[cfg(mobile)]
    {
        if is_open(app, label) {
            app.emit_to("main", event, payload)
        } else {
            Ok(())
        }
    }
}

/// Zamyka okno (widok).
pub fn close(app: &AppHandle, label: &str) {
    #[cfg(desktop)]
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.close();
    }
    #[cfg(mobile)]
    if app.state::<Views>().remove(label) {
        let _ = app.emit_to("main", "view-close", label);
        crate::window_closed(app, label);
    }
}

/// Strona okna głównego wczytana od nowa (Android: odtworzona aktywność – zmiana wielkości czcionki
/// systemu, system zwolnił pamięć programu w tle; proces z usługą połączenia żyje dalej): ramek widoków już
/// nie ma, więc stos widoków też się zeruje, a każdy widok jest zamknięty jak przy Wstecz. Bez tego rdzeń
/// uważał rozmowę za otwartą i „otwarcie” jej tylko przenosiło nieistniejący widok na wierzch – rozmowa się
/// nie otwierała aż do ponownego uruchomienia programu. Na komputerze – nic (okna są osobne).
#[tauri::command]
pub fn views_reset(app: AppHandle) {
    for label in app.state::<Views>().clear() {
        crate::window_closed(&app, &label);
    }
}

/// Okno główne ma co zamknąć systemowym Wstecz (etap 12b D – „Wstecz z podglądem”): na Androidzie
/// włącza albo wyłącza obsługę Wstecz programu; wyłączona – system schodzi do pulpitu z podglądem gestu.
/// Na komputerze – nic.
#[tauri::command]
pub fn back_state(app: AppHandle, enabled: bool) {
    #[cfg(target_os = "android")]
    android::set_back(&app, enabled);
    #[cfg(not(target_os = "android"))]
    let _ = (app, enabled);
}

/// Kolor `#rrggbb` (małe albo wielkie litery) jako 0xRRGGBB; inny zapis – `None`.
fn bar_color(s: &str) -> Option<i32> {
    let hex = s.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    i32::from_str_radix(hex, 16).ok()
}

/// Kolory pod paskiem stanu i nawigacji zgodne z widokiem (nowy interfejs telefonu, etap 12d M3.9):
/// `top`, `bottom` – `#rrggbb`; oba puste – wygląd motywu. Tylko Android; na komputerze – nic.
#[tauri::command]
pub fn system_bars(app: AppHandle, top: String, bottom: String) -> Result<(), String> {
    let colors = match (top.is_empty(), bottom.is_empty()) {
        (true, true) => None,
        _ => Some((
            bar_color(&top).ok_or_else(|| tr!("Nieprawidłowy kolor"))?,
            bar_color(&bottom).ok_or_else(|| tr!("Nieprawidłowy kolor"))?,
        )),
    };
    #[cfg(target_os = "android")]
    android::set_bars(&app, colors);
    #[cfg(not(target_os = "android"))]
    let _ = (app, colors);
    Ok(())
}

/// Widok zamknięty w oknie głównym (Wstecz, „Zamknij” w widoku) – tylko Android.
#[tauri::command]
pub fn view_closed(app: AppHandle, label: String) {
    if label.len() <= 32 && app.state::<Views>().remove(&label) {
        crate::window_closed(&app, &label);
    }
}

/// Pokazuje okno na wierzchu (przywraca zminimalizowane i daje mu skupienie).
pub fn bring_to_front<R: Runtime>(w: &WebviewWindow<R>) {
    let _ = w.show();
    #[cfg(desktop)]
    let _ = w.unminimize();
    let _ = w.set_focus();
}

/// Bajty z treści wywołania okna (`Hejka.fileBody`): IPC idzie przez `postMessage` (CSP bez `ipc:`), więc okno
/// wysyła plik jako `{ "b64": "<base64>" }`. Przyjmowane są też surowa treść i tablica liczb JSON (albo obiekt
/// „indeks → bajt”, ~10 bajtów JSON na bajt pliku) – każda wartość spoza 0–255 to błąd, nie obcięcie.
pub fn invoke_bytes(
    body: &tauri::ipc::InvokeBody,
    max: usize,
) -> Result<std::borrow::Cow<'_, [u8]>, String> {
    use std::borrow::Cow;
    use tauri::ipc::InvokeBody;
    let byte = |v: &serde_json::Value| v.as_u64().and_then(|n| u8::try_from(n).ok());
    let bytes: Cow<'_, [u8]> = match body {
        InvokeBody::Raw(data) => Cow::Borrowed(data.as_slice()),
        InvokeBody::Json(serde_json::Value::Array(items)) => {
            if items.len() > max {
                return Err(tr!("Plik jest za duży"));
            }
            Cow::Owned(
                items
                    .iter()
                    .map(byte)
                    .collect::<Option<Vec<u8>>>()
                    .ok_or_else(|| tr!("Uszkodzone dane pliku"))?,
            )
        }
        InvokeBody::Json(serde_json::Value::Object(map))
            if map.len() == 1 && map.get("b64").is_some_and(|v| v.is_string()) =>
        {
            use base64::Engine;
            let text = map["b64"].as_str().unwrap_or_default();
            // Base64 to 4 znaki na 3 bajty – za długi tekst odrzucony przed dekodowaniem.
            if text.len() / 4 * 3 > max + 3 {
                return Err(tr!("Plik jest za duży"));
            }
            Cow::Owned(
                base64::engine::general_purpose::STANDARD
                    .decode(text)
                    .map_err(|_| tr!("Uszkodzone dane pliku"))?,
            )
        }
        InvokeBody::Json(serde_json::Value::Object(map)) if !map.is_empty() => {
            if map.len() > max {
                return Err(tr!("Plik jest za duży"));
            }
            let mut out = vec![0u8; map.len()];
            for (k, v) in map {
                let i: usize = k.parse().map_err(|_| tr!("Uszkodzone dane pliku"))?;
                *out.get_mut(i).ok_or_else(|| tr!("Uszkodzone dane pliku"))? =
                    byte(v).ok_or_else(|| tr!("Uszkodzone dane pliku"))?;
            }
            Cow::Owned(out)
        }
        _ => return Err(tr!("Oczekiwano zawartości pliku")),
    };
    if bytes.len() > max {
        return Err(tr!("Plik jest za duży"));
    }
    Ok(bytes)
}

/// Zmienna WebKitGTK wyłączająca renderowanie przez DMA-BUF.
#[cfg(target_os = "linux")]
const DMABUF_ENV: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";

/// Czy wyłączyć DMA-BUF: program uruchomiony z AppImage (`APPIMAGE` ustawia środowisko AppImage),
/// a użytkownik nie ustawił zmiennej sam (także pustej – wtedy szanujemy jego wybór).
#[cfg(any(target_os = "linux", test))]
fn needs_dmabuf_off(appimage: Option<&std::ffi::OsStr>, current: Option<&std::ffi::OsStr>) -> bool {
    appimage.is_some_and(|a| !a.is_empty()) && current.is_none()
}

/// Przygotowanie procesu – na samym początku `run()`, zanim powstaną inne wątki.
///
/// Android nie ma `/etc/ssl`: `rustls-native-certs` (TLS do serwera XMPP) czyta wtedy urzędy
/// certyfikacji z katalogu wskazanego przez `SSL_CERT_DIR` (pliki PEM systemu). Na podstawie AQQ-RS
/// (`app/src/lib.rs`, `android_cert_dir`), MIT.
pub fn init_process() {
    #[cfg(target_os = "android")]
    if std::env::var_os("SSL_CERT_DIR").is_none() && std::env::var_os("SSL_CERT_FILE").is_none() {
        // SAFETY: wywołane jako pierwsze w `run()`, zanim program uruchomi inne wątki.
        unsafe { std::env::set_var("SSL_CERT_DIR", "/system/etc/security/cacerts") };
    }
    // Odczyt DNS systemu czeka na kontekst Androida ([`init_dns`]).
    #[cfg(target_os = "android")]
    hejka_xmpp::dns::set_mode(hejka_xmpp::dns::Mode::Pending);
    // AppImage: WebKitGTK z dołączonymi bibliotekami (Mesa/GBM systemu) zacina się przy renderowaniu
    // przez DMA-BUF – wyłączamy go, zanim powstanie WebView (procesy WebKita dziedziczą środowisko).
    // Tylko gdy użytkownik sam nie ustawił zmiennej; paczek .deb/.rpm/.tar.gz to nie dotyczy.
    #[cfg(target_os = "linux")]
    if needs_dmabuf_off(
        std::env::var_os("APPIMAGE").as_deref(),
        std::env::var_os(DMABUF_ENV).as_deref(),
    ) {
        // SAFETY: wywołane na początku `run()`, zanim program uruchomi inne wątki.
        unsafe { std::env::set_var(DMABUF_ENV, "1") };
    }
    // Windows: program okienkowy nie ma konsoli – panika przy starcie znikałaby bez śladu.
    #[cfg(windows)]
    {
        let default = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            default(info);
            fatal_error(&tr!("Błąd programu: {info}", info = info));
        }));
    }
}

/// Błąd, przez który program nie może działać: na standardowe wyjście błędów, a na Windows także
/// do pliku `%TEMP%\hejka-im-blad.txt` i w okienku (program okienkowy nie ma konsoli).
pub fn fatal_error(msg: &str) {
    eprintln!("Hejka IM: {msg}");
    #[cfg(windows)]
    {
        let _ = std::fs::write(std::env::temp_dir().join("hejka-im-blad.txt"), msg);
        #[link(name = "user32")]
        unsafe extern "system" {
            fn MessageBoxW(
                hwnd: *mut core::ffi::c_void,
                text: *const u16,
                caption: *const u16,
                kind: u32,
            ) -> i32;
        }
        let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        let (text, caption) = (wide(msg), wide("Hejka IM"));
        // SAFETY: oba napisy zakończone zerem i żyją do końca wywołania; 0x10 = MB_ICONERROR.
        unsafe { MessageBoxW(core::ptr::null_mut(), text.as_ptr(), caption.as_ptr(), 0x10) };
    }
}

/// Android: kontekst dla `hickory-resolver` (serwery DNS systemu → rekordy SRV) – w osobnym wątku,
/// bo aktywność może jeszcze nie istnieć. Udane ustawienie włącza odczyt SRV; nieudane – drogę
/// zapasową bez SRV (`hejka_xmpp::dns`) i wpis w logu. Na komputerach nic nie robi.
pub fn init_dns() {
    #[cfg(target_os = "android")]
    std::thread::spawn(|| {
        use hejka_xmpp::dns::{Mode, set_mode};
        let mut last = String::new();
        // Do ~10 s na utworzenie aktywności (tao zapisuje jej kontekst w `onActivityCreate`).
        for _ in 0..50 {
            match std::panic::catch_unwind(android_dns::init) {
                Ok(Ok(())) => {
                    set_mode(Mode::System);
                    eprintln!("hejka: DNS systemu (SRV) dostępny");
                    return;
                }
                Ok(Err(android_dns::Error::NoActivity)) => {
                    last = tr!("brak aktywności");
                }
                Ok(Err(android_dns::Error::Failed(e))) => {
                    last = e;
                    break;
                }
                Err(_) => {
                    last = tr!("panika przy ustawianiu kontekstu");
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        set_mode(Mode::Fallback);
        eprintln!("hejka: DNS systemu niedostępny ({last}) – połączenia bez rekordów SRV");
    });
}

/// Ustawienie kontekstu Androida (`ndk-context`) raz na proces: JavaVM i globalna referencja do
/// kontekstu **aplikacji** (żyje tyle co proces – aktywność może zostać zamknięta, gdy usługa
/// połączenia trzyma proces). JavaVM i aktywność daje `tao` (Tauri), JNI – jego `jni`; bez nowych
/// zależności poza `ndk-context`.
#[cfg(target_os = "android")]
mod android_dns {
    use std::sync::Mutex;

    use tauri::tao::platform::android::prelude::{jni, main_android_context};

    pub enum Error {
        /// Aktywność jeszcze nie powstała – można spróbować później.
        NoActivity,
        Failed(String),
    }

    /// `true` – kontekst ustawiony (`initialize_android_context` panikuje przy drugim wywołaniu).
    static DONE: Mutex<bool> = Mutex::new(false);

    pub fn init() -> Result<(), Error> {
        let mut done = DONE.lock().unwrap_or_else(|p| p.into_inner());
        if *done {
            return Ok(());
        }
        let ctx = main_android_context().ok_or(Error::NoActivity)?;
        if ctx.java_vm.is_null() || ctx.context_jobject.is_null() {
            return Err(Error::NoActivity);
        }
        let failed = |what: &str, e: jni::errors::Error| Error::Failed(format!("{what}: {e}"));
        // SAFETY: wskaźnik JavaVM procesu z `tao` (ważny do końca procesu).
        let vm = unsafe { jni::JavaVM::from_raw(ctx.java_vm.cast()) }
            .map_err(|e| failed("JavaVM", e))?;
        let mut env = vm
            .attach_current_thread()
            .map_err(|e| failed("wątek JNI", e))?;
        // SAFETY: globalna referencja aktywności trzymana przez `tao`/`wry`; tylko pożyczona
        // (`JObject` nie zwalnia referencji przy porzuceniu).
        let activity = unsafe { jni::objects::JObject::from_raw(ctx.context_jobject.cast()) };
        let app_ctx = env
            .call_method(
                &activity,
                "getApplicationContext",
                "()Landroid/content/Context;",
                &[],
            )
            .and_then(|v| v.l());
        let app_ctx = match app_ctx {
            Ok(o) if !o.is_null() => o,
            Ok(_) => return Err(Error::Failed(tr!("brak kontekstu aplikacji"))),
            Err(e) => {
                if env.exception_check().unwrap_or(false) {
                    let _ = env.exception_clear();
                }
                return Err(failed("getApplicationContext", e));
            }
        };
        let global = env
            .new_global_ref(app_ctx)
            .map_err(|e| failed("referencja kontekstu", e))?;
        let raw = global.as_obj().as_raw();
        // Referencja na cały czas życia procesu – `ndk-context` trzyma surowy wskaźnik.
        std::mem::forget(global);
        // SAFETY: ważne wskaźniki (JavaVM procesu, globalna referencja powyżej); jednokrotnie –
        // pilnuje `DONE` pod blokadą; nikt inny w procesie go nie ustawia (tao 0.35 tego nie robi).
        unsafe { ndk_context::initialize_android_context(ctx.java_vm, raw.cast()) };
        *done = true;
        Ok(())
    }
}

/// Android: pytanie o zgodę na powiadomienia (Android 13+) przy starcie, gdy program jest na ekranie –
/// w osobnym wątku, bo czeka na odpowiedź użytkownika. Odmowa – bez powiadomień, bez ponawiania.
pub fn ask_notifications(app: &AppHandle) {
    #[cfg(mobile)]
    {
        use tauri_plugin_notification::{NotificationExt, PermissionState};
        let app = app.clone();
        std::thread::spawn(move || {
            let n = app.notification();
            if matches!(
                n.permission_state(),
                Ok(PermissionState::Prompt | PermissionState::PromptWithRationale)
            ) {
                let _ = n.request_permission();
            }
        });
    }
    #[cfg(desktop)]
    let _ = app;
}

/// Powiadomienia systemu: identyfikator powiadomienia → rozmowa (konto, JID) albo `None` (zdarzenie bez
/// rozmowy) – dotknięcie pokazuje widok „Powiadomienia” i otwiera rozmowę ([`notification_tapped`]).
/// Najwyżej [`MAX_TAPS`] ostatnich.
#[derive(Default)]
struct Taps {
    next: i32,
    chats: std::collections::VecDeque<(i32, Option<(u32, String)>)>,
}

#[cfg_attr(desktop, allow(dead_code))]
const MAX_TAPS: usize = 32;
/// Pierwszy identyfikator powiadomienia o wiadomości (1 – stałe powiadomienie usługi połączenia).
#[cfg_attr(desktop, allow(dead_code))]
const FIRST_TAP_ID: i32 = 1000;

static TAPS: Mutex<Taps> = Mutex::new(Taps {
    next: 0,
    chats: std::collections::VecDeque::new(),
});

#[cfg_attr(desktop, allow(dead_code))]
impl Taps {
    /// Nowy identyfikator powiadomienia, zapamiętany z rozmową (gdy jest).
    fn add(&mut self, chat: Option<(u32, String)>) -> i32 {
        if self.next < FIRST_TAP_ID || self.next == i32::MAX {
            self.next = FIRST_TAP_ID;
        }
        let id = self.next;
        self.next += 1;
        self.chats.push_back((id, chat));
        while self.chats.len() > MAX_TAPS {
            self.chats.pop_front();
        }
        id
    }

    /// Rozmowa dotkniętego powiadomienia (jednorazowo): `Some(None)` – własne powiadomienie bez rozmowy,
    /// nieznany identyfikator – `None`.
    fn take(&mut self, id: i32) -> Option<Option<(u32, String)>> {
        let i = self.chats.iter().position(|(k, _)| *k == id)?;
        self.chats.remove(i).map(|(_, chat)| chat)
    }

    /// Identyfikator powiadomienia rozmowy: ten sam dla kolejnych wiadomości (jedno powiadomienie na
    /// rozmowę, etap 12d M1.3), nowy – gdy rozmowa go nie ma.
    fn chat_id(&mut self, chat: (u32, String)) -> i32 {
        match self.id_of(&chat) {
            Some(id) => id,
            None => self.add(Some(chat)),
        }
    }

    /// Identyfikator powiadomienia rozmowy, jeśli jest.
    fn id_of(&self, chat: &(u32, String)) -> Option<i32> {
        self.chats
            .iter()
            .rev()
            .find(|(_, c)| c.as_ref() == Some(chat))
            .map(|(id, _)| *id)
    }

    /// Zapomina powiadomienie rozmowy; jego identyfikator, jeśli było.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    fn take_chat(&mut self, chat: &(u32, String)) -> Option<i32> {
        let id = self.id_of(chat)?;
        self.take(id);
        Some(id)
    }

    /// Rozmowa powiadomienia (bez zapominania – akcja „Odpowiedz” może przyjść kilka razy).
    fn chat_of(&self, id: i32) -> Option<(u32, String)> {
        self.chats
            .iter()
            .find(|(k, _)| *k == id)
            .and_then(|(_, c)| c.clone())
    }
}

/// Akcja z powiadomienia o wiadomości (Android, `MessageNotifier.kt`) – obce dane z systemu.
#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) enum NotifyAction {
    /// „Odpowiedz” – treść wpisana w powiadomieniu.
    Reply { id: i32, text: String },
    /// „Oznacz jako przeczytane”.
    Read { id: i32 },
    /// „Odbierz” / „Odrzuć” z powiadomienia o przychodzącej rozmowie (`CallNotifier.kt`) – dotyczy
    /// rozmowy, która właśnie dzwoni (identyfikatora nie ma).
    Call { accept: bool },
}

/// Najdłuższa wiadomość kanału akcji (treść odpowiedzi sprawdza dalej `chat_send`).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
const MAX_ACTION_JSON: usize = 64 * 1024;

/// Akcja z powiadomienia: znana nazwa, identyfikator powiadomienia rozmowy (od [`FIRST_TAP_ID`]),
/// niepusta odpowiedź; inaczej – `None` (nic się nie dzieje).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn parse_notify_action(json: &str) -> Option<NotifyAction> {
    #[derive(serde::Deserialize)]
    struct Raw {
        action: String,
        id: i32,
        #[serde(default)]
        text: Option<String>,
    }
    if json.len() > MAX_ACTION_JSON {
        return None;
    }
    let raw: Raw = serde_json::from_str(json).ok()?;
    match raw.action.as_str() {
        "call-answer" => return Some(NotifyAction::Call { accept: true }),
        "call-decline" => return Some(NotifyAction::Call { accept: false }),
        _ => {}
    }
    if raw.id < FIRST_TAP_ID {
        return None;
    }
    match raw.action.as_str() {
        "reply" => {
            let text = raw.text?.trim().to_owned();
            (!text.is_empty()).then_some(NotifyAction::Reply { id: raw.id, text })
        }
        "read" => Some(NotifyAction::Read { id: raw.id }),
        _ => None,
    }
}

/// Dotknięte powiadomienie (Android, `ConnectionPlugin.kt`): okno główne przechodzi do widoku
/// „Powiadomienia” (Wstecz z rozmowy wraca do niego – etap 11), a powiadomienie o wiadomości otwiera
/// też rozmowę. Identyfikator z systemu sprawdzany na liście własnych powiadomień – obcy niczego nie otwiera.
#[cfg_attr(desktop, allow(dead_code))]
fn notification_tapped(app: &AppHandle, id: i32) {
    let Some(chat) = lock(&TAPS).take(id) else {
        return;
    };
    let _ = app.emit_to("main", "notification-tapped", ());
    let Some((account, jid)) = chat else {
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = crate::net::chat_open(app.clone(), account, jid).await {
            let _ = app.emit("notice", e);
        }
    });
}

/// Powiadomienie systemu (Android – zamiast dymków); tylko ze zgodą użytkownika ([`ask_notifications`]).
/// `chat` – rozmowa otwierana dotknięciem powiadomienia. `false` – bez zgody użytkownika (nic nie pokazano).
#[cfg_attr(desktop, allow(dead_code))]
pub fn notify(app: &AppHandle, title: &str, body: &str, chat: Option<(u32, String)>) -> bool {
    use tauri_plugin_notification::{NotificationExt, PermissionState};
    let n = app.notification();
    if !matches!(n.permission_state(), Ok(PermissionState::Granted)) {
        return false;
    }
    let id = lock(&TAPS).add(chat);
    #[cfg_attr(not(target_os = "android"), allow(unused_mut))]
    let mut b = n.builder().id(id).title(title).body(body);
    // Jednobarwna sylwetka dymku (`app/icons/android/drawable-*/ic_stat_hejka.png`) – pasek stanu
    // maluje małą ikonę jednym kolorem, kolorowa ikona programu byłaby białym kwadratem.
    #[cfg(target_os = "android")]
    {
        b = b.icon("ic_stat_hejka");
    }
    b.show().is_ok()
}

/// Powiadomienie o wiadomości w rozmowie (telefon, etap 12d M1.3): nadawca, treść, awatar, „Odpowiedz”
/// i „Oznacz jako przeczytane”; kolejne wiadomości rozmowy dopisują się do tego samego powiadomienia.
/// `false` – nic nie pokazano (bez zgody użytkownika).
#[cfg_attr(desktop, allow(dead_code))]
pub struct MessageNote<'a> {
    pub account: u32,
    pub jid: &'a str,
    /// Nazwa rozmowy (kontakt albo pokój).
    pub title: &'a str,
    /// Nadawca (w rozmowie – jak tytuł).
    pub sender: &'a str,
    pub text: &'a str,
    /// Plik awatara nadawcy (katalog danych programu).
    pub avatar: Option<std::path::PathBuf>,
    pub room: bool,
    /// Treść także na zablokowanym ekranie (Ustawienia → Powiadomienia).
    pub show_content: bool,
}

#[cfg_attr(desktop, allow(dead_code))]
pub fn notify_message(app: &AppHandle, note: MessageNote<'_>) -> bool {
    #[cfg(target_os = "android")]
    {
        use tauri_plugin_notification::{NotificationExt, PermissionState};
        if !matches!(
            app.notification().permission_state(),
            Ok(PermissionState::Granted)
        ) {
            return false;
        }
        let id = lock(&TAPS).chat_id((note.account, note.jid.to_owned()));
        android::show_message(app, id, &note)
    }
    #[cfg(not(target_os = "android"))]
    {
        notify(
            app,
            note.title,
            note.text,
            Some((note.account, note.jid.to_owned())),
        )
    }
}

/// Rozmowa przeczytana w programie – jej powiadomienie znika (Android).
pub fn message_seen(app: &AppHandle, account: u32, jid: &str) {
    #[cfg(target_os = "android")]
    {
        let id = lock(&TAPS).take_chat(&(account, jid.to_owned()));
        if let Some(id) = id {
            android::cancel_message(app, id);
        }
    }
    #[cfg(not(target_os = "android"))]
    let _ = (app, account, jid);
}

/// Akcja z powiadomienia o wiadomości: odpowiedź wysłana jak z okna rozmowy (błąd – w powiadomieniu),
/// „przeczytane” – jak przeczytanie rozmowy w programie.
#[cfg(target_os = "android")]
fn notification_action(app: &AppHandle, action: NotifyAction) {
    match action {
        NotifyAction::Reply { id, text } => {
            let Some((account, jid)) = lock(&TAPS).chat_of(id) else {
                android::message_notice(app, id, &tr!("Nie wysłano – otwórz rozmowę w programie."));
                return;
            };
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) =
                    crate::net::reply_from_notification(app.clone(), account, jid, text).await
                {
                    android::message_notice(&app, id, &tr!("Nie wysłano: {error}", error = e));
                }
            });
        }
        NotifyAction::Read { id } => {
            let chat = lock(&TAPS).take(id).flatten();
            if let Some((account, jid)) = chat {
                crate::net::chat_read(app.clone(), account, jid);
                let _ = app.emit("roster-changed", ());
            }
        }
        NotifyAction::Call { accept } => crate::calls::answer_ringing(app, accept),
    }
}

/// Powiadomienie o przychodzącej rozmowie (telefon): dzwoniący, rodzaj, awatar, „Odbierz” i „Odrzuć”,
/// na zablokowanym ekranie – ekran rozmowy (Android, `CallNotifier.kt`). Znika z [`cancel_call`].
#[cfg_attr(desktop, allow(dead_code))]
pub fn notify_call(app: &AppHandle, name: &str, video: bool, avatar: Option<std::path::PathBuf>) {
    #[cfg(target_os = "android")]
    android::show_call(app, name, video, avatar);
    #[cfg(not(target_os = "android"))]
    {
        let _ = avatar;
        notify(
            app,
            &tr!("Przychodząca rozmowa"),
            &call_kind_text(name, video),
            None,
        );
    }
}

/// Tekst powiadomienia o przychodzącej rozmowie.
#[cfg_attr(target_os = "android", allow(dead_code))]
fn call_kind_text(name: &str, video: bool) -> String {
    if video {
        tr!("{name} – rozmowa wideo", name = name)
    } else {
        tr!("{name} – rozmowa głosowa", name = name)
    }
}

/// Telefon: trwa rozmowa – okno programu na zablokowanym ekranie i włączenie ekranu (`MainActivity.kt`).
#[cfg_attr(desktop, allow(dead_code))]
pub fn call_on_lock_screen(app: &AppHandle, on: bool) {
    #[cfg(target_os = "android")]
    android::call_on_lock_screen(app, on);
    #[cfg(not(target_os = "android"))]
    let _ = (app, on);
}

/// Koniec dzwonienia – powiadomienie o przychodzącej rozmowie znika.
#[cfg_attr(desktop, allow(dead_code))]
pub fn cancel_call(app: &AppHandle) {
    #[cfg(target_os = "android")]
    android::cancel_call(app);
    #[cfg(not(target_os = "android"))]
    let _ = app;
}

/// Android: usługa pierwszoplanowa `ConnectionService` (`packaging/android/`) trzyma proces przy życiu,
/// dopóki któreś konto łączy się albo jest połączone – bez niej system zamraża program po zejściu
/// z ekranu. Decyduje rdzeń (stan kont w `net.rs`), nie okno: JS programu w tle nie działa. Plugin
/// `ConnectionPlugin.kt` przyjmuje tylko wartość logiczną i nie ma uprawnień dla JS. Na podstawie AQQ-RS
/// (`app/src/platform.rs`, `android_service`), MIT.
#[cfg(target_os = "android")]
pub(crate) mod android {
    use std::sync::Mutex;

    use tauri::ipc::{Channel, InvokeResponseBody};
    use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
    use tauri::{AppHandle, Manager, Wry};

    pub struct Connection {
        handle: PluginHandle<Wry>,
        /// Ostatnio wysłany stan (`None` wewnątrz – bez usługi) i sieć lokalna; `None` – jeszcze nic.
        last: Mutex<Option<(Option<String>, bool)>>,
    }

    pub fn init() -> TauriPlugin<Wry> {
        Builder::new("hejka-connection")
            .setup(|app, api| {
                let handle = api.register_android_plugin("pl.hejka.im", "ConnectionPlugin")?;
                // Dotknięcie powiadomienia o wiadomości: Kotlin przysyła jego identyfikator.
                let tap_app = app.clone();
                let handler: Channel<serde_json::Value> = Channel::new(move |body| {
                    #[derive(serde::Deserialize)]
                    struct Tap {
                        id: i32,
                    }
                    if let InvokeResponseBody::Json(json) = body
                        && json.len() <= 256
                        && let Ok(tap) = serde_json::from_str::<Tap>(&json)
                    {
                        super::notification_tapped(&tap_app, tap.id);
                    }
                    Ok(())
                });
                let _ = handle.run_mobile_plugin::<serde_json::Value>(
                    "setTapHandler",
                    serde_json::json!({ "handler": handler }),
                );
                // „Udostępnij do Hejki” (ACTION_SEND): tekst i adresy `content://` – sprawdza `share.rs`.
                let share_app = app.clone();
                let shares: Channel<serde_json::Value> = Channel::new(move |body| {
                    #[derive(serde::Deserialize)]
                    struct Shared {
                        text: Option<String>,
                        #[serde(default)]
                        uris: Vec<String>,
                        /// Plik otwarty w menedżerze plików (`ACTION_VIEW`).
                        open: Option<String>,
                    }
                    if let InvokeResponseBody::Json(json) = body
                        && json.len() <= 256 * 1024
                        && let Ok(s) = serde_json::from_str::<Shared>(&json)
                    {
                        let app = share_app.clone();
                        // Odczyt plików czeka na Kotlina – poza wątkiem kanału.
                        std::thread::spawn(move || match s.open {
                            Some(uri) => crate::addons::open_content(&app, &uri),
                            None => crate::share::received(&app, s.text, s.uris),
                        });
                    }
                    Ok(())
                });
                let _ = handle.run_mobile_plugin::<serde_json::Value>(
                    "setShareHandler",
                    serde_json::json!({ "handler": shares }),
                );
                // Akcje powiadomień o wiadomościach (Odpowiedz, Oznacz jako przeczytane) – obce dane.
                let action_app = app.clone();
                let actions: Channel<serde_json::Value> = Channel::new(move |body| {
                    if let InvokeResponseBody::Json(json) = body
                        && let Some(action) = super::parse_notify_action(&json)
                    {
                        let app = action_app.clone();
                        // Wysłanie czeka na rdzeń i Kotlina – poza wątkiem kanału.
                        std::thread::spawn(move || super::notification_action(&app, action));
                    }
                    Ok(())
                });
                let _ = handle.run_mobile_plugin::<serde_json::Value>(
                    "setMessageHandler",
                    serde_json::json!({ "handler": actions }),
                );
                app.manage(Connection {
                    handle,
                    last: Mutex::new(None),
                });
                Ok(())
            })
            .build()
    }

    fn plugin(app: &AppHandle) -> Option<PluginHandle<Wry>> {
        app.try_state::<Connection>().map(|c| c.handle.clone())
    }

    pub fn set(app: &AppHandle, status: Option<String>, lan: bool) {
        let Some(c) = app.try_state::<Connection>() else {
            return;
        };
        {
            let mut last = crate::net::lock(&c.last);
            let now = Some((status.clone(), lan));
            if *last == now {
                return;
            }
            *last = now;
        }
        let handle = c.handle.clone();
        // Wywołanie czeka na Kotlina – poza wątkiem sieci i bez blokady stanu.
        std::thread::spawn(move || {
            let _ = handle.run_mobile_plugin::<serde_json::Value>(
                "setConnected",
                serde_json::json!({
                    "connected": status.is_some(),
                    "text": status.unwrap_or_default(),
                    "lan": lan,
                }),
            );
        });
    }

    /// Kanał powiadomień push (UnifiedPush, `HejkaPushService.kt`): adres od dystrybutora
    /// i obudzenia – obce dane, sprawdza `push::parse`. Po wczytaniu stanu programu.
    pub fn push_attach(app: &AppHandle) {
        let Some(handle) = plugin(app) else {
            return;
        };
        let push_app = app.clone();
        let pushes: Channel<serde_json::Value> = Channel::new(move |body| {
            if let InvokeResponseBody::Json(json) = body
                && let Some(msg) = crate::push::parse(&json)
            {
                // Sieć od razu, bez wątku – zgłoszenia nie mogą zamienić się kolejnością.
                if let crate::push::FromSystem::Network { online } = msg {
                    super::network_changed(&push_app, online);
                    return Ok(());
                }
                let app = push_app.clone();
                std::thread::spawn(move || crate::push::from_system(&app, msg));
            }
            Ok(())
        });
        let _ = handle.run_mobile_plugin::<serde_json::Value>(
            "setPushHandler",
            serde_json::json!({ "handler": pushes }),
        );
    }

    /// Rejestracja w dystrybutorze UnifiedPush (`true`) albo wyrejestrowanie.
    pub fn set_push(app: &AppHandle, enabled: bool) {
        if let Some(handle) = plugin(app) {
            std::thread::spawn(move || {
                let _ = handle.run_mobile_plugin::<serde_json::Value>(
                    "setPushEnabled",
                    serde_json::json!({ "enabled": enabled }),
                );
            });
        }
    }

    #[derive(serde::Deserialize)]
    struct Shown {
        shown: bool,
    }

    /// Powiadomienie o wiadomości (`MessageNotifier.kt`); `false` – system go nie pokazał.
    pub fn show_message(app: &AppHandle, id: i32, note: &super::MessageNote<'_>) -> bool {
        let Some(handle) = plugin(app) else {
            return false;
        };
        let avatar = note
            .avatar
            .as_ref()
            .and_then(|p| p.to_str())
            .unwrap_or_default();
        handle
            .run_mobile_plugin::<Shown>(
                "showMessage",
                serde_json::json!({
                    "id": id,
                    "title": note.title,
                    "sender": note.sender,
                    "text": note.text,
                    "avatar": avatar,
                    "room": note.room,
                    "showContent": note.show_content,
                }),
            )
            .is_ok_and(|r| r.shown)
    }

    /// Powiadomienie o przychodzącej rozmowie (`CallNotifier.kt`).
    pub fn show_call(app: &AppHandle, name: &str, video: bool, avatar: Option<std::path::PathBuf>) {
        if let Some(handle) = plugin(app) {
            let args = serde_json::json!({
                "name": name,
                "video": video,
                "avatar": avatar.as_ref().and_then(|p| p.to_str()).unwrap_or_default(),
            });
            std::thread::spawn(move || {
                let _ = handle.run_mobile_plugin::<serde_json::Value>("showCall", args);
            });
        }
    }

    /// Okno na zablokowanym ekranie na czas rozmowy.
    pub fn call_on_lock_screen(app: &AppHandle, on: bool) {
        if let Some(handle) = plugin(app) {
            std::thread::spawn(move || {
                let _ = handle.run_mobile_plugin::<serde_json::Value>(
                    "setCallScreen",
                    serde_json::json!({ "enabled": on }),
                );
            });
        }
    }

    /// Zdejmuje powiadomienie o przychodzącej rozmowie.
    pub fn cancel_call(app: &AppHandle) {
        if let Some(handle) = plugin(app) {
            std::thread::spawn(move || {
                let _ = handle.run_mobile_plugin::<serde_json::Value>("cancelCall", ());
            });
        }
    }

    /// Zdejmuje powiadomienie rozmowy.
    pub fn cancel_message(app: &AppHandle, id: i32) {
        if let Some(handle) = plugin(app) {
            std::thread::spawn(move || {
                let _ = handle.run_mobile_plugin::<serde_json::Value>(
                    "cancelMessage",
                    serde_json::json!({ "id": id }),
                );
            });
        }
    }

    /// Komunikat programu w powiadomieniu rozmowy (np. odpowiedź niewysłana).
    pub fn message_notice(app: &AppHandle, id: i32, text: &str) {
        if let Some(handle) = plugin(app) {
            let text = text.to_owned();
            std::thread::spawn(move || {
                let _ = handle.run_mobile_plugin::<serde_json::Value>(
                    "messageNotice",
                    serde_json::json!({ "id": id, "text": text }),
                );
            });
        }
    }

    #[derive(serde::Deserialize)]
    struct Battery {
        unrestricted: bool,
    }

    /// Kolory pasów pod paskami systemu (`MainActivity.setBarColors`); `None` – wygląd motywu.
    pub fn set_bars(app: &AppHandle, colors: Option<(i32, i32)>) {
        if let Some(handle) = plugin(app) {
            std::thread::spawn(move || {
                let args = match colors {
                    Some((top, bottom)) => serde_json::json!({ "top": top, "bottom": bottom }),
                    None => serde_json::json!({ "reset": true }),
                };
                let _ = handle.run_mobile_plugin::<serde_json::Value>("setBarColors", args);
            });
        }
    }

    /// Obsługa Wstecz programu włączona albo nie (`MainActivity.setBackEnabled`).
    pub fn set_back(app: &AppHandle, enabled: bool) {
        if let Some(handle) = plugin(app) {
            std::thread::spawn(move || {
                let _ = handle.run_mobile_plugin::<serde_json::Value>(
                    "setBackEnabled",
                    serde_json::json!({ "enabled": enabled }),
                );
            });
        }
    }

    /// Kolory dynamiczne systemu (`light_accent` → `#rrggbb`); puste przed Androidem 12. Nie z głównego wątku.
    pub fn system_colors(app: &AppHandle) -> Option<std::collections::HashMap<String, String>> {
        plugin(app)?.run_mobile_plugin("systemColors", ()).ok()
    }

    pub fn battery_unrestricted(app: &AppHandle) -> Option<bool> {
        plugin(app)?
            .run_mobile_plugin::<Battery>("batteryStatus", ())
            .ok()
            .map(|b| b.unrestricted)
    }

    pub fn write_content(app: &AppHandle, uri: &str, text: &str) -> Result<(), String> {
        plugin(app)
            .ok_or_else(|| tr!("brak wtyczki systemu"))?
            .run_mobile_plugin::<serde_json::Value>(
                "writeContent",
                serde_json::json!({ "uri": uri, "text": text }),
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    #[derive(serde::Deserialize)]
    pub struct ContentFile {
        pub name: String,
        pub data: String,
    }

    /// Teksty Kotlina w języku programu (`Texts.kt` zapisuje je dla usług działających bez rdzenia).
    pub fn set_texts(app: &AppHandle) {
        if let Some(p) = plugin(app) {
            let texts = serde_json::json!(crate::android_texts::translated()).to_string();
            let _ = p.run_mobile_plugin::<serde_json::Value>(
                "setTexts",
                serde_json::json!({ "texts": texts }),
            );
        }
    }

    pub fn read_content(app: &AppHandle, uri: &str, max: usize) -> Result<ContentFile, String> {
        plugin(app)
            .ok_or_else(|| tr!("brak wtyczki systemu"))?
            .run_mobile_plugin::<ContentFile>(
                "readContent",
                serde_json::json!({ "uri": uri, "max": max }),
            )
            .map_err(|e| e.to_string())
    }

    #[derive(serde::Deserialize)]
    struct Published {
        uri: String,
    }

    fn call(
        app: &AppHandle,
        cmd: &str,
        target: &str,
        name: &str,
    ) -> Result<serde_json::Value, String> {
        plugin(app)
            .ok_or_else(|| tr!("brak wtyczki systemu"))?
            .run_mobile_plugin::<serde_json::Value>(
                cmd,
                serde_json::json!({ "target": target, "name": name }),
            )
            .map_err(|e| e.to_string())
    }

    pub fn publish_download(app: &AppHandle, path: &str, name: &str) -> Result<String, String> {
        let v = call(app, "publishDownload", path, name)?;
        serde_json::from_value::<Published>(v)
            .map(|p| p.uri)
            .map_err(|e| e.to_string())
    }

    pub fn open_file(app: &AppHandle, target: &str, name: &str) -> Result<(), String> {
        call(app, "openFile", target, name).map(|_| ())
    }

    pub fn open_downloads(app: &AppHandle) -> Result<(), String> {
        plugin(app)
            .ok_or_else(|| tr!("brak wtyczki systemu"))?
            .run_mobile_plugin::<serde_json::Value>("openDownloads", ())
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    pub fn battery_request(app: &AppHandle) {
        if let Some(p) = plugin(app) {
            let _ = p.run_mobile_plugin::<serde_json::Value>("batteryRequest", ());
        }
    }
}

/// Android: podaje kodowi Kotlin teksty w języku programu; na komputerach nic. Po [`crate::i18n::init`].
pub fn android_texts(app: &AppHandle) {
    #[cfg(target_os = "android")]
    android::set_texts(app);
    #[cfg(not(target_os = "android"))]
    let _ = app;
}

/// Android: zapis tekstu do dokumentu dostawcy treści (`content://` z okna „Zapisz jako”) przez
/// system (`ConnectionPlugin.kt`, `writeContent`). Na komputerach – błąd (tam okno daje ścieżkę).
pub fn write_content_uri(app: &AppHandle, uri: &str, text: &str) -> Result<(), String> {
    check_content_write(uri, text)?;
    #[cfg(target_os = "android")]
    {
        android::write_content(app, uri, text)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err(tr!("zapis do tego miejsca nie jest obsługiwany"))
    }
}

/// Android: odczyt dokumentu dostawcy treści (`content://` z okna „Otwórz”) przez system
/// (`ConnectionPlugin.kt`, `readContent`): nazwa i treść w base64 (najwyżej `max` bajtów – sprawdza
/// też wywołujący). Na komputerach – błąd (tam okno daje ścieżkę).
pub fn read_content_uri(
    app: &AppHandle,
    uri: &str,
    max: usize,
) -> Result<(String, String), String> {
    check_content_uri(uri)?;
    #[cfg(target_os = "android")]
    {
        let f = android::read_content(app, uri, max)?;
        Ok((f.name, f.data))
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, max);
        Err(tr!("odczyt z tego miejsca nie jest obsługiwany"))
    }
}

/// Android: odebrany plik do systemowych Pobranych (`ConnectionPlugin.kt`, `publishDownload`). Zwraca adres
/// `content://` pliku w Pobranych albo `None`, gdy plik zostaje w katalogu programu (Android 7–9, inne systemy).
pub fn publish_download(app: &AppHandle, path: &str, name: &str) -> Result<Option<String>, String> {
    #[cfg(target_os = "android")]
    {
        let uri = android::publish_download(app, path, name)?;
        if uri.is_empty() {
            return Ok(None);
        }
        check_content_uri(&uri)?;
        Ok(Some(uri))
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, path, name);
        Ok(None)
    }
}

/// Android: odebrany plik (ścieżka programu albo `content://` z [`publish_download`]) w programie systemu.
#[cfg(target_os = "android")]
pub fn open_received(app: &AppHandle, target: &str, name: &str) -> Result<(), String> {
    if target.starts_with("content://") {
        check_content_uri(target)?;
    }
    android::open_file(app, target, name)
}

/// Android: systemowe Pobrane („Folder odebranych”, „Otwórz lokalizację pliku”).
#[cfg(target_os = "android")]
pub fn open_downloads(app: &AppHandle) -> Result<(), String> {
    android::open_downloads(app)
}

/// Granica danych: adres pliku od systemu – `content://` z dostawcą, bez znaków sterujących, rozsądnej długości.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn check_content_uri(uri: &str) -> Result<(), String> {
    let provider = uri.strip_prefix("content://").unwrap_or("");
    if provider.is_empty()
        || provider.starts_with('/')
        || uri.len() > 2048
        || uri.chars().any(char::is_control)
    {
        return Err(tr!("nieprawidłowy adres pliku od systemu"));
    }
    Ok(())
}

/// Najwięcej danych zapisywanych przez dostawcę treści (eksport kontaktów).
const MAX_CONTENT_WRITE: usize = 8 * 1024 * 1024;

/// Granica danych zapisu przez dostawcę treści: tylko `content://` z dostawcą, rozsądne rozmiary.
fn check_content_write(uri: &str, text: &str) -> Result<(), String> {
    let provider = uri.strip_prefix("content://").unwrap_or("");
    if provider.is_empty() || provider.starts_with('/') || uri.len() > 2048 {
        return Err(tr!("nieprawidłowe miejsce zapisu"));
    }
    if text.len() > MAX_CONTENT_WRITE {
        return Err(tr!("za dużo danych"));
    }
    Ok(())
}

/// Plugin usługi połączenia w tle (tylko Android).
#[cfg(target_os = "android")]
pub fn connection_plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    android::init()
}

/// Treść stałego powiadomienia usługi połączenia według stanu kont; `None` – żadne konto nie łączy
/// się, nie jest połączone ani nie czeka na ponowienie (usługa niepotrzebna).
pub fn background_text<'a>(states: impl IntoIterator<Item = &'a ConnState>) -> Option<String> {
    let (mut online, mut connecting, mut retrying) = (0usize, 0usize, 0usize);
    for s in states {
        match s {
            ConnState::Online { .. } => online += 1,
            ConnState::Connecting => connecting += 1,
            ConnState::Retrying { .. } => retrying += 1,
            ConnState::Offline | ConnState::AuthFailed { .. } => {}
        }
    }
    let total = online + connecting + retrying;
    if total == 0 {
        return None;
    }
    Some(match (online, retrying) {
        (o, _) if o == total && total == 1 => {
            tr!("Połączono – rozmowy docierają także w tle")
        }
        (o, _) if o == total => trn!(
            o,
            "Połączono {n} konto – rozmowy docierają także w tle",
            "Połączono {n} konta – rozmowy docierają także w tle",
            "Połączono {n} kont – rozmowy docierają także w tle"
        ),
        // Krótko – zwinięte powiadomienie mieści ok. 40 znaków.
        (o, r) if o > 0 && r > 0 => trn!(
            total - o,
            "Połączono {online} z {total} kont, {n} ponawia próbę",
            "Połączono {online} z {total} kont, {n} ponawiają próbę",
            "Połączono {online} z {total} kont, {n} ponawia próbę",
            online = o,
            total = total
        ),
        (o, _) if o > 0 => trn!(
            total - o,
            "Połączono {online} z {total} kont, {n} łączy się",
            "Połączono {online} z {total} kont, {n} łączą się",
            "Połączono {online} z {total} kont, {n} łączy się",
            online = o,
            total = total
        ),
        (_, 0) => tr!("Łączenie…"),
        _ => tr!("Brak połączenia – ponawianie próby"),
    })
}

/// Android: utrzymuj program w tle, dopóki któreś konto łączy się, jest połączone albo czeka na
/// ponowienie (`status` – treść stałego powiadomienia, [`background_text`]). Na komputerach nic nie
/// robi. Przy koncie sieci lokalnej (`protocol.lan`) także blokada multicast Wi-Fi – bez niej
/// telefon odrzuca rozgłoszenia, zwłaszcza przy zgaszonym ekranie.
pub fn set_background_connection(app: &AppHandle, status: Option<String>) {
    #[cfg(target_os = "android")]
    {
        // Lista kont poza blokadą modelu – `uses_lan` czyta stan programu i wtyczki.
        let active = app.state::<crate::net::Net>().model().active_accounts();
        let lan = active.iter().any(|a| crate::protocols::uses_lan(app, a.0));
        android::set(app, status, lan);
    }
    #[cfg(not(target_os = "android"))]
    let _ = (app, status);
}

/// Android: powiadomienia push potrzebne (bramka w ustawieniach) – rejestracja w dystrybutorze
/// UnifiedPush, inaczej wyrejestrowanie. Na komputerach nic nie robi.
pub fn set_push(app: &AppHandle, enabled: bool) {
    #[cfg(target_os = "android")]
    android::set_push(app, enabled);
    #[cfg(not(target_os = "android"))]
    let _ = (app, enabled);
}

/// Android: kanał powiadomień push z systemu (po wczytaniu stanu programu).
pub fn push_attach(app: &AppHandle) {
    #[cfg(target_os = "android")]
    android::push_attach(app);
    #[cfg(not(target_os = "android"))]
    let _ = app;
}

#[derive(Serialize)]
pub struct Background {
    /// Ustawienie dotyczy tego systemu (Android).
    supported: bool,
    /// System nie usypia programu (wyjątek od optymalizacji baterii).
    unrestricted: bool,
    /// Powiadomienia push: bramka, dystrybutor, tryb kont.
    push: crate::push::Status,
}

/// Ustawienia → Ogólne → „Działanie w tle” (Android): czy program ma wyjątek od oszczędzania baterii.
#[tauri::command]
pub async fn background_status(app: AppHandle) -> Background {
    #[cfg(target_os = "android")]
    {
        let unrestricted = android::battery_unrestricted(&app);
        Background {
            supported: unrestricted.is_some(),
            unrestricted: unrestricted.unwrap_or(false),
            push: crate::push::status(&app),
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        Background {
            supported: crate::platform::test_phone(),
            unrestricted: false,
            push: crate::push::status(&app),
        }
    }
}

/// Systemowe pytanie o wyjątek od oszczędzania baterii (bez danych wejściowych; Kotlin ogranicza
/// częstotliwość).
#[tauri::command]
pub async fn background_request(app: AppHandle) {
    #[cfg(target_os = "android")]
    android::battery_request(&app);
    #[cfg(not(target_os = "android"))]
    let _ = app;
}

// ---------------------------------------------------------------- wygląd systemowy: przezroczystość Fluent

/// Przezroczystość okien, którą daje system (tylko Windows; wzór – AQQ-RS `apply_fluent`, MIT).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct FluentSupport {
    /// Windows 10 1809 (kompilacja 17763) i nowszy.
    pub acrylic: bool,
    /// Windows 11 (22000).
    pub mica: bool,
    /// Windows 11 22H2 (22621).
    pub mica_alt: bool,
    /// Acrylic starego rodzaju (Windows 10, kompilacje przed 22523): system nie zabarwia tła, więc ciemny
    /// obiekt za oknem przebija przez nie w pełni – zabarwienie daje program (`acrylic_tint`).
    pub acrylic_untinted: bool,
}

impl FluentSupport {
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub fn from_build(build: u32) -> Self {
        Self {
            acrylic: build >= 17763,
            mica: build >= 22000,
            mica_alt: build >= 22621,
            acrylic_untinted: (17763..22523).contains(&build),
        }
    }
}

/// Zabarwienie Acrylic na Windows 10 (RGBA) według motywu systemu – kolor tła okna w przybliżeniu jak
/// Acrylic Windows 11, krycie ~75 %, żeby tekst systemu był czytelny na każdym podkładzie.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn acrylic_tint(dark: bool) -> (u8, u8, u8, u8) {
    if dark {
        (32, 32, 32, 192)
    } else {
        (243, 243, 243, 192)
    }
}

/// Numer kompilacji z wyniku `ver` („Microsoft Windows [Version 10.0.22631.4460]”); `None` – nie ma.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn parse_windows_build(ver: &str) -> Option<u32> {
    let start = ver.find("Version ").map(|i| i + "Version ".len())?;
    let version: String = ver[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    version.split('.').nth(2)?.parse().ok()
}

/// Co potrafi system, na którym działa program (sprawdzane raz).
pub fn fluent_support() -> FluentSupport {
    #[cfg(target_os = "windows")]
    {
        static SUPPORT: std::sync::OnceLock<FluentSupport> = std::sync::OnceLock::new();
        *SUPPORT.get_or_init(|| {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW – bez migającego okna konsoli.
            let out = std::process::Command::new("cmd")
                .args(["/C", "ver"])
                .creation_flags(0x0800_0000)
                .output();
            let build = out
                .ok()
                .and_then(|o| parse_windows_build(&String::from_utf8_lossy(&o.stdout)))
                .unwrap_or(0);
            FluentSupport::from_build(build)
        })
    }
    #[cfg(not(target_os = "windows"))]
    {
        FluentSupport::default()
    }
}

/// Efekt do nałożenia: tylko przy wyglądzie systemowym; czego system nie ma – najbliższy słabszy
/// (Mica Alt → Mica → Acrylic) albo żaden.
pub fn effective_fluent(a: &AppearanceSettings, sup: FluentSupport) -> Fluent {
    if !a.system {
        return Fluent::None;
    }
    let mut want = a.fluent;
    if want == Fluent::MicaAlt && !sup.mica_alt {
        want = Fluent::Mica;
    }
    if want == Fluent::Mica && !sup.mica {
        want = Fluent::Acrylic;
    }
    if want == Fluent::Acrylic && !sup.acrylic {
        want = Fluent::None;
    }
    want
}

/// Styl kontrolek wyglądu systemowego (`data-hk-style`, `system.css`).
fn style_for(os: &str, desktop: &str) -> &'static str {
    let kde = desktop.split(':').any(|d| d.eq_ignore_ascii_case("KDE"));
    match os {
        "windows" => "fluent",
        "android" => "material",
        "linux" if kde => "breeze",
        "linux" => "adwaita",
        _ => "",
    }
}

/// Styl bieżącego systemu; w teście okna (osobny katalog danych) `HEJKA_TEST_SYSTEM_STYLE` podaje inny.
pub fn system_style() -> &'static str {
    static STYLE: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
    STYLE.get_or_init(|| {
        let env = |k: &str| std::env::var(k).unwrap_or_default();
        if !env("HEJKA_DATA_DIR").is_empty() {
            let test = env("HEJKA_TEST_SYSTEM_STYLE");
            if let Some(s) = ["breeze", "adwaita", "fluent", "material"]
                .into_iter()
                .find(|s| *s == test)
            {
                return s;
            }
        }
        style_for(std::env::consts::OS, &env("XDG_CURRENT_DESKTOP"))
    })
}

/// Efekt według bieżących ustawień.
pub fn current_fluent<R: Runtime>(app: &AppHandle<R>) -> Fluent {
    let appearance = app.state::<crate::state::AppState>().settings().appearance;
    effective_fluent(&appearance, fluent_support())
}

/// Nakłada efekt na okno; efekt, który się nie ustawi, zostawia okno bez efektu (tło WebView
/// przezroczyste – przezroczysta ramka skórki i jej cień, `skin.frame_transparent`).
pub fn apply_fluent<R: Runtime>(w: &WebviewWindow<R>, mode: Fluent) {
    #[cfg(target_os = "windows")]
    {
        use tauri::window::{Color, Effect, EffectsBuilder};
        let effect = match mode {
            Fluent::None => None,
            Fluent::Mica => Some(Effect::Mica),
            Fluent::Acrylic => Some(Effect::Acrylic),
            Fluent::MicaAlt => Some(Effect::Tabbed),
        };
        let applied = effect.is_some_and(|ef| {
            let mut fx = EffectsBuilder::new().effect(ef);
            if ef == Effect::Acrylic && fluent_support().acrylic_untinted {
                let dark = matches!(w.theme(), Ok(tauri::Theme::Dark));
                let (r, g, b, a) = acrylic_tint(dark);
                fx = fx.color(Color(r, g, b, a));
            }
            w.set_effects(fx.build()).is_ok()
                && w.set_background_color(Some(Color(0, 0, 0, 0))).is_ok()
        });
        if !applied {
            let _ = w.set_effects(None);
            // Bez efektu: warstwa okna – domyślna (tao nic nie maluje), a WebView zostaje przezroczysty
            // jak po budowie okna (`transparent(true)`). `set_background_color(None)` na oknie z WebView
            // daje WebView2 nieprzezroczystą biel (tauri-runtime-wry: `unwrap_or((255, 255, 255, 255))`),
            // która zakrywała przezroczysty margines cienia i zaokrąglenia ramki skórki – ramka wyglądała
            // na odsuniętą od krawędzi okna. Nieprzezroczyste tło `<html>` skórki i tak zakrywa okno.
            let webview: &tauri::Webview<R> = w.as_ref();
            let _ = webview.window().set_background_color(None);
            let _ = webview.set_background_color(Some(Color(0, 0, 0, 0)));
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (w, mode);
}

/// Rozmycie tła za oknami: w wyglądzie systemowym według ustawień, przy skórce – pod jej przezroczystą ramką.
#[cfg(target_os = "linux")]
fn blur_area<R: Runtime>(app: &AppHandle<R>) -> Option<crate::blur::Area> {
    let a = app.state::<crate::state::AppState>().settings().appearance;
    if a.system {
        return a.blur.then_some(crate::blur::Area::Window);
    }
    (framed() && GLASS.load(std::sync::atomic::Ordering::Relaxed)).then(|| {
        crate::blur::Area::Frame {
            shadow: frame_shadow().cast_signed(),
        }
    })
}

#[cfg(target_os = "linux")]
fn sync_blur<R: Runtime>(app: &AppHandle<R>) {
    let area = blur_area(app);
    let _ = app.run_on_main_thread(move || crate::blur::set(area));
}

/// Czy system rozmywa tło okien na życzenie programu (Linux, `blur.rs`).
pub fn blur_support() -> bool {
    #[cfg(target_os = "linux")]
    {
        crate::blur::supported()
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// Po zmianie ustawień wyglądu – we wszystkich otwartych oknach.
pub fn apply_appearance<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(target_os = "linux")]
    sync_blur(app);
    let mode = current_fluent(app);
    for w in app.webview_windows().values() {
        apply_fluent(w, mode);
    }
}

/// Liczba nieprzeczytanych dla systemu: plakietka powiadomienia na Androidzie (etap 11 D);
/// na komputerach – zasobnik i tytuł okna listy (`tray.rs`, `main.js`).
pub fn set_unread_badge(app: &AppHandle, messages: u32, events: usize) {
    let _ = (app, messages, events);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dmabuf_off_only_in_appimage_without_user_choice() {
        use std::ffi::OsStr;
        let img = Some(OsStr::new("/home/u/Hejka-IM.AppImage"));
        assert!(needs_dmabuf_off(img, None));
        // Wybór użytkownika (także 0 albo pusty) zostaje.
        assert!(!needs_dmabuf_off(img, Some(OsStr::new("0"))));
        assert!(!needs_dmabuf_off(img, Some(OsStr::new(""))));
        // Bez AppImage (deb, rpm, tar.gz) – bez zmian.
        assert!(!needs_dmabuf_off(None, None));
        assert!(!needs_dmabuf_off(Some(OsStr::new("")), None));
    }

    #[test]
    fn bar_colors_only_hex_rgb() {
        assert_eq!(bar_color("#1a1f30"), Some(0x1a1f30));
        assert_eq!(bar_color("#FFFFFF"), Some(0xffffff));
        for bad in [
            "",
            "1a1f30",
            "#1a1f3",
            "#1a1f300",
            "#1a1g30",
            "rgb(1,2,3)",
            "#+1a1f3",
            "# 1a1f3",
        ] {
            assert_eq!(bar_color(bad), None, "{bad}");
        }
    }

    #[test]
    fn opening_size_scaled_and_bounded() {
        // Skala, zaokrąglenie; granica 90% ekranu; nie mniej niż najmniejszy rozmiar.
        assert_eq!(
            opening_size((460.0, 336.0), (300.0, 200.0), 1.25, None),
            (575.0, 420.0)
        );
        // Za duże na ekran – zmniejszone z zachowaniem proporcji (szerokość 921 = 90% z 1024).
        assert_eq!(
            opening_size((895.0, 523.0), (780.0, 500.0), 1.25, Some((1024.0, 600.0))),
            (921.0, 538.0)
        );
        // Okno rozmów 16:9 przy domyślnej skali; w teście okien ze skalą wzoru – rozmiar wzoru.
        let b = base_size("chat", (460.0, 336.0), WINDOW_SCALE);
        let (w, h) = opening_size(b, (300.0, 200.0), WINDOW_SCALE, None);
        assert_eq!((w, h), (1200.0, 675.0));
        assert!((w / h - 16.0 / 9.0).abs() < 0.01);
        let (w, h) = opening_size(b, (300.0, 200.0), WINDOW_SCALE, Some((1280.0, 500.0)));
        assert!((w / h - 16.0 / 9.0).abs() < 0.01 && h <= 450.0);
        assert_eq!(base_size("chat", (460.0, 336.0), 1.0), (460.0, 336.0));
        assert_eq!(
            base_size("vcard", (678.0, 430.0), WINDOW_SCALE),
            (678.0, 430.0)
        );
        assert_eq!(
            opening_size((895.0, 523.0), (780.0, 600.0), 1.25, Some((800.0, 500.0))),
            (780.0, 600.0)
        );
        // Rozmiar zapisany przed zmianą domyślnych ustępuje większemu; nowszy i większy – zostaje.
        let g = |width, height, rev| hejka_core::settings::WindowGeometry {
            width,
            height,
            rev,
            ..Default::default()
        };
        let now = (1200.0, 675.0);
        assert!(outdated(&g(864, 486, 0), now));
        assert!(!outdated(&g(864, 486, 1), now));
        assert!(!outdated(&g(700, 900, 0), now));
        use std::ffi::OsStr;
        let d = Some(OsStr::new("/tmp/dane"));
        assert_eq!(test_window_scale_from(Some(OsStr::new("1")), d), Some(1.0));
        assert_eq!(test_window_scale_from(Some(OsStr::new("1")), None), None);
        assert_eq!(test_window_scale_from(Some(OsStr::new("9")), d), None);
        assert_eq!(test_window_scale_from(Some(OsStr::new("x")), d), None);
    }

    #[test]
    fn test_phone_needs_exact_flag_and_data_dir() {
        use std::ffi::OsStr;
        let d = Some(OsStr::new("/tmp/dane"));
        assert!(test_phone_from(Some(OsStr::new("1")), d));
        // Bez osobnego katalogu danych (zwykłe uruchomienie) – nigdy.
        assert!(!test_phone_from(Some(OsStr::new("1")), None));
        assert!(!test_phone_from(
            Some(OsStr::new("1")),
            Some(OsStr::new(""))
        ));
        for v in ["", "0", "tak", "1 ", "true"] {
            assert!(!test_phone_from(Some(OsStr::new(v)), d), "{v:?}");
        }
        assert!(!test_phone_from(None, d));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn snapped_windows_fill_half_or_quarter() {
        let area = (0, 30, 1920, 1050);
        for on in [
            (0, 30, 960, 1050),
            (960, 30, 960, 1050),
            (0, 30, 700, 1050),
            (0, 30, 1920, 525),
            (961, 554, 959, 526),
        ] {
            assert!(snapped(on, area), "{on:?}");
        }
        for off in [
            (0, 30, 1920, 1050),
            (0, 30, 305, 630),
            (300, 30, 960, 1050),
            (960, 300, 960, 525),
            (0, 0, 960, 1080),
            (0, 30, 0, 0),
        ] {
            assert!(!snapped(off, area), "{off:?}");
        }
    }

    #[test]
    fn invoke_bytes_raw_and_android_json() {
        use serde_json::json;
        use tauri::ipc::InvokeBody;
        let raw = InvokeBody::Raw(vec![1, 2, 255]);
        assert_eq!(&*invoke_bytes(&raw, 10).unwrap(), &[1, 2, 255]);
        let arr = InvokeBody::Json(json!([137, 80, 78, 71]));
        assert_eq!(&*invoke_bytes(&arr, 10).unwrap(), &[137, 80, 78, 71]);
        let obj = InvokeBody::Json(json!({"1": 2, "0": 1}));
        assert_eq!(&*invoke_bytes(&obj, 10).unwrap(), &[1, 2]);
        // Wartości spoza bajtu, dziury w indeksach, za dużo danych, inna treść – błąd.
        assert!(invoke_bytes(&InvokeBody::Json(json!([1, 256])), 10).is_err());
        assert!(invoke_bytes(&InvokeBody::Json(json!([1, -1])), 10).is_err());
        assert!(invoke_bytes(&InvokeBody::Json(json!({"0": 1, "2": 3})), 10).is_err());
        assert!(invoke_bytes(&InvokeBody::Json(json!([1, 2, 3])), 2).is_err());
        assert!(invoke_bytes(&InvokeBody::Raw(vec![0; 3]), 2).is_err());
        assert!(invoke_bytes(&InvokeBody::Json(json!("tekst")), 10).is_err());
        assert!(invoke_bytes(&InvokeBody::Json(json!({})), 10).is_err());
        // Base64 z okna na Androidzie: poprawny, uszkodzony, za duży.
        let b64 = InvokeBody::Json(json!({"b64": "AQL/"}));
        assert_eq!(&*invoke_bytes(&b64, 10).unwrap(), &[1, 2, 255]);
        assert!(invoke_bytes(&InvokeBody::Json(json!({"b64": "**"})), 10).is_err());
        assert!(invoke_bytes(&InvokeBody::Json(json!({"b64": 5})), 10).is_err());
        assert!(invoke_bytes(&InvokeBody::Json(json!({"b64": "AAAAAAAAAAAAAAAA"})), 2).is_err());
    }

    /// Uprawnienia ramki (przeciąganie, zmiana rozmiaru, min / max) mają tylko okna programu z ramką –
    /// nie dymek ani ekran powitalny; okna spoza programu (np. podglądu, wtyczek) nie są na liście.
    #[test]
    fn frame_permissions_only_for_program_windows() {
        let caps: serde_json::Value =
            serde_json::from_str(include_str!("../capabilities/frame.json")).unwrap();
        let all: serde_json::Value =
            serde_json::from_str(include_str!("../capabilities/default.json")).unwrap();
        let labels = |v: &serde_json::Value| -> Vec<String> {
            v["windows"]
                .as_array()
                .unwrap()
                .iter()
                .map(|w| w.as_str().unwrap().to_owned())
                .collect()
        };
        let program = labels(&all);
        let framed = labels(&caps);
        for l in &framed {
            assert!(program.contains(l), "{l} spoza okien programu");
            assert!(has_frame(l), "{l} nie ma ramki");
        }
        for l in &program {
            assert_eq!(framed.contains(l), has_frame(l), "{l}");
        }
        let perms: Vec<&str> = caps["permissions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p.as_str().unwrap())
            .collect();
        assert!(perms.iter().all(|p| p.starts_with("core:window:allow-")));
        assert!(
            !perms
                .iter()
                .any(|p| p.contains("set-decorations") || p.contains("destroy"))
        );
    }

    #[test]
    fn window_frames_follow_the_pattern() {
        let f = |l| {
            let f = frame_of(l);
            (f.resizable, f.minimizable, f.maximizable)
        };
        assert_eq!(f("main"), (true, false, false));
        for l in ["chat", "archive", "console", "search", "plugin-x"] {
            assert_eq!(f(l), (true, true, true), "{l}");
        }
        for l in ["settings", "disco"] {
            assert_eq!(f(l), (false, true, false), "{l}");
        }
        for l in [
            "appearance",
            "addon-install",
            "vcard",
            "blocked",
            "omemo",
            "location",
            "room-join",
            "room-create",
            "room-config",
            "cert",
            "register",
            "favorites",
            "adhoc",
            "impexp",
            "tasks",
            "plugin-dialog",
        ] {
            assert_eq!(f(l), (false, false, false), "{l}");
        }
    }

    #[test]
    fn windows_build_is_read_from_ver() {
        assert_eq!(
            parse_windows_build("\r\nMicrosoft Windows [Version 10.0.22631.4460]\r\n"),
            Some(22631)
        );
        assert_eq!(
            parse_windows_build("Microsoft Windows [Version 10.0.19045.5131]"),
            Some(19045)
        );
        assert_eq!(
            parse_windows_build("Microsoft Windows [Wersja 10.0.19045]"),
            None
        );
        assert_eq!(parse_windows_build("Version 10.0"), None);
        assert_eq!(parse_windows_build(""), None);
    }

    #[test]
    fn acrylic_is_tinted_only_where_the_system_does_not_tint_it() {
        // Windows 10 22H2, 1809 – bez zabarwienia systemu; Windows 11 21H2 (22000) – jeszcze stary
        // Acrylic; 22523 i nowsze – zabarwia system; przed 1809 – Acrylic nie ma wcale.
        for build in [19045, 17763, 22000] {
            assert!(FluentSupport::from_build(build).acrylic_untinted, "{build}");
        }
        for build in [22523, 22631, 17134, 0] {
            assert!(
                !FluentSupport::from_build(build).acrylic_untinted,
                "{build}"
            );
        }
        // Krycie wystarczające dla czytelności, jasny i ciemny motyw różnią się kolorem.
        let (light, dark) = (acrylic_tint(false), acrylic_tint(true));
        assert!(light.3 >= 160 && dark.3 >= 160);
        assert!(light.0 > 200 && dark.0 < 60);
    }

    #[test]
    fn fluent_falls_back_to_what_the_system_has() {
        let on = |fluent| AppearanceSettings {
            system: true,
            fluent,
            ..AppearanceSettings::default()
        };
        let w11 = FluentSupport::from_build(22631);
        let w11_21h2 = FluentSupport::from_build(22000);
        let w10 = FluentSupport::from_build(19045);
        let other = FluentSupport::default();
        assert_eq!(effective_fluent(&on(Fluent::MicaAlt), w11), Fluent::MicaAlt);
        assert_eq!(
            effective_fluent(&on(Fluent::MicaAlt), w11_21h2),
            Fluent::Mica
        );
        assert_eq!(effective_fluent(&on(Fluent::Mica), w10), Fluent::Acrylic);
        assert_eq!(effective_fluent(&on(Fluent::MicaAlt), w10), Fluent::Acrylic);
        assert_eq!(effective_fluent(&on(Fluent::Acrylic), w10), Fluent::Acrylic);
        for f in [Fluent::Mica, Fluent::Acrylic, Fluent::MicaAlt, Fluent::None] {
            assert_eq!(effective_fluent(&on(f), other), Fluent::None);
            // Skórka włączona – nigdy przezroczystości.
            let skin = AppearanceSettings {
                system: false,
                fluent: f,
                ..AppearanceSettings::default()
            };
            assert_eq!(effective_fluent(&skin, w11), Fluent::None);
        }
    }

    #[test]
    fn view_stack_moves_known_views_up_and_drops_the_oldest() {
        let v = Views::default();
        assert_eq!(v.push("settings"), None);
        assert_eq!(v.push("chat"), None);
        assert_eq!(v.push("settings"), None);
        assert_eq!(v.top().as_deref(), Some("settings"));
        assert!(v.contains("chat"));
        for i in 0..MAX_VIEWS - 2 {
            assert_eq!(v.push(&format!("w{i}")), None);
        }
        assert_eq!(v.push("ostatni").as_deref(), Some("chat"));
        assert!(!v.contains("chat"));
        assert!(v.remove("settings"));
        assert!(!v.remove("settings"));
        // Strona okna głównego od nowa: stos pusty, każdy widok do zamknięcia; potem otwarcie – od zera.
        let left = v.clear();
        assert_eq!(left.len(), MAX_VIEWS - 1);
        assert_eq!(left.last().map(String::as_str), Some("ostatni"));
        assert!(v.clear().is_empty());
        assert!(!v.contains("ostatni"));
        assert_eq!(v.push("chat"), None);
        assert_eq!(v.top().as_deref(), Some("chat"));
    }

    #[test]
    fn content_write_checks_target_and_size() {
        assert!(check_content_write("content://a.b/document/1", "a").is_ok());
        assert!(check_content_write("file:///tmp/x", "a").is_err());
        assert!(check_content_write("content:///x", "a").is_err());
        let long = format!("content://a/{}", "x".repeat(2048));
        assert!(check_content_write(&long, "a").is_err());
        let big = "x".repeat(MAX_CONTENT_WRITE + 1);
        assert_eq!(
            check_content_write("content://a/b", &big).unwrap_err(),
            "za dużo danych"
        );
    }

    #[test]
    fn content_uri_from_system_is_checked() {
        assert!(check_content_uri("content://media/external/downloads/12").is_ok());
        assert!(check_content_uri("file:///data/x").is_err());
        assert!(check_content_uri("content:///x").is_err());
        assert!(check_content_uri("content://").is_err());
        assert!(check_content_uri("content://a/b\n").is_err());
        assert!(check_content_uri(&format!("content://a/{}", "x".repeat(2048))).is_err());
    }

    #[test]
    fn notification_ids_map_to_chats_once() {
        let mut t = Taps::default();
        let a = t.add(Some((1, "ola@hejka.test".into())));
        let b = t.add(None);
        assert!(a >= FIRST_TAP_ID && b == a + 1);
        // Własne powiadomienie bez rozmowy – znane (widok „Powiadomienia”), jednorazowo.
        assert_eq!(t.take(b), Some(None));
        assert_eq!(t.take(b), None);
        assert_eq!(t.take(-5), None);
        assert_eq!(t.take(a), Some(Some((1, "ola@hejka.test".into()))));
        assert_eq!(t.take(a), None);
        for i in 0..MAX_TAPS + 3 {
            t.add(Some((1, format!("k{i}@x"))));
        }
        assert_eq!(t.chats.len(), MAX_TAPS);
        t.next = i32::MAX;
        assert_eq!(t.add(None), FIRST_TAP_ID);
    }

    #[test]
    fn message_notifications_are_one_per_chat() {
        let mut t = Taps::default();
        let ola = (1, "ola@hejka.test".to_owned());
        let a = t.chat_id(ola.clone());
        assert_eq!(
            t.chat_id(ola.clone()),
            a,
            "kolejna wiadomość – to samo powiadomienie"
        );
        let b = t.chat_id((1, "ewa@hejka.test".into()));
        assert_ne!(a, b);
        // „Odpowiedz” nie zapomina rozmowy, przeczytanie w programie – tak.
        assert_eq!(t.chat_of(a), Some(ola.clone()));
        assert_eq!(t.chat_of(a), Some(ola.clone()));
        assert_eq!(t.chat_of(-1), None);
        assert_eq!(t.take_chat(&ola), Some(a));
        assert_eq!(t.take_chat(&ola), None);
        assert_eq!(t.chat_of(a), None);
        assert_ne!(t.chat_id(ola), a, "po przeczytaniu – nowe powiadomienie");
    }

    #[test]
    fn notification_actions_from_system_are_checked() {
        assert_eq!(
            parse_notify_action(r#"{"action":"reply","id":1000,"text":"  Hej  "}"#),
            Some(NotifyAction::Reply {
                id: 1000,
                text: "Hej".into()
            })
        );
        assert_eq!(
            parse_notify_action(r#"{"action":"read","id":1001}"#),
            Some(NotifyAction::Read { id: 1001 })
        );
        // Pusta odpowiedź, obca akcja, identyfikator spoza powiadomień rozmów, zły JSON, za długie.
        assert_eq!(
            parse_notify_action(r#"{"action":"reply","id":1000,"text":" "}"#),
            None
        );
        assert_eq!(parse_notify_action(r#"{"action":"reply","id":1000}"#), None);
        assert_eq!(
            parse_notify_action(r#"{"action":"delete","id":1000}"#),
            None
        );
        assert_eq!(parse_notify_action(r#"{"action":"read","id":1}"#), None);
        assert_eq!(
            parse_notify_action(r#"{"action":"read","id":"1000"}"#),
            None
        );
        assert_eq!(parse_notify_action("nie json"), None);
        // Akcje powiadomienia o przychodzącej rozmowie – bez identyfikatora rozmowy z listy.
        assert_eq!(
            parse_notify_action(r#"{"action":"call-answer","id":0}"#),
            Some(NotifyAction::Call { accept: true })
        );
        assert_eq!(
            parse_notify_action(r#"{"action":"call-decline","id":0}"#),
            Some(NotifyAction::Call { accept: false })
        );
        let long = format!(
            r#"{{"action":"reply","id":1000,"text":"{}"}}"#,
            "x".repeat(MAX_ACTION_JSON)
        );
        assert_eq!(parse_notify_action(&long), None);
    }

    #[test]
    fn system_style_follows_the_desktop() {
        assert_eq!(style_for("linux", "KDE"), "breeze");
        assert_eq!(style_for("linux", "ubuntu:GNOME"), "adwaita");
        assert_eq!(style_for("linux", ""), "adwaita");
        assert_eq!(style_for("windows", ""), "fluent");
        assert_eq!(style_for("android", "KDE"), "material");
        assert_eq!(style_for("macos", ""), "");
    }

    #[test]
    fn background_text_follows_account_states() {
        let online = ConnState::Online {
            jid: "a@b/c".into(),
        };
        let retry = ConnState::Retrying {
            reason: "x".into(),
            seconds: 4,
        };
        let t = |s: &[&ConnState]| background_text(s.iter().copied());
        assert_eq!(t(&[]), None);
        assert_eq!(
            t(&[
                &ConnState::Offline,
                &ConnState::AuthFailed { reason: "x".into() }
            ]),
            None
        );
        assert_eq!(
            t(&[&online]).unwrap(),
            "Połączono – rozmowy docierają także w tle"
        );
        assert!(
            t(&[&online, &online])
                .unwrap()
                .starts_with("Połączono 2 konta –")
        );
        assert_eq!(t(&[&ConnState::Connecting]).unwrap(), "Łączenie…");
        assert_eq!(
            t(&[&retry, &ConnState::Connecting]).unwrap(),
            "Brak połączenia – ponawianie próby"
        );
        assert_eq!(
            t(&[&online, &ConnState::Connecting]).unwrap(),
            "Połączono 1 z 2 kont, 1 łączy się"
        );
        assert_eq!(
            t(&[&online, &retry, &retry, &ConnState::Offline]).unwrap(),
            "Połączono 1 z 3 kont, 2 ponawiają próbę"
        );
        assert_eq!(
            t(&[&online; 5]).unwrap(),
            "Połączono 5 kont – rozmowy docierają także w tle"
        );
    }
}
