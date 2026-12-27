//! Dodatki w aplikacji: skórki, emotikony, dźwięki, strona „Dodatki” Ustawień i „Instalator dodatków”
//! (wzór `frmInstallAddon`, 321×427) dla paczek `.hjk`. Paczka przychodzi z pliku podanego
//! w wierszu poleceń, upuszczonego na okno albo wybranego w oknie (bajty w treści wywołania) –
//! zawsze przez [`Package::read`] z limitami, a instalacja dopiero po potwierdzeniu.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

use hejka_core::settings::{MainStyle, SkinColors, SkinOptionValues, is_valid_addon_id};
use hejka_theme::library::Package;
use hejka_theme::recolor::Recolor;
use hejka_theme::skin::Style;
use hejka_theme::sounds;
use hejka_theme::{AddonInfo, Kind, Library, MAX_PACKAGE_BYTES, PACKAGE_EXT};
use serde::Serialize;
use tauri::ipc::Request;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::net::lock;
use crate::state::{AppState, SettingsPatch};

/// Dodatki: katalog i paczka czekająca na potwierdzenie w instalatorze.
pub struct Addons {
    pub lib: Library,
    pending: Mutex<Option<Pending>>,
    /// Ostatnie odtworzenie zdarzenia – ten sam dźwięk najwyżej co 2 s (np. wiele kontaktów
    /// dostępnych naraz po połączeniu).
    played: Mutex<HashMap<&'static str, Instant>>,
    /// Skórka gotowa dla okien (po przeliczeniu kolorystyki) – każde okno pyta o nią przy otwarciu,
    /// a przeliczenie dużych obrazków PNG trwa. Klucz: skórka, wygląd systemowy, kolorystyka;
    /// instalacja i usunięcie dodatku czyszczą pamięć (`changed`).
    styles: Mutex<Option<(StyleKey, Style, Vec<String>)>>,
    /// Kolorystyka na podgląd z okna „Dostosuj wygląd” (suwaki na żywo, bez zapisu ustawień);
    /// zapis wyglądu albo zamknięcie okna ją zdejmuje.
    preview_colors: Mutex<Option<SkinColors>>,
    /// Ikony dodatków z ostatnio ogłoszonej skórki i włączone animacje ([`skin_changed`]).
    icons_seen: Mutex<Option<(hejka_theme::skin::AddonIcons, bool)>>,
}

type StyleKey = (String, bool, SkinColors);

struct Pending {
    file: String,
    package: Package,
}

impl Addons {
    pub fn new(lib: Library) -> Self {
        lib.cleanup();
        Self {
            lib,
            pending: Mutex::new(None),
            played: Mutex::new(HashMap::new()),
            styles: Mutex::new(None),
            preview_colors: Mutex::new(None),
            icons_seen: Mutex::new(None),
        }
    }

    /// Kolorystyka dla okien: podgląd z suwaków, inaczej zapisana w ustawieniach.
    fn colors(&self, saved: SkinColors) -> SkinColors {
        lock(&self.preview_colors).unwrap_or(saved)
    }

    /// Zdejmuje podgląd kolorystyki; `true` – był.
    pub fn clear_preview(&self) -> bool {
        lock(&self.preview_colors).take().is_some()
    }

    /// Skórka dla okien z pamięci albo wczytana i przeliczona (`build`) i zapamiętana.
    fn cached_style(
        &self,
        key: StyleKey,
        build: impl FnOnce() -> (Style, Vec<String>),
    ) -> (Style, Vec<String>) {
        self.with_cached(key, build, |style, problems| {
            (style.clone(), problems.to_vec())
        })
    }

    /// Jak [`Self::cached_style`], bez kopiowania całej skórki.
    fn with_cached<T>(
        &self,
        key: StyleKey,
        build: impl FnOnce() -> (Style, Vec<String>),
        read: impl FnOnce(&Style, &[String]) -> T,
    ) -> T {
        let mut cache = lock(&self.styles);
        if cache.as_ref().is_none_or(|(k, _, _)| *k != key) {
            let (style, problems) = build();
            *cache = Some((key, style, problems));
        }
        let (_, style, problems) = cache.as_ref().expect("zapisane wyżej");
        read(style, problems)
    }

    fn forget_styles(&self) {
        *lock(&self.styles) = None;
    }
}

/// Paczka w instalatorze.
#[derive(Serialize)]
pub struct PendingView {
    file: String,
    info: AddonInfo,
    #[serde(serialize_with = "hejka_core::i18n::serialize_tr")]
    kind_label: &'static str,
    files: usize,
    bytes: usize,
    /// Wersja już zainstalowanego dodatku o tym identyfikatorze (instalacja ją zastąpi).
    replaces: Option<String>,
    /// Uprawnienia wtyczki (instalacja = zatwierdzenie).
    permissions: Vec<PermissionLabel>,
}

#[derive(Serialize)]
pub struct PermissionLabel {
    id: &'static str,
    #[serde(serialize_with = "hejka_core::i18n::serialize_tr")]
    label: &'static str,
}

/// Nazwa pliku do pokazania: sama nazwa, bez znaków sterujących, do 128 znaków.
fn display_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    base.chars().filter(|c| !c.is_control()).take(128).collect()
}

/// Czy ścieżka wygląda na paczkę dodatku.
pub fn is_package_path(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(PACKAGE_EXT))
}

/// Otwiera instalator dla paczki z bajtów. Błąd paczki – komunikat w oknie głównym.
fn open_package(app: &AppHandle, file: &str, bytes: &[u8]) -> Result<(), String> {
    let package = Package::read(bytes).map_err(|e| e.to_string())?;
    *lock(&app.state::<Addons>().pending) = Some(Pending {
        file: display_name(file),
        package,
    });
    let _ = crate::platform::emit_to(app, "addon-install", "addon-pending", ());
    crate::platform::open(
        app,
        crate::platform::Win {
            label: "addon-install",
            title: &tr!("Instalator dodatków"),
            url: "addon-install.html".into(),
            size: (321.0, 427.0),
            min_size: (321.0, 427.0),
        },
        true,
    )
    .map(|_| ())
}

/// Paczka z pliku na dysku (wiersz poleceń, upuszczenie na okno).
pub fn open_package_file(app: &AppHandle, path: &Path) {
    let name = path.to_string_lossy().into_owned();
    let result = std::fs::metadata(path)
        .map_err(|e| e.to_string())
        .and_then(|m| {
            if m.len() > MAX_PACKAGE_BYTES as u64 {
                Err(tr!(
                    "paczka jest za duża (najwięcej {max} MiB)",
                    max = MAX_PACKAGE_BYTES / 1024 / 1024
                ))
            } else {
                std::fs::read(path).map_err(|e| e.to_string())
            }
        })
        .and_then(|bytes| open_package(app, &name, &bytes));
    if let Err(e) = result {
        let _ = app.emit("notice", format!("{}: {e}", display_name(&name)));
    }
}

/// Plik otwarty w menedżerze plików Androida (adres `content://`; system podaje też pliki innych typów).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn open_content(app: &AppHandle, uri: &str) {
    let result =
        crate::platform::read_content_uri(app, uri, MAX_PACKAGE_BYTES).and_then(|(name, data)| {
            use base64::Engine;
            if !is_package_path(Path::new(&name)) {
                return Err(tr!(
                    "„{name}” to nie jest paczka dodatku (.hjk)",
                    name = display_name(&name)
                ));
            }
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(data)
                .map_err(|_| tr!("uszkodzony plik"))?;
            open_package(app, &name, &bytes)
        });
    if let Err(e) = result {
        crate::links::notice(app, e);
    }
}

/// Paczka wybrana w oknie: bajty pliku w treści wywołania, nazwa w nagłówku `x-file-name`.
#[tauri::command]
pub fn addon_open_bytes(app: AppHandle, request: Request<'_>) -> Result<(), String> {
    let bytes = crate::platform::invoke_bytes(request.body(), MAX_PACKAGE_BYTES + 1)?;
    if bytes.len() > MAX_PACKAGE_BYTES {
        return Err(tr!(
            "Paczka jest za duża (najwięcej {max} MiB)",
            max = MAX_PACKAGE_BYTES / 1024 / 1024
        ));
    }
    let name = request
        .headers()
        .get("x-file-name")
        .and_then(|v| v.to_str().ok())
        .map(percent_decode)
        .unwrap_or_default();
    open_package(&app, &name, &bytes)
}

/// Odkodowanie `%XX` z nagłówka (nazwa pliku z `encodeURIComponent`); błędne – bez zmian.
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && let Some(v) = s
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[tauri::command]
pub fn addon_pending(addons: State<'_, Addons>) -> Option<PendingView> {
    let pending = lock(&addons.pending);
    let p = pending.as_ref()?;
    let info = addons.lib.package_info(&p.package);
    let (files, bytes) = p.package.size();
    let replaces = addons
        .lib
        .list(info.kind)
        .into_iter()
        .find(|a| a.id == info.id && !a.builtin)
        .map(|a| a.version);
    Some(PendingView {
        file: p.file.clone(),
        kind_label: info.kind.label(),
        permissions: info
            .permissions
            .iter()
            .map(|p| PermissionLabel {
                id: p.id(),
                label: p.label(),
            })
            .collect(),
        info,
        files,
        bytes,
        replaces,
    })
}

#[tauri::command]
pub fn addon_cancel(addons: State<'_, Addons>) {
    lock(&addons.pending).take();
}

/// Zamknięcie instalatora porzuca paczkę.
pub fn cancel_pending(app: &AppHandle) {
    lock(&app.state::<Addons>().pending).take();
}

/// Instaluje paczkę z instalatora; `activate` – od razu włącza dodatek.
#[tauri::command]
pub fn addon_install(app: AppHandle, activate: bool) -> Result<AddonInfo, String> {
    let addons = app.state::<Addons>();
    let pending = lock(&addons.pending)
        .take()
        .ok_or_else(|| tr!("Brak paczki do zainstalowania"))?;
    let info = match addons.lib.install(&pending.package) {
        Ok(info) => info,
        Err(e) => {
            // Paczka zostaje w instalatorze (np. do ponowienia po zwolnieniu miejsca).
            *lock(&addons.pending) = Some(pending);
            return Err(e.into());
        }
    };
    if info.kind == Kind::Plugin {
        // Uprawnienia pokazane w instalatorze są zatwierdzone; „Włącz po instalacji” – włączona.
        app.state::<crate::plugins::Plugins>()
            .installed(&info, activate)?;
        crate::plugins::changed(&app);
        // Nowa wersja wtyczki sieci: konta połączone na starym module łączą się od nowa.
        crate::net::reconnect_protocol(&app, &info.id);
    } else if activate {
        let state = app.state::<AppState>();
        let s = state.settings();
        let patch = match info.kind {
            // Włączenie skórki z instalatora kończy wygląd systemowy.
            Kind::Skin => SettingsPatch {
                skin: Some(info.id.clone()),
                appearance: Some(hejka_core::settings::AppearanceSettings {
                    system: false,
                    ..s.appearance
                }),
                ..Default::default()
            },
            Kind::Emoticons => {
                let mut e = s.emoticons.clone();
                e.sets.retain(|x| *x != info.id);
                e.sets.insert(0, info.id.clone());
                SettingsPatch {
                    emoticons: Some(e),
                    ..Default::default()
                }
            }
            Kind::Sounds => {
                let mut snd = s.sounds.clone();
                snd.set = info.id.clone();
                SettingsPatch {
                    sounds: Some(snd),
                    ..Default::default()
                }
            }
            Kind::Plugin => SettingsPatch::default(),
        };
        state.update_settings(patch)?;
        let _ = app.emit("settings-changed", ());
        crate::platform::apply_appearance(&app);
    }
    changed(&app);
    Ok(info)
}

/// Dane z bieżącej skórki okien (z pamięci). `read` nie może pytać o skórkę ponownie.
pub(crate) fn with_style<T>(app: &AppHandle, read: impl FnOnce(&Style) -> T) -> T {
    let settings = app.state::<AppState>().settings();
    let addons = app.state::<Addons>();
    let system = settings.appearance.system;
    let colors = addons.colors(settings.appearance.colors);
    let id = settings.skin;
    addons.with_cached(
        (id.clone(), system, colors),
        || load_window_style(&addons.lib, &id, system, colors),
        |style, _| read(style),
    )
}

/// Okna mają wczytać skórkę od nowa; ikony dodatków, okien i zasobnika – tylko gdy się zmieniły (podgląd
/// kolorystyki wysyła to zdarzenie przy każdym ruchu suwaka).
pub(crate) fn skin_changed(app: &AppHandle) {
    let _ = app.emit("skin-changed", ());
    let animations = app
        .state::<AppState>()
        .settings()
        .appearance
        .options
        .animations;
    let now = (with_style(app, |s| s.addon_icons.clone()), animations);
    let changed = {
        let addons = app.state::<Addons>();
        let mut seen = lock(&addons.icons_seen);
        let changed = seen.as_ref() != Some(&now);
        *seen = Some(now);
        changed
    };
    if changed {
        let _ = app.emit("addon-icons-changed", ());
    }
    crate::skin_icons::refresh(app);
}

fn changed(app: &AppHandle) {
    app.state::<Addons>().forget_styles();
    crate::platform::sync_frames(app);
    let _ = app.emit("addons-changed", ());
    skin_changed(app);
}

#[tauri::command]
pub fn addon_list(addons: State<'_, Addons>, kind: Kind) -> Vec<AddonInfo> {
    addons.lib.list(kind)
}

/// Usuwa dodatek; gdy był używany – ustawienia wracają do wbudowanego.
#[tauri::command]
pub fn addon_remove(app: AppHandle, kind: Kind, id: String) -> Result<(), String> {
    if !is_valid_addon_id(&id) {
        return Err(tr!("Nieprawidłowy identyfikator dodatku"));
    }
    app.state::<Addons>().lib.remove(kind, &id)?;
    if kind == Kind::Plugin {
        app.state::<crate::plugins::Plugins>().removed(&id)?;
        // Wpisy jej źródeł powiadomień – precz z widoku „Powiadomienia”.
        app.state::<crate::net::Net>()
            .model()
            .edit_events(|e| e.remove_news(&id, None));
        crate::recent::touch(&app);
        crate::net::disconnect_protocol(&app, &id);
        crate::plugins::changed(&app);
    }
    let state = app.state::<AppState>();
    let s = state.settings();
    let mut patch = SettingsPatch::default();
    match kind {
        // Usunięta nowsza kopia skórki wbudowanej – zostaje wbudowana, wybór bez zmian.
        Kind::Skin if s.skin == id && !app.state::<Addons>().lib.exists(Kind::Skin, &id) => {
            patch.skin = Some("standard".into())
        }
        Kind::Emoticons if s.emoticons.sets.contains(&id) => {
            let mut e = s.emoticons.clone();
            e.sets.retain(|x| *x != id);
            patch.emoticons = Some(e);
        }
        Kind::Sounds if s.sounds.set == id => {
            let mut snd = s.sounds.clone();
            snd.set = "standard".into();
            patch.sounds = Some(snd);
        }
        _ => {}
    }
    state.update_settings(patch)?;
    let _ = app.emit("settings-changed", ());
    changed(&app);
    Ok(())
}

/// Sprawdza, czy dodatki wybrane w ustawieniach istnieją (wywoływane przed zapisem z okna).
pub fn check_patch(addons: &Addons, patch: &SettingsPatch) -> Result<(), String> {
    if let Some(skin) = &patch.skin
        && !addons.lib.exists(Kind::Skin, skin)
    {
        return Err(tr!("Nie ma skórki „{skin}”", skin = skin));
    }
    if let Some(e) = &patch.emoticons
        && let Some(id) = e
            .sets
            .iter()
            .find(|id| !addons.lib.exists(Kind::Emoticons, id))
    {
        return Err(tr!("Nie ma zestawu emotikon „{id}”", id = id));
    }
    if let Some(s) = &patch.sounds
        && !addons.lib.exists(Kind::Sounds, &s.set)
    {
        return Err(tr!("Nie ma zestawu dźwięków „{name}”", name = s.set));
    }
    // Opcje skórki zapisuje tylko `skin_options_set` – sprawdza je z opisem skórki.
    if patch.skin_options.is_some() {
        return Err(tr!("Opcje skórki zmienia okno „Dostosuj wygląd”"));
    }
    Ok(())
}

/// Zapis opcji bieżącej skórki z zakładki „Aktywna skórka” okna „Dostosuj wygląd”. Każda wartość
/// sprawdzana z opisem skórki (`skin.options`); wartości innych skórek zostają.
#[tauri::command]
pub fn skin_options_set(
    app: AppHandle,
    values: BTreeMap<String, serde_json::Value>,
) -> Result<(), String> {
    let state = app.state::<AppState>();
    let settings = state.settings();
    if settings.appearance.system {
        return Err(tr!("Przy wyglądzie systemowym skórka nie działa"));
    }
    let id = settings.skin.clone();
    let style = app
        .state::<Addons>()
        .lib
        .skin(&id)
        .map_err(|e| tr!("Skórka „{id}”: {error}", id = id, error = e))?;
    let all = merge_skin_options(&settings.skin_options, &id, &style.options, &values)?;
    state.update_settings(SettingsPatch {
        skin_options: Some(all),
        ..SettingsPatch::default()
    })?;
    let _ = app.emit("settings-changed", ());
    skin_changed(&app);
    Ok(())
}

/// Polecany zestaw skórki, który można włączyć.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SuggestedSet {
    kind: Kind,
    id: String,
    name: String,
}

/// Polecane zestawy skórki zainstalowane, sprawne i jeszcze nie włączone (emotikony – nie pierwsze
/// na liście, dźwięki – inny zestaw).
fn suggested_sets(
    suggests: &hejka_theme::skin::Suggests,
    emoticons: &[AddonInfo],
    sounds: &[AddonInfo],
    settings: &hejka_core::settings::Settings,
) -> Vec<SuggestedSet> {
    let find = |list: &[AddonInfo], id: &Option<String>| {
        id.as_ref()
            .and_then(|id| list.iter().find(|a| a.id == *id && a.error.is_none()))
            .map(|a| SuggestedSet {
                kind: a.kind,
                id: a.id.clone(),
                name: a.name.clone(),
            })
    };
    let mut out = Vec::new();
    if let Some(e) = find(emoticons, &suggests.emoticons)
        && settings.emoticons.sets.first() != Some(&e.id)
    {
        out.push(e);
    }
    if let Some(snd) = find(sounds, &suggests.sounds)
        && settings.sounds.set != snd.id
    {
        out.push(snd);
    }
    out
}

/// Ustawienia po włączeniu zestawów: emotikony na początek listy, dźwięki jako zestaw.
fn apply_sets(settings: &hejka_core::settings::Settings, sets: &[SuggestedSet]) -> SettingsPatch {
    let mut patch = SettingsPatch::default();
    for set in sets {
        match set.kind {
            Kind::Emoticons => {
                let mut e = settings.emoticons.clone();
                e.sets.retain(|x| *x != set.id);
                e.sets.insert(0, set.id.clone());
                patch.emoticons = Some(e);
            }
            Kind::Sounds => {
                let mut snd = settings.sounds.clone();
                snd.set = set.id.clone();
                patch.sounds = Some(snd);
            }
            Kind::Skin | Kind::Plugin => {}
        }
    }
    patch
}

fn skin_suggestions(app: &AppHandle, id: &str) -> Result<Vec<SuggestedSet>, String> {
    if !is_valid_addon_id(id) {
        return Err(tr!("Nieprawidłowy identyfikator skórki"));
    }
    let lib = &app.state::<Addons>().lib;
    let style = lib
        .skin(id)
        .map_err(|e| tr!("Skórka „{id}”: {error}", id = id, error = e))?;
    Ok(suggested_sets(
        &style.suggests,
        &lib.list(Kind::Emoticons),
        &lib.list(Kind::Sounds),
        &app.state::<AppState>().settings(),
    ))
}

/// Polecane zestawy skórki `id` do pytania „Włączyć też…?” (instalator po włączeniu skórki).
#[tauri::command]
pub fn skin_suggests(app: AppHandle, id: String) -> Result<Vec<SuggestedSet>, String> {
    skin_suggestions(&app, &id)
}

/// Włącza polecane zestawy skórki `id` (te, które są zainstalowane i jeszcze nie włączone).
#[tauri::command]
pub fn skin_suggests_apply(app: AppHandle, id: String) -> Result<(), String> {
    let sets = skin_suggestions(&app, &id)?;
    if sets.is_empty() {
        return Ok(());
    }
    let state = app.state::<AppState>();
    state.update_settings(apply_sets(&state.settings(), &sets))?;
    let _ = app.emit("settings-changed", ());
    changed(&app);
    Ok(())
}

/// Wartości opcji skórki `id` po sprawdzeniu wstawione do zapisanych (brak wartości – wpis usunięty).
fn merge_skin_options(
    saved: &SkinOptionValues,
    id: &str,
    options: &[hejka_theme::skin_options::SkinOption],
    values: &BTreeMap<String, serde_json::Value>,
) -> Result<SkinOptionValues, String> {
    let clean = hejka_theme::skin_options::check_values(options, values)?;
    let mut all = saved.clone();
    if clean.is_empty() {
        all.0.remove(id);
    } else {
        all.0.insert(id.to_owned(), clean);
    }
    Ok(all)
}

/// Wygląd okien: skórka albo wygląd systemowy (bez zmiennych i arkusza skórki).
#[derive(Serialize)]
pub struct WindowStyle {
    #[serde(flatten)]
    style: Style,
    /// Wygląd systemowy – okno przełącza się na arkusz systemowy (`system.css`).
    system: bool,
    /// Efekt Fluent nałożony na okna (`none` – brak; tylko Windows przy wyglądzie systemowym).
    fluent: hejka_core::settings::Fluent,
    /// Barwy systemu (akcent, tła) – okno ustawia z nich `--sys-*`; zawsze, bo Ustawienia pokazują podgląd
    /// wyglądu systemowego także przy skórce.
    system_colors: crate::system_colors::SystemColors,
    /// Rozmycie tła za oknem (Linux, KDE): czy działa i czy system je ma.
    blur: bool,
    blur_support: bool,
    /// Styl kontrolek systemu (`data-hk-style`): `breeze`, `adwaita`, `fluent`, `material` albo pusty.
    system_style: &'static str,
    /// Co daje system – strona Skórki wyłącza pozycje, których nie ma.
    fluent_support: crate::platform::FluentSupport,
    /// Szablony wbudowane – rezerwa dla szablonów skórki (`Style::templates`).
    builtin_templates: &'static BTreeMap<String, hejka_theme::template::Node>,
    /// Styl okna głównego po rozstrzygnięciu „według platformy”: `normal` albo `compact`.
    main_style: MainStyle,
    /// Kolorystyka z ustawień (okno „Dostosuj wygląd”); działa, gdy `recolor` skórki pozwala.
    colors: SkinColors,
    /// Błędy skórki (uszkodzona albo z uszkodzonym szablonem) – komunikaty w oknie listy.
    problems: Vec<String>,
    /// Opcje skórki dla okien: identyfikator → `on` / `off` / wybór (`data-hk-skin-<id>`).
    skin_values: BTreeMap<String, String>,
    /// Opcje okna „Dostosuj wygląd” (lista, okno rozmowy, efekty) – w oknach `data-hk-opt-*`.
    options: hejka_core::settings::WindowOptions,
    /// Ikony: zestaw wbudowany, nazwy podane przez skórkę – z jej plików (także przy wyglądzie
    /// systemowym – wtedy tylko wbudowane).
    icons: Vec<hejka_theme::icons::Icon>,
    /// Własna ramka tego okna (pasek tytułu rysuje okno): przyciski i zmiana rozmiaru według wzoru;
    /// `None` – ramka systemu (skórka bez ramki, opcja wyłączona, wygląd systemowy, Android).
    frame: Option<crate::platform::Frame>,
    /// Cień ramki, o który okno jest większe z każdej strony (px; 0 – bez cienia). Okno rysuje ramkę
    /// o tyle do środka (`--hk-sh`); to samo źródło co rozmiar okien (`platform::sync_frames`).
    frame_shadow: u32,
    /// Przezroczystość okien działa (Linux: kompozytor okien) – bez niej przezroczysta ramka skórki
    /// zostaje nieprzezroczysta (`common.js`).
    transparent_ok: bool,
    /// Interfejs dotykowy telefonu (etap 13): `<html class="touch-modern">` tylko na telefonie przy
    /// włączonej opcji (`common.js`).
    touch: hejka_core::settings::TouchSettings,
}

/// Styl okna głównego dla platformy: na komputerze według ustawienia („według platformy” – Normalny),
/// na telefonie zawsze Kompaktowy – pasek menu „Program / Kontakty / Pomoc” zabiera tam za dużo miejsca
/// (decyzja użytkownika 2026-12-07; zapisany „Normalny”, np. z importu ustawień, też daje Kompaktowy).
/// Hybrydowy działa tylko z własną ramką (przyciski w pasku tytułu); bez niej – Normalny.
pub fn effective_main_style(style: MainStyle, frame: bool) -> MainStyle {
    main_style_for(style, crate::platform::is_phone(), frame)
}

fn main_style_for(style: MainStyle, mobile: bool, frame: bool) -> MainStyle {
    match style {
        _ if mobile => MainStyle::Compact,
        MainStyle::Auto => MainStyle::Normal,
        MainStyle::Hybrid if !frame => MainStyle::Normal,
        other => other,
    }
}

/// Okna mają własną ramkę: komputer, skórka z `skin.frame`, opcja „Własna ramka okien” włączona,
/// bez wyglądu systemowego (tam ramka zawsze systemowa).
pub fn custom_frame(app: &AppHandle) -> bool {
    current_frame(app).is_some()
}

/// Własna ramka okien według skórki.
#[derive(Clone, Copy)]
pub struct SkinFrame {
    /// Szkło: `skin.frame_transparent` i okna mogą być przezroczyste.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub transparent: bool,
    /// Cień w px (`skin.frame_shadow`, tylko przy `transparent`).
    pub shadow: u32,
}

/// Własna ramka okien (jak [`custom_frame`]); `None` – ramka systemu.
pub fn current_frame(app: &AppHandle) -> Option<SkinFrame> {
    if crate::platform::is_phone() {
        return None;
    }
    let settings = app.state::<AppState>().settings();
    let ap = settings.appearance;
    if ap.system || ap.system_frame {
        return None;
    }
    let addons = app.state::<Addons>();
    let id = settings.skin;
    let colors = addons.colors(ap.colors);
    let (style, _) = addons.cached_style((id.clone(), ap.system, colors), || {
        load_window_style(&addons.lib, &id, ap.system, colors)
    });
    style.frame.then(|| {
        let transparent = style.frame_transparent && crate::platform::composited();
        SkinFrame {
            transparent,
            shadow: if transparent {
                style.frame_shadow.min(hejka_theme::skin::MAX_FRAME_SHADOW)
            } else {
                0
            },
        }
    })
}

/// Podgląd kolorystyki skórki na żywo (suwaki okna „Dostosuj wygląd”): okna przeliczają skórkę
/// z tymi wartościami bez zapisu ustawień; `None` – powrót do zapisanej kolorystyki.
#[tauri::command]
pub fn skin_colors_preview(app: AppHandle, colors: Option<SkinColors>) {
    let addons = app.state::<Addons>();
    // Wartości z okna sprowadzone do zakresu jak przy odczycie pliku ustawień (`SkinColors`).
    let before = std::mem::replace(&mut *lock(&addons.preview_colors), colors);
    if before != colors {
        skin_changed(&app);
    }
}

/// Okno „Dostosuj wygląd” zamknięte: niezapisany podgląd kolorystyki znika.
pub(crate) fn preview_closed(app: &AppHandle) {
    if app.state::<Addons>().clear_preview() {
        skin_changed(app);
    }
}

/// Skórka bieżąca dla okien; uszkodzona – wygląd domyślny i komunikat.
#[tauri::command]
pub fn skin_style(app: AppHandle, window: tauri::WebviewWindow) -> WindowStyle {
    let framed = custom_frame(&app);
    let frame = (framed && crate::platform::has_frame(window.label()))
        .then(|| crate::platform::frame_of(window.label()));
    let settings = app.state::<AppState>().settings();
    let fluent_support = crate::platform::fluent_support();
    let fluent = crate::platform::effective_fluent(&settings.appearance, fluent_support);
    let system = settings.appearance.system;
    let addons = app.state::<Addons>();
    let colors = addons.colors(settings.appearance.colors);
    let id = settings.skin;
    let (style, problems) = addons.cached_style((id.clone(), system, colors), || {
        load_window_style(&addons.lib, &id, system, colors)
    });
    WindowStyle {
        system,
        system_colors: crate::system_colors::current(&app),
        system_style: crate::platform::system_style(),
        blur: system && settings.appearance.blur && crate::platform::blur_support(),
        blur_support: crate::platform::blur_support(),
        fluent,
        fluent_support,
        builtin_templates: hejka_theme::template::builtin(),
        main_style: effective_main_style(settings.appearance.main_style, framed),
        frame_shadow: if frame.is_some() {
            current_frame(&app).map_or(0, |f| f.shadow)
        } else {
            0
        },
        frame,
        transparent_ok: crate::platform::composited(),
        colors,
        problems,
        icons: hejka_theme::icons::for_window(&style.icons),
        options: settings.appearance.options,
        touch: settings.touch,
        skin_values: hejka_theme::skin_options::resolve_all(
            &style.options,
            settings.skin_options.0.get(&id),
        ),
        style,
    }
}

/// Wygląd okien wtyczki `id` (od 0.9.20): domyślny z jej paczki i część bieżącej skórki. Okna pytają
/// o niego przy otwarciu widoku i po zmianie skórki (także podglądzie kolorystyki).
#[tauri::command]
pub fn plugin_view_style(
    app: AppHandle,
    id: String,
) -> Result<hejka_theme::plugin_ui::PluginStyle, String> {
    if !is_valid_addon_id(&id) {
        return Err(tr!("Niedozwolony identyfikator wtyczki"));
    }
    let addons = app.state::<Addons>();
    let Some(ui) = addons.lib.plugin_ui(&id).map_err(|e| e.to_string())? else {
        return Ok(Default::default());
    };
    let settings = app.state::<AppState>().settings();
    let system = settings.appearance.system;
    let colors = addons.colors(settings.appearance.colors);
    let skin = settings.skin;
    let (style, _) = addons.cached_style((skin.clone(), system, colors), || {
        load_window_style(&addons.lib, &skin, system, colors)
    });
    Ok(hejka_theme::plugin_ui::style(&ui, style.plugins.get(&id)).0)
}

/// „Zapisz kontrakt…” na stronie wtyczki: kontrakt okien (`ui-contract.json`) dla twórcy skórki.
#[tauri::command]
pub fn plugin_contract_save(app: AppHandle, id: String) -> Result<(), String> {
    use crate::impexp::{Target, save_target};
    use tauri_plugin_dialog::DialogExt;
    if !is_valid_addon_id(&id) {
        return Err(tr!("Niedozwolony identyfikator wtyczki"));
    }
    let ui = app
        .state::<Addons>()
        .lib
        .plugin_ui(&id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| tr!("Ta wtyczka nie ma kontraktu okien"))?;
    let body = serde_json::to_string_pretty(&ui.contract).map_err(|e| e.to_string())? + "\n";
    let handle = app.clone();
    app.dialog()
        .file()
        .set_title(tr!("Zapisz kontrakt okien"))
        .add_filter(tr!("Kontrakt okien (JSON)"), &["json"])
        .set_file_name(format!("{id}-ui-contract.json"))
        .save_file(move |path| {
            let Some(path) = path else { return };
            // Zapis poza wątkiem okna dialogowego – na Androidzie czeka na Kotlina.
            std::thread::spawn(move || {
                let result = match save_target(path) {
                    Some(Target::Path(p)) => hejka_core::store::write_atomic(&p, body.as_bytes())
                        .map_err(|e| e.to_string()),
                    Some(Target::Content(uri)) => {
                        crate::platform::write_content_uri(&handle, &uri, &body)
                    }
                    None => Err(tr!("zapis do tego miejsca nie jest obsługiwany")),
                };
                let text = match result {
                    Ok(()) => tr!("Zapisano kontrakt okien wtyczki"),
                    Err(e) => tr!("Nie udało się zapisać kontraktu: {error}", error = e),
                };
                let _ = handle.emit("notice", text);
            });
        });
    Ok(())
}

/// Skórka dla okien: wczytana (wygląd systemowy – bez skórki) i przeliczona według kolorystyki.
/// Problemy skórki idą w odpowiedzi `skin_style` (okno listy pokazuje je jako komunikaty): zdarzenie
/// wysłane przy starcie przepadłoby, bo okno pyta o skórkę, zanim zacznie słuchać komunikatów.
fn load_window_style(
    lib: &Library,
    id: &str,
    system: bool,
    colors: SkinColors,
) -> (Style, Vec<String>) {
    let mut problems = Vec::new();
    let style = if system {
        // Ikony w kolorze tekstu – kolorowy zestaw programu nie pasuje do barw systemu.
        Style {
            icons: hejka_theme::icons::mono().clone(),
            ..Style::default()
        }
    } else {
        match lib.skin(id) {
            Ok(s) => {
                problems.extend(s.template_errors.iter().map(|e| {
                    tr!(
                        "Skórka „{id}”: {error} – użyto szablonu wbudowanego",
                        id = id,
                        error = e
                    )
                }));
                s
            }
            Err(e) => {
                problems.push(tr!("Skórka „{id}”: {error}", id = id, error = e));
                Style::default()
            }
        }
    };
    let style = if style.recolor && !colors.is_default() {
        Recolor::new(colors.hue, colors.saturation, colors.brightness).style(&style)
    } else {
        style
    };
    (style, problems)
}

/// Zrzut podglądu skórki dla strony Ustawienia → Skórki (`kind` – `list` albo `chat`) jako adres
/// `data:`; `None` – skórka go nie ma. Identyfikator i rodzaj sprawdzane tutaj, plik – w rdzeniu.
#[tauri::command]
pub fn skin_preview(
    addons: State<'_, Addons>,
    id: String,
    kind: String,
) -> Result<Option<String>, String> {
    check_preview_request(&id, &kind)?;
    addons
        .lib
        .skin_preview(&id, &kind)
        .map_err(|e| tr!("Podgląd skórki „{id}”: {error}", id = id, error = e))
}

fn check_preview_request(id: &str, kind: &str) -> Result<(), String> {
    if !is_valid_addon_id(id) {
        return Err(tr!("Niedozwolony identyfikator skórki"));
    }
    if !hejka_theme::skin::PREVIEW_KINDS.contains(&kind) {
        return Err(tr!("Nieznany rodzaj podglądu „{kind}”", kind = kind));
    }
    Ok(())
}

/// Okno „Dostosuj wygląd” (wzór `frmThemeOptions` AQQ 3.0, 771×478; AQQ-RS
/// `app/ui/theme_options.*`): styl okna głównego i kolorystyka skórki.
#[tauri::command]
pub async fn open_appearance(app: AppHandle) -> Result<(), String> {
    crate::platform::open(
        &app,
        crate::platform::Win {
            label: "appearance",
            title: &tr!("Dostosuj wygląd"),
            url: "appearance.html".into(),
            size: (771.0, 540.0),
            min_size: (420.0, 360.0),
        },
        true,
    )
    .map(|_| ())
}

/// Zestaw emotikon dla okien.
#[derive(Serialize)]
pub struct EmoticonSet {
    id: String,
    name: String,
    items: Vec<hejka_theme::emoticons::Emoticon>,
}

/// Emotikony: opcje i włączone zestawy w kolejności priorytetu (uszkodzone pomijane).
#[derive(Serialize)]
pub struct EmoticonsView {
    in_chat: bool,
    in_descriptions: bool,
    strict: bool,
    /// Co wstawia okno wyboru emotek (`auto` – według platformy, rozstrzyga okno).
    insert: hejka_core::settings::EmoticonInsert,
    sets: Vec<EmoticonSet>,
}

#[tauri::command]
pub fn emoticons_view(state: State<'_, AppState>, addons: State<'_, Addons>) -> EmoticonsView {
    let e = state.settings().emoticons;
    let names: BTreeMap<String, String> = addons
        .lib
        .list(Kind::Emoticons)
        .into_iter()
        .map(|a| (a.id, a.name))
        .collect();
    let sets = e
        .sets
        .iter()
        .filter_map(|id| {
            let items = addons.lib.emoticons(id).ok()?;
            Some(EmoticonSet {
                id: id.clone(),
                name: names.get(id).cloned().unwrap_or_else(|| id.clone()),
                items,
            })
        })
        .collect();
    EmoticonsView {
        in_chat: e.in_chat,
        in_descriptions: e.in_descriptions,
        strict: e.strict,
        insert: e.insert,
        sets,
    }
}

/// Dźwięki dla okna głównego: wybrany zestaw, czego nie ma – dźwięki skórki (opcja „Dźwięki skórki”),
/// a brakujące zdarzenia – zestaw domyślny (tony wbudowane, wzór: kompozycja domyślna AQQ).
#[derive(Serialize)]
pub struct SoundsView {
    volume: u8,
    files: BTreeMap<String, String>,
    events: &'static [sounds::Event],
    /// Bieżąca skórka ma własne dźwięki (strona „Dźwięki” ustawień – podpowiedź).
    skin_sounds: bool,
}

#[tauri::command]
pub fn sounds_view(app: AppHandle) -> SoundsView {
    let settings = app.state::<AppState>().settings();
    let s = settings.sounds;
    let lib = &app.state::<Addons>().lib;
    // Wygląd systemowy wyłącza skórkę – także jej dźwięki.
    let skin = if settings.appearance.system {
        BTreeMap::new()
    } else {
        lib.skin_sounds(&settings.skin).unwrap_or_else(|e| {
            let _ = app.emit_to("main", "notice", tr!("Dźwięki skórki: {error}", error = e));
            BTreeMap::new()
        })
    };
    let skin_sounds = !skin.is_empty();
    let mut files = if s.from_skin { skin } else { BTreeMap::new() };
    match lib.sounds(&s.set) {
        Ok(f) => files.extend(f),
        Err(e) => {
            let _ = app.emit_to(
                "main",
                "notice",
                tr!("Dźwięki „{name}”: {error}", name = s.set, error = e),
            );
        }
    }
    SoundsView {
        volume: s.volume,
        files,
        events: sounds::EVENTS,
        skin_sounds,
    }
}

/// Odtwarza dźwięk zdarzenia w oknie głównym (gdy dźwięki są włączone i zdarzenie nie jest
/// wyciszone).
pub fn play(app: &AppHandle, event: &'static str) {
    debug_assert!(sounds::is_event(event));
    let s = app.state::<AppState>().settings().sounds;
    if !s.enabled || s.muted.iter().any(|m| m == event) {
        return;
    }
    let addons = app.state::<Addons>();
    {
        let mut played = lock(&addons.played);
        let now = Instant::now();
        if played
            .get(event)
            .is_some_and(|t| now.duration_since(*t).as_millis() < 2000)
        {
            return;
        }
        played.insert(event, now);
    }
    let _ = app.emit_to("main", "play-sound", event);
}

/// Odsłuch z ustawień (bez wyciszeń i odstępu).
#[tauri::command]
pub fn sound_test(app: AppHandle, event: String) -> Result<(), String> {
    let e = sounds::EVENTS
        .iter()
        .find(|e| e.id == event)
        .ok_or_else(|| tr!("Nieznane zdarzenie"))?;
    app.emit_to("main", "play-sound", e.id)
        .map_err(|e| e.to_string())
}

/// Strona „Dodatki” w Ustawieniach (skórki, emotikony, dźwięki i wtyczki; instalacja z pliku, usuwanie);
/// `kind` – zakładka do pokazania.
#[tauri::command]
pub async fn open_addons(app: AppHandle, kind: Option<Kind>) -> Result<(), String> {
    crate::net::open_settings_at(&app, Some(&addons_target(kind, None)?))
}

/// Strona wtyczki w Ustawieniach → Dodatki – akcja `open` z `settings` (API 3).
pub async fn open_plugin_page(app: AppHandle, id: &str) -> Result<(), String> {
    crate::net::open_settings_at(&app, Some(&addons_target(Some(Kind::Plugin), Some(id))?))
}

/// Miejsce na stronie „Dodatki”: „addons”, „addons:rodzaj” albo „addons:rodzaj:id” (czyta je `goTo`
/// w settings.js). Identyfikator trafia do adresu okna, więc musi być poprawny.
fn addons_target(kind: Option<Kind>, id: Option<&str>) -> Result<String, String> {
    let mut target = "addons".to_owned();
    let Some(kind) = kind else {
        return Ok(target);
    };
    let kind = serde_json::to_value(kind).map_err(|e| e.to_string())?;
    target.push(':');
    target.push_str(kind.as_str().unwrap_or_default());
    if let Some(id) = id {
        if !is_valid_addon_id(id) {
            return Err(tr!("Nieprawidłowy identyfikator wtyczki"));
        }
        target.push(':');
        target.push_str(id);
    }
    Ok(target)
}

/// Strona wtyczki z okien programu (np. „Ustawienia sieci GG…” w menu ikony sieci).
#[tauri::command]
pub async fn open_plugin_settings(app: AppHandle, id: String) -> Result<(), String> {
    crate::plugins::check_installed(&app.state::<crate::plugins::Plugins>(), &id)?;
    open_plugin_page(app, &id).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addon_places_in_settings_have_checked_ids() {
        assert_eq!(addons_target(None, None).unwrap(), "addons");
        for (kind, name) in [
            (Kind::Skin, "skin"),
            (Kind::Emoticons, "emoticons"),
            (Kind::Sounds, "sounds"),
            (Kind::Plugin, "plugin"),
        ] {
            let target = addons_target(Some(kind), None).unwrap();
            assert_eq!(target, format!("addons:{name}"));
        }
        assert_eq!(
            addons_target(Some(Kind::Plugin), Some("gadu-gadu")).unwrap(),
            "addons:plugin:gadu-gadu"
        );
        for bad in ["", "a:b", "a#b", "../x", "a b", "<b>"] {
            assert!(
                addons_target(Some(Kind::Plugin), Some(bad)).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn names_and_paths() {
        assert_eq!(display_name("/home/a/Moja\u{7}.hjk"), "Moja.hjk");
        assert_eq!(display_name("C:\\x\\b.hjk"), "b.hjk");
        assert_eq!(percent_decode("Sk%C3%B3rka%20A.hjk"), "Skórka A.hjk");
        assert_eq!(percent_decode("zle%zz"), "zle%zz");
        assert!(is_package_path(Path::new("/tmp/a.HJK")));
        assert!(!is_package_path(Path::new("/tmp/a.zip")));
    }

    #[test]
    fn preview_request_is_checked() {
        assert!(check_preview_request("standard", "list").is_ok());
        assert!(check_preview_request("moja-skorka", "chat").is_ok());
        for (id, kind) in [
            ("../x", "list"),
            ("", "list"),
            ("standard", "okno"),
            ("standard", "LIST"),
            ("standard", ""),
        ] {
            assert!(check_preview_request(id, kind).is_err(), "{id} {kind}");
        }
    }

    #[test]
    fn skin_options_are_checked_against_the_skin_and_kept_per_skin() {
        let style = hejka_theme::skin::Style::default();
        assert!(style.options.is_empty());
        let mut saved = SkinOptionValues::default();
        saved.0.insert(
            "inna".into(),
            BTreeMap::from([("x".to_owned(), serde_json::Value::Bool(true))]),
        );
        // Skórka bez opcji – każda wartość odrzucona, puste – wpis usunięty, inne skórki zostają.
        let v = BTreeMap::from([("tlo".to_owned(), serde_json::Value::from("plaskie"))]);
        assert!(merge_skin_options(&saved, "standard", &style.options, &v).is_err());
        let all = merge_skin_options(&saved, "standard", &[], &BTreeMap::new()).unwrap();
        assert!(all.0.contains_key("inna") && !all.0.contains_key("standard"));
    }

    #[test]
    fn window_style_is_cached_until_key_changes_or_addons_change() {
        let dir = std::env::temp_dir().join(format!("hejka-styles-{}", std::process::id()));
        let addons = Addons::new(Library::new(&dir));
        let calls = std::cell::Cell::new(0);
        let build = || {
            calls.set(calls.get() + 1);
            (Style::default(), vec![format!("wywołanie {}", calls.get())])
        };
        let key = |hue| {
            (
                "standard".to_owned(),
                false,
                SkinColors {
                    hue,
                    ..SkinColors::default()
                },
            )
        };
        assert_eq!(addons.cached_style(key(0), build).1, ["wywołanie 1"]);
        assert_eq!(addons.cached_style(key(0), build).1, ["wywołanie 1"]);
        assert_eq!(calls.get(), 1);
        addons.cached_style(key(40), build);
        assert_eq!(calls.get(), 2);
        addons.forget_styles();
        addons.cached_style(key(40), build);
        assert_eq!(calls.get(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn suggested_sets_only_installed_working_and_not_active() {
        let info = |kind, id: &str, error: Option<&str>| AddonInfo {
            kind,
            id: id.into(),
            name: format!("Zestaw {id}"),
            version: String::new(),
            author: String::new(),
            description: String::new(),
            license: String::new(),
            builtin: false,
            permissions: Vec::new(),
            protocol: None,
            network: Vec::new(),
            http: Vec::new(),
            location: None,
            links: Vec::new(),
            xmpp: Vec::new(),
            warnings: Vec::new(),
            error: error.map(Into::into),
            previews: Vec::new(),
            suggests: Default::default(),
            ui: None,
        };
        let emoticons = [
            info(Kind::Emoticons, "standard", None),
            info(Kind::Emoticons, "kropki", None),
            info(Kind::Emoticons, "zepsute", Some("uszkodzony")),
        ];
        let sounds = [info(Kind::Sounds, "dzwonki", None)];
        let settings = hejka_core::settings::Settings::default();
        let s = |e: Option<&str>, snd: Option<&str>| hejka_theme::skin::Suggests {
            emoticons: e.map(Into::into),
            sounds: snd.map(Into::into),
        };

        let sets = suggested_sets(
            &s(Some("kropki"), Some("dzwonki")),
            &emoticons,
            &sounds,
            &settings,
        );
        assert_eq!(
            sets.iter()
                .map(|x| (x.kind, x.id.as_str()))
                .collect::<Vec<_>>(),
            [(Kind::Emoticons, "kropki"), (Kind::Sounds, "dzwonki")]
        );
        // Niezainstalowany albo uszkodzony – nie ma pytania.
        assert!(
            suggested_sets(
                &s(Some("brak"), Some("zepsute")),
                &emoticons,
                &sounds,
                &settings
            )
            .is_empty()
        );
        assert!(
            suggested_sets(&s(Some("zepsute"), None), &emoticons, &sounds, &settings).is_empty()
        );

        // Po włączeniu: emotki na początku listy (bez powtórzeń), dźwięki – zestaw; potem nic do pytania.
        let mut after = settings.clone();
        after.emoticons.sets = vec!["standard".into(), "kropki".into()];
        let patch = apply_sets(&after, &sets);
        after.emoticons = patch.emoticons.unwrap();
        after.sounds = patch.sounds.unwrap();
        assert_eq!(after.emoticons.sets, ["kropki", "standard"]);
        assert_eq!(after.sounds.set, "dzwonki");
        assert!(
            suggested_sets(
                &s(Some("kropki"), Some("dzwonki")),
                &emoticons,
                &sounds,
                &after
            )
            .is_empty()
        );
    }

    #[test]
    fn main_style_by_platform() {
        for frame in [false, true] {
            assert_eq!(
                main_style_for(MainStyle::Normal, false, frame),
                MainStyle::Normal
            );
            assert_eq!(
                main_style_for(MainStyle::Compact, false, frame),
                MainStyle::Compact
            );
            assert_eq!(
                main_style_for(MainStyle::Auto, false, frame),
                MainStyle::Normal
            );
            // Telefon: pasek menu nigdy – każda wartość daje Kompaktowy.
            for s in [
                MainStyle::Auto,
                MainStyle::Normal,
                MainStyle::Compact,
                MainStyle::Hybrid,
            ] {
                assert_eq!(main_style_for(s, true, frame), MainStyle::Compact);
            }
        }
        // Hybrydowy – tylko z własną ramką.
        assert_eq!(
            main_style_for(MainStyle::Hybrid, false, true),
            MainStyle::Hybrid
        );
        assert_eq!(
            main_style_for(MainStyle::Hybrid, false, false),
            MainStyle::Normal
        );
    }
}
