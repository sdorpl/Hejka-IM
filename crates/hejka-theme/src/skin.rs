//! Skórka: zmienne `--hk-*` (kolory, czcionka) i opcjonalny arkusz CSS. Okna nakładają
//! zmienne na `:root` i dokładają arkusz jako arkusz konstruowany (bez `<style>` w HTML).
//!
//! Arkusz jest obcy, więc: bez `@import` i bez `\` (sekwencje ucieczki CSS mogłyby ukryć
//! `url(`), adresy `url()` tylko do obrazków z katalogu skórki – zamieniane na `data:`.
//! Zewnętrzne adresy są odrzucane (dodatkowo blokuje je polityka CSP okien).

use hejka_core::tr;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::template::{self, Node};
use crate::{Error, Files, Manifest, data_uri, mime, zip::clean_path};

/// Identyfikator skórki wbudowanej (wygląd domyślny: Standard „2.6-modern”).
pub const BUILTIN: &str = "standard";

/// Pliki skórki wbudowanej – te same co w przykładowej paczce `docs/przyklady/standard-2-6-modern/`
/// (jedno źródło dla programu i dla autorów skórek).
const BUILTIN_MANIFEST: &[u8] =
    include_bytes!("../../../docs/przyklady/standard-2-6-modern/addon.json");
const BUILTIN_CSS: &[u8] = include_bytes!("../../../docs/przyklady/standard-2-6-modern/skin.css");
const BUILTIN_AVATAR: &[u8] =
    include_bytes!("../../../docs/przyklady/standard-2-6-modern/awatar.svg");
const BUILTIN_PREVIEW_LIST: &[u8] =
    include_bytes!("../../../docs/przyklady/standard-2-6-modern/podglad/lista.png");
const BUILTIN_PREVIEW_CHAT: &[u8] =
    include_bytes!("../../../docs/przyklady/standard-2-6-modern/podglad/rozmowa.png");

/// Największy arkusz.
pub const MAX_CSS: usize = 256 * 1024;
/// Najwięcej zmiennych i najdłuższa wartość.
pub const MAX_VARIABLES: usize = 200;
const MAX_VALUE: usize = 200;
/// Największy obrazek w arkuszu i suma obrazków.
pub const MAX_IMAGE: usize = 1024 * 1024;
pub const MAX_IMAGES_TOTAL: usize = 4 * 1024 * 1024;

/// Polecane zestawy (`skin.suggests`): identyfikatory dodatków emotikon i dźwięków, które pasują do
/// skórki. Program pyta o ich włączenie razem ze skórką, jeśli są zainstalowane (zamiast łączenia
/// paczek – kompozycje wzoru miały emotki i dźwięki w środku).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Suggests {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emoticons: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sounds: Option<String>,
}

impl Suggests {
    pub fn is_empty(&self) -> bool {
        self.emoticons.is_none() && self.sounds.is_none()
    }

    fn check(self) -> Result<Self, Error> {
        for id in [&self.emoticons, &self.sounds].into_iter().flatten() {
            if !crate::is_valid_id(id) {
                return Err(Error::Package(tr!(
                    "polecany zestaw: zły identyfikator „{id}”",
                    id = crate::clean_text(id, 64, false)
                )));
            }
        }
        Ok(self)
    }
}

/// Skórka gotowa dla okna.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Style {
    /// Pary (nazwa zmiennej, wartość), np. `--hk-bg` → `#101820`.
    pub variables: Vec<(String, String)>,
    /// Arkusz po zamianie obrazków na `data:`.
    pub css: String,
    /// Szablony skórki po sprawdzeniu (nazwa z kontraktu → drzewo); brakujące – wbudowane.
    pub templates: BTreeMap<String, Node>,
    /// Szablony skórki uszkodzone na dysku – zastąpione wbudowanymi (komunikat dla użytkownika).
    #[serde(skip)]
    pub template_errors: Vec<String>,
    /// Klasy i identyfikatory arkusza spoza kontraktu (ostrzeżenie instalatora, nie błąd).
    #[serde(skip)]
    pub outside_contract: Vec<String>,
    /// Skórka pozwala zmieniać kolorystykę (`skin.recolor`, brak = tak).
    pub recolor: bool,
    /// Układ menu kompaktowego (`skin.compact_menu`).
    pub compact_menu: CompactMenu,
    /// Skórka ma wystylowaną własną ramkę okien (`skin.frame`, brak = ramka systemu).
    #[serde(rename = "skin_frame")]
    pub frame: bool,
    /// Ramka częściowo przezroczysta (`skin.frame_transparent`, tylko z `frame`): tło `<html>` znika,
    /// pod treścią rysuje się `#frame-bg` – skórka nadaje mu kolor z przezroczystością, zaokrąglenia.
    #[serde(rename = "skin_frame_transparent")]
    pub frame_transparent: bool,
    /// Cień ramki (`skin.frame_shadow`, px, tylko z `frame_transparent`): okna są o niego większe
    /// z każdej strony, cień skórka rysuje na `#frame-bg` (wzór: margines cienia ramki AQQ-RS).
    #[serde(rename = "skin_frame_shadow")]
    pub frame_shadow: u32,
    /// Kształt awatarów (`skin.avatar`): kwadrat (brak) albo koło; proporcje zawsze 1:1.
    #[serde(rename = "skin_avatar")]
    pub avatar: AvatarShape,
    /// Zrzuty ekranu do podglądu w Ustawieniach: rodzaj (`list`, `chat`) → plik w paczce. Do okien
    /// nie trafiają (podgląd czyta `Library::skin_preview`).
    #[serde(skip)]
    pub previews: BTreeMap<String, String>,
    /// Ikony skórki (`skin.icons`): nazwa z kontraktu → obrazek PNG jako `data:`; brakujące – wbudowane.
    /// Kolorystyka ich nie zmienia (jak ikon wbudowanych). Do okna idą razem z wbudowanymi
    /// (`icons::for_window`).
    #[serde(skip)]
    pub icons: BTreeMap<String, String>,
    /// Ikony dodatków z zestawu skórki (podkatalogi `icon_set`, od 0.9.22) – program podmienia nimi ikony
    /// z paczek dodatków, zanim trafią do okien.
    #[serde(skip)]
    pub addon_icons: AddonIcons,
    /// Ikona okien i zasobnika z zestawu skórki (od 0.9.22).
    #[serde(skip)]
    pub system_icons: SystemIcons,
    /// Ikony GIF: adres `data:` → pierwsza klatka (PNG) pokazywana przy wyłączonych animacjach.
    #[serde(rename = "skin_stills")]
    pub stills: BTreeMap<String, String>,
    /// Zestaw dźwięków skórki (`skin.sound_set`): katalog w paczce z plikami `<zdarzenie>.ogg|mp3|wav`;
    /// dźwięki czyta `Library::skin_sounds` (do okien nie trafiają).
    #[serde(skip)]
    pub sound_set: Option<String>,
    /// Opcje skórki (`skin.options`) – pola zakładki „Aktywna skórka” w „Dostosuj wygląd”.
    #[serde(rename = "skin_options")]
    pub options: Vec<crate::skin_options::SkinOption>,
    /// Polecane zestawy emotikon i dźwięków (`skin.suggests`) – do okien nie trafiają.
    #[serde(skip)]
    pub suggests: Suggests,
    /// Ekran powitalny (`skin.splash`) – obrazek czyta `Library::skin_splash`.
    #[serde(skip)]
    pub splash: Option<crate::splash::Splash>,
    /// Wygląd okien wtyczek (sekcja `plugins`, od 0.9.20) – do okien idzie osobno ([`crate::plugin_ui::style`]).
    #[serde(skip)]
    pub plugins: BTreeMap<String, crate::plugin_ui::SkinPlugin>,
}

/// Układ menu kompaktowego (wzór: menu kompaktowe kompozycji AQQ 3.0 – z zakładkami „Program”,
/// „Kontakty”, „Pomoc” jak Standard albo z podmenu „Kontakty” i „Pomoc” jak ProStandard, AQQ7).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CompactMenu {
    #[default]
    Tabs,
    Submenus,
}

/// Największy cień ramki (px) – obca skórka nie powiększy okien bez końca.
pub const MAX_FRAME_SHADOW: u32 = 32;

/// Kształt awatarów skórki – zawsze 1:1; koło przycina obrazek do okręgu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AvatarShape {
    #[default]
    Square,
    Circle,
}

/// Rodzaje zrzutów podglądu skórki (lista kontaktów, okno rozmowy).
pub const PREVIEW_KINDS: [&str; 2] = ["list", "chat"];
/// Największy zrzut podglądu.
pub const MAX_PREVIEW: usize = 1024 * 1024;

/// Sprawdza, czy dane to obrazek PNG, JPEG albo WebP (po sygnaturze, nie po nazwie).
fn preview_mime(data: &[u8]) -> Option<&'static str> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if data.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if data.len() > 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// Zrzut podglądu jako adres `data:` (sprawdzony: sygnatura obrazka, limit rozmiaru).
pub(crate) fn preview(files: &dyn Files, path: &str) -> Result<String, Error> {
    picture(files, path, &tr!("zrzut podglądu"))
}

/// Obrazek z paczki (PNG, JPEG, WebP do `MAX_PREVIEW`) jako adres `data:`; `what` – do komunikatu.
pub(crate) fn picture(files: &dyn Files, path: &str, what: &str) -> Result<String, Error> {
    let data = files.read(path, MAX_PREVIEW).ok_or_else(|| {
        Error::Package(tr!(
            "brak pliku ({what}) {path} albo jest za duży",
            what = what,
            path = path
        ))
    })?;
    let mime = preview_mime(&data).ok_or_else(|| {
        Error::Package(tr!(
            "{what} {path} nie jest obrazkiem PNG, JPEG ani WebP",
            what = what,
            path = path
        ))
    })?;
    Ok(data_uri(mime, &data))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Section {
    #[serde(default)]
    variables: BTreeMap<String, String>,
    #[serde(default)]
    stylesheet: Option<String>,
    /// Szablony HTML: nazwa z kontraktu → plik w paczce.
    #[serde(default)]
    templates: BTreeMap<String, String>,
    /// Wersja kontraktu skórek, według której skórka powstała (brak = 1).
    #[serde(default)]
    contract: Option<u32>,
    /// Zrzuty ekranu do podglądu: `list` / `chat` → plik PNG, JPEG albo WebP z paczki.
    #[serde(default)]
    preview: BTreeMap<String, String>,
    /// `false` – skórka blokuje zmianę kolorystyki.
    #[serde(default)]
    recolor: Option<bool>,
    /// `tabs` (brak) albo `submenus`.
    #[serde(default)]
    compact_menu: Option<CompactMenu>,
    /// `true` – skórka stylizuje własną ramkę okien (pasek tytułu rysuje program).
    #[serde(default)]
    frame: Option<bool>,
    /// `true` – ramka częściowo przezroczysta (wymaga `frame`).
    #[serde(default)]
    frame_transparent: Option<bool>,
    /// Cień ramki w px (0–[`MAX_FRAME_SHADOW`], wymaga `frame_transparent`).
    #[serde(default)]
    frame_shadow: Option<u32>,
    /// `square` (brak) albo `circle`.
    #[serde(default)]
    avatar: Option<AvatarShape>,
    /// Ikony: nazwa z kontraktu → plik PNG albo SVG z paczki (nadpisuje zestaw).
    #[serde(default)]
    icons: BTreeMap<String, String>,
    /// Zestaw ikon: katalog w paczce z plikami `<nazwa>.svg` / `.png`.
    #[serde(default)]
    icon_set: Option<String>,
    /// Zestaw dźwięków: katalog w paczce z plikami `<zdarzenie>.ogg` / `.mp3` / `.wav`.
    #[serde(default)]
    sound_set: Option<String>,
    /// Opcje skórki (włącz / wyłącz albo wybór).
    #[serde(default)]
    options: Vec<crate::skin_options::RawOption>,
    /// Polecane zestawy emotikon i dźwięków.
    #[serde(default)]
    suggests: Suggests,
    /// Ekran powitalny: obrazek i napis wersji.
    #[serde(default)]
    splash: Option<crate::splash::RawSplash>,
}

/// Ikony ze skórki w trakcie wczytywania: wspólny limit obrazków i nieruchome klatki GIF-ów.
struct IconLoad<'a> {
    files: &'a dyn Files,
    images: &'a mut usize,
    stills: BTreeMap<String, String>,
}

impl IconLoad<'_> {
    /// Plik ikony: `None` – nie ma go, błąd – za duży albo ponad wspólnym limitem.
    fn bytes(&mut self, path: &str) -> Result<Option<Vec<u8>>, Error> {
        let max = crate::icons::MAX_SKIN_ICON;
        let Some(data) = self.files.read(path, max + 1) else {
            return Ok(None);
        };
        if data.len() > max {
            return Err(Error::Package(tr!(
                "ikona {path} jest za duża",
                path = path
            )));
        }
        *self.images += data.len();
        if *self.images > MAX_IMAGES_TOTAL {
            return Err(Error::Package(tr!("obrazki skórki są za duże")));
        }
        Ok(Some(data))
    }

    /// Obrazek ikony (PNG, SVG, GIF – po zawartości) jako adres `data:`.
    fn uri(&mut self, path: &str, addon: bool) -> Result<Option<String>, Error> {
        let Some(data) = self.bytes(path)? else {
            return Ok(None);
        };
        let icon = crate::icons::check_skin_icon(path, &data, addon)
            .map_err(|e| Error::Package(tr!("ikona {error}", error = e)))?;
        let uri = data_uri(icon.mime, &data);
        if let Some(still) = icon.still {
            self.stills
                .insert(uri.clone(), data_uri("image/png", &still));
        }
        Ok(Some(uri))
    }

    /// Pierwszy istniejący plik `<stem>.svg|png|gif` (w tej kolejności).
    fn first(&mut self, stem: &str, addon: bool) -> Result<Option<String>, Error> {
        for ext in ICON_EXT {
            if let Some(uri) = self.uri(&format!("{stem}.{ext}"), addon)? {
                return Ok(Some(uri));
            }
        }
        Ok(None)
    }

    /// Ikona programu albo zasobnika (`app.png`, `tray.png`).
    fn system(&mut self, path: &str) -> Result<Option<Vec<u8>>, Error> {
        let Some(data) = self.bytes(path)? else {
            return Ok(None);
        };
        crate::icons::check_system_icon(path, &data).map_err(Error::Package)?;
        Ok(Some(data))
    }

    /// Ikony dodatków: `<dir>/<identyfikator dodatku>/<klucz>.<rozszerzenie>`. Dodatku nie musi być
    /// w programie; pliki o innych nazwach i rozszerzeniach są pomijane.
    fn addons(&mut self, dir: &str) -> Result<AddonIcons, Error> {
        let mut keys: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for path in self.files.list(dir) {
            let Some((id, file)) = path.split_once('/') else {
                continue;
            };
            let Some((key, ext)) = file.rsplit_once('.') else {
                continue;
            };
            if crate::is_valid_id(id) && crate::is_valid_id(key) && ICON_EXT.contains(&ext) {
                keys.entry(id.to_owned())
                    .or_default()
                    .insert(key.to_owned());
            }
        }
        if keys.len() > crate::icons::MAX_ADDON_DIRS {
            return Err(Error::Package(tr!(
                "zestaw ikon {dir}: ikony dla ponad {max} dodatków",
                dir = dir,
                max = crate::icons::MAX_ADDON_DIRS
            )));
        }
        let mut out = AddonIcons::new();
        for (id, keys) in keys {
            if keys.len() > crate::icons::MAX_ADDON_ICONS {
                return Err(Error::Package(tr!(
                    "zestaw ikon {dir}/{id}: ponad {max} ikon",
                    dir = dir,
                    id = id,
                    max = crate::icons::MAX_ADDON_ICONS
                )));
            }
            for key in keys {
                if let Some(uri) = self.first(&format!("{dir}/{id}/{key}"), true)? {
                    out.entry(id.clone()).or_default().insert(key, uri);
                }
            }
        }
        Ok(out)
    }
}

/// Rozszerzenia ikon w zestawie – gdy jest kilka plików o tej samej nazwie, wygrywa pierwsze.
const ICON_EXT: [&str; 3] = ["svg", "png", "gif"];

/// Ikony dodatków ze skórki: identyfikator dodatku → klucz ikony → adres `data:`.
pub type AddonIcons = BTreeMap<String, BTreeMap<String, String>>;

/// Ikony, które rysuje system (tylko komputer): okien programu i zasobnika – bajty PNG.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SystemIcons {
    pub app: Option<Vec<u8>>,
    /// Brak – ikona zasobnika jak ikona programu.
    pub tray: Option<Vec<u8>>,
}

/// Nazwa zmiennej: `--hk-` i małe litery, cyfry, `-` (do 48 znaków).
pub fn is_valid_variable(name: &str) -> bool {
    name.len() <= 48
        && name.strip_prefix("--hk-").is_some_and(|rest| {
            !rest.is_empty()
                && rest
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

/// Wartość zmiennej: bez znaków kończących deklarację i bez adresów.
pub fn is_valid_value(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    !value.trim().is_empty()
        && value.chars().count() <= MAX_VALUE
        && !value
            .chars()
            .any(|c| c.is_control() || matches!(c, ';' | '{' | '}' | '<' | '>' | '\\' | '@'))
        && !lower.contains("url(")
        && !lower.contains("image(")
        && !lower.contains("image-set(")
}

struct BuiltinFiles;

impl Files for BuiltinFiles {
    fn read(&self, path: &str, max: usize) -> Option<Vec<u8>> {
        let data = match path {
            "skin.css" => BUILTIN_CSS,
            "awatar.svg" => BUILTIN_AVATAR,
            "podglad/lista.png" => BUILTIN_PREVIEW_LIST,
            "podglad/rozmowa.png" => BUILTIN_PREVIEW_CHAT,
            _ => return None,
        };
        (data.len() <= max).then(|| data.to_vec())
    }
}

/// Skórka wbudowana, sprawdzana jak każda paczka (błąd – wygląd z samych arkuszy okien).
pub fn builtin() -> Result<Style, Error> {
    load(&Manifest::parse(BUILTIN_MANIFEST)?, &BuiltinFiles)
}

/// Zrzut podglądu skórki wbudowanej (`kind` – `list` albo `chat`).
pub fn builtin_preview(kind: &str) -> Result<Option<String>, Error> {
    let style = builtin()?;
    style
        .previews
        .get(kind)
        .map(|path| preview(&BuiltinFiles, path))
        .transpose()
}

/// Najwięcej szablonów w skórce.
pub const MAX_TEMPLATES: usize = 32;

/// Wczytuje skórkę z opisu i plików dodatku (instalacja: każdy błąd – odmowa).
pub(crate) fn load(m: &Manifest, files: &dyn Files) -> Result<Style, Error> {
    load_with(m, files, true)
}

/// Wczytuje skórkę zainstalowaną: szablon uszkodzony na dysku nie psuje całej skórki – zostaje
/// szablon wbudowany, a błąd trafia do `template_errors`.
pub(crate) fn load_installed(m: &Manifest, files: &dyn Files) -> Result<Style, Error> {
    load_with(m, files, false)
}

fn load_with(m: &Manifest, files: &dyn Files, strict: bool) -> Result<Style, Error> {
    let section: Section = serde_json::from_value(
        m.section("skin")
            .cloned()
            .ok_or_else(|| Error::Package(tr!("skórka bez części „skin”")))?,
    )
    .map_err(|e| Error::Package(tr!("część „skin”: {error}", error = e)))?;
    let contract = section.contract.unwrap_or(1);
    if contract == 0 {
        return Err(Error::Package(tr!("niedozwolona wersja kontraktu 0")));
    }
    if contract > crate::contract::VERSION {
        return Err(Error::Package(tr!(
            "skórka wymaga nowszej wersji programu (kontrakt skórek {contract}, program obsługuje do {known})",
            contract = contract,
            known = crate::contract::VERSION
        )));
    }
    if section.variables.len() > MAX_VARIABLES {
        return Err(Error::Package(tr!(
            "za dużo zmiennych (najwięcej {max})",
            max = MAX_VARIABLES
        )));
    }
    let mut variables = Vec::with_capacity(section.variables.len());
    for (name, value) in section.variables {
        if !is_valid_variable(&name) {
            return Err(Error::Package(tr!(
                "niedozwolona nazwa zmiennej „{name}” (tylko --hk-…)",
                name = name
            )));
        }
        if !is_valid_value(&value) {
            return Err(Error::Package(tr!(
                "niedozwolona wartość zmiennej {name}",
                name = name
            )));
        }
        variables.push((name, value.trim().to_owned()));
    }
    let mut images = 0usize;
    let css = match section.stylesheet {
        Some(path) => {
            let path = clean_path(&path).ok_or_else(|| {
                Error::Package(tr!("niedozwolona ścieżka arkusza {path}", path = path))
            })?;
            let bytes = files.read(&path, MAX_CSS).ok_or_else(|| {
                Error::Package(tr!("brak arkusza {path} albo jest za duży", path = path))
            })?;
            let text = String::from_utf8(bytes)
                .map_err(|_| Error::Package(tr!("arkusz {path} nie jest w UTF-8", path = path)))?;
            let dir = path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
            process_css(&text, dir, files, &mut images)?
        }
        None => String::new(),
    };
    if section.templates.len() > MAX_TEMPLATES {
        return Err(Error::Package(tr!(
            "za dużo szablonów (najwięcej {max})",
            max = MAX_TEMPLATES
        )));
    }
    let mut templates = BTreeMap::new();
    let mut template_errors = Vec::new();
    for (name, path) in &section.templates {
        let Some(spec) = crate::contract::contract().templates.get(name) else {
            return Err(Error::Package(tr!(
                "nieznany szablon „{name}” (spis szablonów – kontrakt skórek w DODATKI.md)",
                name = name
            )));
        };
        let result = clean_path(path)
            .ok_or_else(|| Error::Package(tr!("niedozwolona ścieżka szablonu {path}", path = path)))
            .and_then(|path| {
                let bytes = files.read(&path, template::MAX_BYTES).ok_or_else(|| {
                    Error::Package(tr!("brak szablonu {path} albo jest za duży", path = path))
                })?;
                let text = String::from_utf8(bytes).map_err(|_| {
                    Error::Package(tr!("szablon {path} nie jest w UTF-8", path = path))
                })?;
                let dir = path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
                template::parse(&path, &text, spec, files, dir, &mut images)
            });
        match result {
            Ok(tree) => {
                templates.insert(name.clone(), tree);
            }
            Err(e) if strict => return Err(e),
            Err(e) => template_errors.push(e.to_string()),
        }
    }
    let mut previews = BTreeMap::new();
    for (kind, path) in section.preview {
        if !PREVIEW_KINDS.contains(&kind.as_str()) {
            return Err(Error::Package(tr!(
                "nieznany rodzaj podglądu „{kind}” (dozwolone: list, chat)",
                kind = kind
            )));
        }
        let path = clean_path(&path).ok_or_else(|| {
            Error::Package(tr!("niedozwolona ścieżka podglądu {path}", path = path))
        })?;
        // Instalacja sprawdza plik; skórka na dysku – zrzut sprawdza dopiero odczyt podglądu.
        if strict {
            preview(files, &path)?;
        }
        previews.insert(kind, path);
    }
    let mut icons = BTreeMap::new();
    let mut addon_icons = AddonIcons::new();
    let mut system_icons = SystemIcons::default();
    let mut load = IconLoad {
        files,
        images: &mut images,
        stills: BTreeMap::new(),
    };
    // Zestaw ikon skórki (`icon_set`): katalog z plikami `<nazwa>.svg|png|gif` dla nazw z kontraktu;
    // `icons` nadpisuje pojedyncze, brakujące – z zestawu skórki domyślnej (wbudowanego). Podkatalogi
    // z identyfikatorem dodatku – ikony tego dodatku; `app.png`, `tray.png` – ikona okien i zasobnika.
    if let Some(dir) = &section.icon_set {
        let dir = clean_path(dir.trim_end_matches('/')).ok_or_else(|| {
            Error::Package(tr!("niedozwolony katalog zestawu ikon {dir}", dir = dir))
        })?;
        for name in crate::contract::contract().icons.keys() {
            if let Some(uri) = load.first(&format!("{dir}/{name}"), false)? {
                icons.insert(name.clone(), uri);
            }
        }
        addon_icons = load.addons(&dir)?;
        system_icons = SystemIcons {
            app: load.system(&format!("{dir}/app.png"))?,
            tray: load.system(&format!("{dir}/tray.png"))?,
        };
        if icons.is_empty() && addon_icons.is_empty() && system_icons == SystemIcons::default() {
            return Err(Error::Package(tr!(
                "zestaw ikon {dir} nie ma żadnej ikony (pliki <nazwa ze spisu>.svg, .png albo .gif, \
                 podkatalogi dodatków, app.png, tray.png)",
                dir = dir
            )));
        }
    }
    for (name, path) in &section.icons {
        if !crate::contract::contract().icons.contains_key(name) {
            return Err(Error::Package(tr!(
                "nieznana ikona „{name}” (spis ikon – kontrakt skórek w DODATKI.md)",
                name = name
            )));
        }
        let path = clean_path(path)
            .ok_or_else(|| Error::Package(tr!("niedozwolona ścieżka ikony {path}", path = path)))?;
        let uri = load
            .uri(&path, false)?
            .ok_or_else(|| Error::Package(tr!("brak ikony {path}", path = path)))?;
        icons.insert(name.clone(), uri);
    }
    let stills = load.stills;
    // Dźwięki skórki: przy instalacji sprawdzone całe, na dysku – dopiero przy odczycie.
    let sound_set = match &section.sound_set {
        Some(dir) => {
            if strict {
                crate::sounds::load_dir(files, dir)?;
            }
            Some(clean_path(dir.trim_end_matches('/')).ok_or_else(|| {
                Error::Package(tr!("niedozwolony katalog dźwięków {dir}", dir = dir))
            })?)
        }
        None => None,
    };
    // Uszkodzona część dla okien wtyczek nie psuje zainstalowanej skórki.
    let plugins = match crate::plugin_ui::load_skin(m, files, &mut images) {
        Ok(p) => p,
        Err(e) if strict => return Err(e),
        Err(e) => {
            template_errors.push(e.to_string());
            BTreeMap::new()
        }
    };
    if variables.is_empty()
        && css.is_empty()
        && section.templates.is_empty()
        && icons.is_empty()
        && addon_icons.is_empty()
        && system_icons == SystemIcons::default()
        && plugins.is_empty()
    {
        return Err(Error::Package(tr!(
            "skórka nie ma zmiennych, arkusza, szablonów ani ikon"
        )));
    }
    let frame = section.frame.unwrap_or(false);
    let frame_transparent = section.frame_transparent.unwrap_or(false);
    if frame_transparent && !frame {
        return Err(Error::Package(tr!(
            "„frame_transparent” działa tylko z własną ramką („frame”: true)"
        )));
    }
    let frame_shadow = section.frame_shadow.unwrap_or(0);
    if frame_shadow > MAX_FRAME_SHADOW {
        return Err(Error::Package(tr!(
            "„frame_shadow” – najwyżej {max} px",
            max = MAX_FRAME_SHADOW
        )));
    }
    if frame_shadow > 0 && !frame_transparent {
        return Err(Error::Package(tr!(
            "„frame_shadow” działa tylko z przezroczystą ramką („frame_transparent”: true)"
        )));
    }
    let options = crate::skin_options::parse(section.options)?;
    let suggests = section.suggests.check()?;
    let splash = section
        .splash
        .map(|raw| crate::splash::parse(raw, files, strict))
        .transpose()?;
    let outside_contract = crate::contract::outside_contract(&css);
    Ok(Style {
        variables,
        css,
        templates,
        template_errors,
        outside_contract,
        recolor: section.recolor.unwrap_or(true),
        compact_menu: section.compact_menu.unwrap_or_default(),
        frame,
        frame_transparent,
        frame_shadow,
        sound_set,
        avatar: section.avatar.unwrap_or_default(),
        previews,
        icons,
        addon_icons,
        system_icons,
        stills,
        options,
        suggests,
        splash,
        plugins,
    })
}

/// Sprawdza arkusz i zamienia `url(obrazek)` na `data:`; `dir` – katalog arkusza w dodatku.
pub(crate) fn process_css(
    css: &str,
    dir: &str,
    files: &dyn Files,
    total: &mut usize,
) -> Result<String, Error> {
    let stripped = strip_comments(css)?;
    let css = stripped.as_str();
    let lower = css.to_ascii_lowercase();
    if lower.contains("@import") {
        return Err(Error::Package(tr!("arkusz nie może używać @import")));
    }
    if css.contains('\\') {
        return Err(Error::Package(tr!(
            "arkusz nie może zawierać znaku „\\” (zamiast sekwencji wpisz sam znak)"
        )));
    }
    if css.contains('\0') {
        return Err(Error::Package(tr!("arkusz zawiera znak NUL")));
    }
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(at) = rest.to_ascii_lowercase().find("url(") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 4..];
        let end = after
            .find(')')
            .ok_or_else(|| Error::Package(tr!("niezamknięte url( w arkuszu")))?;
        let arg = after[..end]
            .trim()
            .trim_matches(|c| c == '"' || c == '\'')
            .trim();
        let uri = if arg.to_ascii_lowercase().starts_with("data:image/") {
            if arg.len() > MAX_IMAGE * 2 {
                return Err(Error::Package(tr!("za duży obrazek data: w arkuszu")));
            }
            *total += arg.len();
            arg.to_owned()
        } else {
            let rel = if dir.is_empty() {
                arg.to_owned()
            } else {
                format!("{dir}/{arg}")
            };
            let path = clean_path(&rel)
                .filter(|_| !arg.contains(':'))
                .ok_or_else(|| {
                    Error::Package(tr!(
                        "adres „{arg}” w arkuszu – dozwolone tylko obrazki z katalogu skórki",
                        arg = arg
                    ))
                })?;
            let mime = mime(&path)
                .filter(|m| m.starts_with("image/"))
                .ok_or_else(|| Error::Package(tr!("{path} nie jest obrazkiem", path = path)))?;
            let data = files.read(&path, MAX_IMAGE).ok_or_else(|| {
                Error::Package(tr!("brak obrazka {path} albo jest za duży", path = path))
            })?;
            *total += data.len();
            data_uri(mime, &data)
        };
        if *total > MAX_IMAGES_TOTAL {
            return Err(Error::Package(tr!("za dużo obrazków w arkuszu")));
        }
        out.push_str("url(\"");
        out.push_str(&uri.replace('"', "%22"));
        out.push_str("\")");
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Arkusz bez komentarzy `/* … */` (sprawdzamy tylko to, co przeglądarka wykona).
fn strip_comments(css: &str) -> Result<String, Error> {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(at) = rest.find("/*") {
        out.push_str(&rest[..at]);
        let end = rest[at + 2..]
            .find("*/")
            .ok_or_else(|| Error::Package(tr!("niezamknięty komentarz w arkuszu")))?;
        out.push(' ');
        rest = &rest[at + 2 + end + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct Mem(HashMap<&'static str, Vec<u8>>);
    impl Files for Mem {
        fn read(&self, path: &str, max: usize) -> Option<Vec<u8>> {
            self.0.get(path).filter(|d| d.len() <= max).cloned()
        }

        fn list(&self, dir: &str) -> Vec<String> {
            crate::list_names(self.0.keys().copied(), dir)
        }
    }

    fn manifest(skin: &str) -> Manifest {
        let json =
            format!(r#"{{"format":1,"kind":"skin","id":"test","name":"Test","skin":{skin}}}"#);
        Manifest::parse(json.as_bytes()).unwrap()
    }

    fn files() -> Mem {
        Mem(HashMap::from([
            (
                "skin.css",
                b"body { background: url('img/tlo.png') }".to_vec(),
            ),
            ("img/tlo.png", b"\x89PNG".to_vec()),
            (
                "evil.css",
                b"a { background: url(https://zly.pl/x.png) }".to_vec(),
            ),
            ("imp.css", b"@IMPORT 'x.css';".to_vec()),
            ("esc.css", b"a { b: u\\72l(x) }".to_vec()),
            ("up.css", b"a { b: url(../x.png) }".to_vec()),
            (
                "comment.css",
                b"/* @import i url(http://x) */ a { b: c }".to_vec(),
            ),
            ("open.css", b"a { b: c } /* bez ko\xc5\x84ca".to_vec()),
        ]))
    }

    #[test]
    fn variables_and_images() {
        let s = load(
            &manifest(r##"{"variables":{"--hk-bg":"#101820"},"stylesheet":"skin.css"}"##),
            &files(),
        )
        .unwrap();
        assert_eq!(s.variables, [("--hk-bg".into(), "#101820".into())]);
        assert!(s.css.contains("url(\"data:image/png;base64,iVBORw==\")"));
    }

    #[test]
    fn rejects_dangerous_css() {
        let ok = load(&manifest(r#"{"stylesheet":"comment.css"}"#), &files()).unwrap();
        assert_eq!(ok.css.trim(), "a { b: c }");
        for css in [
            "evil.css", "imp.css", "esc.css", "up.css", "brak.css", "open.css",
        ] {
            let m = manifest(&format!(r#"{{"stylesheet":"{css}"}}"#));
            assert!(load(&m, &files()).is_err(), "{css}");
        }
    }

    #[test]
    fn suggests() {
        let vars = r##""variables":{"--hk-bg":"#000"}"##;
        let s = load(&manifest(&format!("{{{vars}}}")), &files()).unwrap();
        assert!(s.suggests.is_empty());
        let m = manifest(&format!(
            r#"{{{vars},"suggests":{{"emoticons":"kropki","sounds":"dzwonki-2"}}}}"#
        ));
        let s = load(&m, &files()).unwrap();
        assert_eq!(s.suggests.emoticons.as_deref(), Some("kropki"));
        assert_eq!(s.suggests.sounds.as_deref(), Some("dzwonki-2"));
        // Zły identyfikator, nieznany rodzaj, nie-napis – odmowa instalacji.
        for bad in [
            r#""suggests":{"emoticons":"../x"}"#,
            r#""suggests":{"emoticons":"Duze"}"#,
            r#""suggests":{"plugin":"x"}"#,
            r#""suggests":{"sounds":1}"#,
        ] {
            let m = manifest(&format!("{{{vars},{bad}}}"));
            assert!(load(&m, &files()).is_err(), "{bad}");
        }
    }

    #[test]
    fn previews_recolor_and_compact_menu() {
        let vars = r##""variables":{"--hk-bg":"#000"}"##;
        let mut f = files();
        f.0.insert("p/lista.png", b"\x89PNG\r\n\x1a\nreszta".to_vec());
        f.0.insert("p/rozmowa.jpg", vec![0xff, 0xd8, 0xff, 0xe0, 1, 2]);
        f.0.insert("p/udaje.png", b"<svg onload=x>".to_vec());
        f.0.insert("p/duzy.png", vec![0x89; MAX_PREVIEW + 1]);
        let s = load(&manifest(&format!("{{{vars}}}")), &f).unwrap();
        assert!(s.recolor);
        assert_eq!(s.compact_menu, CompactMenu::Tabs);
        assert!(!s.frame);
        assert!(!s.frame_transparent);
        assert_eq!(s.frame_shadow, 0);
        assert_eq!(s.avatar, AvatarShape::Square);
        assert!(s.previews.is_empty());

        let m = manifest(&format!(
            r#"{{{vars},"preview":{{"list":"p/lista.png","chat":"p/rozmowa.jpg"}},"recolor":false,"compact_menu":"submenus","frame":true,"frame_transparent":true,"frame_shadow":12,"avatar":"circle"}}"#
        ));
        let s = load(&m, &f).unwrap();
        assert!(!s.recolor);
        assert!(s.frame);
        assert!(s.frame_transparent);
        assert_eq!(s.frame_shadow, 12);
        assert_eq!(s.avatar, AvatarShape::Circle);
        assert_eq!(s.compact_menu, CompactMenu::Submenus);
        assert_eq!(s.previews.len(), 2);
        assert!(
            preview(&f, "p/lista.png")
                .unwrap()
                .starts_with("data:image/png;base64,")
        );
        assert!(
            preview(&f, "p/rozmowa.jpg")
                .unwrap()
                .starts_with("data:image/jpeg;base64,")
        );

        // Zły rodzaj, ścieżka, plik nie-obrazek, za duży, brak – odmowa instalacji.
        for bad in [
            r#""preview":{"okno":"p/lista.png"}"#,
            r#""preview":{"list":"../lista.png"}"#,
            r#""preview":{"list":"p/udaje.png"}"#,
            r#""preview":{"list":"p/duzy.png"}"#,
            r#""preview":{"list":"p/brak.png"}"#,
            r#""compact_menu":"wstazka""#,
            r#""recolor":"tak""#,
            r#""frame":"tak""#,
            r#""frame_transparent":1"#,
            r#""frame_transparent":true"#,
            r#""frame":false,"frame_transparent":true"#,
            r#""frame":true,"frame_transparent":true,"frame_shadow":33"#,
            r#""frame":true,"frame_transparent":true,"frame_shadow":-1"#,
            r#""frame":true,"frame_transparent":true,"frame_shadow":"8px""#,
            r#""frame":true,"frame_shadow":8"#,
            r#""avatar":"owal""#,
            r#""avatar":true"#,
        ] {
            let m = manifest(&format!("{{{vars},{bad}}}"));
            assert!(load(&m, &f).is_err(), "{bad}");
        }
        // Skórka na dysku: zrzut sprawdza dopiero odczyt podglądu (skórka działa dalej).
        let m = manifest(&format!(r#"{{{vars},"preview":{{"list":"p/udaje.png"}}}}"#));
        let s = load_installed(&m, &f).unwrap();
        assert!(preview(&f, &s.previews["list"]).is_err());
    }

    #[test]
    fn skin_icons_png_from_the_contract_only() {
        let mut f = files();
        f.0.insert("i/ust.png", b"\x89PNG\r\n\x1a\nikona".to_vec());
        f.0.insert("i/udaje.png", b"<svg onload=x>".to_vec());
        f.0.insert("i/duza.png", vec![0x89; crate::icons::MAX_SKIN_ICON + 1]);
        f.0.insert(
            "i/ust.svg",
            br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M0 0h16"/></svg>"#
                .to_vec(),
        );
        f.0.insert(
            "i/zla.svg",
            br#"<svg viewBox="0 0 16 16" onload="alert(1)"><path/></svg>"#.to_vec(),
        );
        // Same ikony wystarczą na skórkę.
        let s = load(&manifest(r#"{"icons":{"settings":"i/ust.png"}}"#), &f).unwrap();
        assert!(s.icons["settings"].starts_with("data:image/png;base64,"));
        let s = load(&manifest(r#"{"icons":{"settings":"i/ust.svg"}}"#), &f).unwrap();
        assert!(s.icons["settings"].starts_with("data:image/svg+xml;base64,"));
        for bad in [
            r#"{"icons":{"nie-ma-takiej":"i/ust.png"}}"#,
            r#"{"icons":{"settings":"../ust.png"}}"#,
            r#"{"icons":{"settings":"i/udaje.png"}}"#,
            r#"{"icons":{"settings":"i/duza.png"}}"#,
            r#"{"icons":{"settings":"i/brak.png"}}"#,
            r#"{"icons":{"settings":"i/zla.svg"}}"#,
        ] {
            assert!(load(&manifest(bad), &f).is_err(), "{bad}");
        }
    }

    #[test]
    fn skin_sound_set_is_checked_at_install() {
        let vars = r##""variables":{"--hk-bg":"#000"}"##;
        let mut f = files();
        f.0.insert("dzwieki/message_in.ogg", b"OggS".to_vec());
        f.0.insert("pusty/czytaj.txt", b"nic".to_vec());
        let s = load(
            &manifest(&format!(r#"{{{vars},"sound_set":"dzwieki/"}}"#)),
            &f,
        )
        .unwrap();
        assert_eq!(s.sound_set.as_deref(), Some("dzwieki"));
        assert!(
            load(&manifest(&format!("{{{vars}}}")), &f)
                .unwrap()
                .sound_set
                .is_none()
        );
        for bad in [
            r#""sound_set":"pusty""#,
            r#""sound_set":"brak""#,
            r#""sound_set":"../dzwieki""#,
            r#""sound_set":true"#,
        ] {
            let m = manifest(&format!("{{{vars},{bad}}}"));
            assert!(load(&m, &f).is_err(), "{bad}");
        }
        // Na dysku: katalog bez dźwięków nie psuje skórki (błąd dopiero przy odczycie dźwięków).
        let m = manifest(&format!(r#"{{{vars},"sound_set":"pusty"}}"#));
        assert!(load_installed(&m, &f).is_ok());
    }

    #[test]
    fn skin_icon_set_from_a_folder_with_overrides() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M0 0h16"/></svg>"#;
        let mut f = files();
        f.0.insert("ikony/settings.svg", svg.to_vec());
        f.0.insert("ikony/state-away.png", b"\x89PNG\r\n\x1a\nikona".to_vec());
        f.0.insert("ikony/nieznana.svg", svg.to_vec());
        f.0.insert("inne/history.png", b"\x89PNG\r\n\x1a\ninna".to_vec());
        f.0.insert(
            "zle/settings.svg",
            br#"<svg viewBox="0 0 16 16" onload="x"></svg>"#.to_vec(),
        );
        f.0.insert(
            "duze/settings.png",
            vec![0x89; crate::icons::MAX_SKIN_ICON + 1],
        );
        f.0.insert("pusty/czytaj.txt", b"nic".to_vec());
        // Zestaw: nazwy z kontraktu, pliki spoza spisu pomijane; `icons` nadpisuje i dokłada.
        let s = load(
            &manifest(r#"{"icon_set":"ikony/","icons":{"settings":"inne/history.png","history":"inne/history.png"}}"#),
            &f,
        )
        .unwrap();
        assert_eq!(s.icons.len(), 3);
        assert!(s.icons["state-away"].starts_with("data:image/png;base64,"));
        assert!(s.icons["settings"].starts_with("data:image/png;base64,"));
        assert!(!s.icons.contains_key("nieznana"));
        let s = load(&manifest(r#"{"icon_set":"ikony"}"#), &f).unwrap();
        assert!(s.icons["settings"].starts_with("data:image/svg+xml;base64,"));
        // Brakujące – z zestawu domyślnego (wbudowanego).
        let all = crate::icons::for_window(&s.icons);
        assert_eq!(all.len(), crate::icons::builtin().len());
        assert!(all.iter().any(|i| i.name == "history" && !i.url.is_empty()));
        for bad in [
            r#"{"icon_set":"../ikony"}"#,
            r#"{"icon_set":"/ikony"}"#,
            r#"{"icon_set":"zle"}"#,
            r#"{"icon_set":"duze"}"#,
            r#"{"icon_set":"pusty"}"#,
            r#"{"icon_set":"brak"}"#,
            r#"{"icon_set":7}"#,
        ] {
            assert!(load(&manifest(bad), &f).is_err(), "{bad}");
        }
    }

    /// GIF o podanym boku i liczbie klatek.
    fn gif(side: u16, frames: usize) -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = gif::Encoder::new(&mut out, side, side, &[0, 0, 0, 255, 0, 0]).unwrap();
        for _ in 0..frames {
            enc.write_frame(&gif::Frame {
                width: side,
                height: side,
                buffer: vec![1; usize::from(side) * usize::from(side)].into(),
                ..gif::Frame::default()
            })
            .unwrap();
        }
        drop(enc);
        out
    }

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        let mut wr = enc.write_header().unwrap();
        wr.write_image_data(&vec![7; (w * h * 4) as usize]).unwrap();
        wr.finish().unwrap();
        out
    }

    #[test]
    fn icon_set_gif_is_checked_and_has_a_still_frame() {
        let m = manifest(r#"{"icon_set":"i"}"#);
        let with = |name: &'static str, data: Vec<u8>| {
            let mut f = files();
            f.0.insert(name, data);
            load(&m, &f)
        };
        let s = with("i/state-connecting.gif", gif(16, 3)).unwrap();
        let uri = &s.icons["state-connecting"];
        assert!(uri.starts_with("data:image/gif;base64,"));
        assert!(s.stills[uri].starts_with("data:image/png;base64,"));
        with("i/state-connecting.gif", gif(64, 100)).unwrap();
        for bad in [
            gif(65, 1),
            gif(8, 101),
            gif(16, 3)[..40].to_vec(),
            b"GIF89a".to_vec(),
        ] {
            assert!(with("i/state-connecting.gif", bad).is_err());
        }
        // Kilka plików o tej samej nazwie: SVG, potem PNG, na końcu GIF.
        let mut f = files();
        f.0.insert("i/settings.gif", gif(16, 1));
        f.0.insert("i/settings.png", png(16, 16));
        let s = load(&m, &f).unwrap();
        assert!(s.icons["settings"].starts_with("data:image/png;"));
        assert!(s.stills.is_empty());
    }

    #[test]
    fn icon_set_replaces_addon_icons() {
        let m = manifest(r#"{"icon_set":"i"}"#);
        let mut f = files();
        for name in [
            "i/gg/available.png",
            "i/gg/free_chat.png",
            "i/gg/czytaj.txt",
            "i/gg/glebiej/away.png",
            "i/Zła nazwa/away.png",
            "i/niezainstalowany/cmd-search.png",
        ] {
            f.0.insert(name, png(16, 16));
        }
        f.0.insert("i/gg/away.gif", gif(16, 2));
        let s = load(&m, &f).unwrap();
        assert!(s.icons.is_empty());
        let gg: Vec<&String> = s.addon_icons["gg"].keys().collect();
        assert_eq!(gg, ["available", "away", "free_chat"]);
        assert!(s.stills.contains_key(&s.addon_icons["gg"]["away"]));
        assert_eq!(s.addon_icons.len(), 2);
        // Błędny plik – odmowa instalacji, jak przy ikonach programu.
        f.0.insert("i/gg/busy.png", b"nie obrazek".to_vec());
        assert!(load(&m, &f).is_err());
    }

    #[test]
    fn icon_set_has_the_program_and_tray_icon() {
        let m = manifest(r#"{"icon_set":"i"}"#);
        let with = |data: Vec<u8>| {
            let mut f = files();
            f.0.insert("i/app.png", data);
            load(&m, &f)
        };
        let s = with(png(64, 64)).unwrap();
        assert_eq!(s.system_icons.app, Some(png(64, 64)));
        assert_eq!(s.system_icons.tray, None);
        for bad in [
            png(8, 8),
            png(32, 16),
            gif(32, 1),
            png(64, 64)[..60].to_vec(),
        ] {
            assert!(with(bad).is_err());
        }
    }

    #[test]
    fn builtin_has_previews() {
        let s = builtin().unwrap();
        assert_eq!(s.compact_menu, CompactMenu::Tabs);
        assert!(s.recolor);
        for kind in PREVIEW_KINDS {
            let uri = builtin_preview(kind).unwrap().unwrap();
            assert!(uri.starts_with("data:image/png;base64,"), "{kind}");
        }
        assert_eq!(builtin_preview("okno").unwrap(), None);
    }

    #[test]
    fn builtin_is_standard_2_6_modern() {
        let s = builtin().unwrap();
        assert!(s.variables.iter().any(|(n, _)| n == "--hk-accent"));
        assert!(s.css.contains("@media (pointer: coarse)"));
        // Jedyny obrazek to zastępczy awatar, już wstawiony do arkusza.
        assert_eq!(s.css.matches("url(").count(), 1);
        assert!(s.css.contains("url(\"data:image/svg+xml;base64,"));
    }

    #[test]
    fn rejects_bad_variables() {
        for v in [
            r#"{"--inne":"red"}"#,
            r#"{"--hk-bg":"red; } body { x: y"}"#,
            r#"{"--hk-bg":"url(x.png)"}"#,
            r#"{"--hk-bg":""}"#,
        ] {
            let m = manifest(&format!(r#"{{"variables":{v}}}"#));
            assert!(load(&m, &files()).is_err(), "{v}");
        }
        assert!(load(&manifest("{}"), &files()).is_err());
        assert!(load(&manifest(r#"{"inne":1}"#), &files()).is_err());
    }

    #[test]
    fn contract_version_is_checked() {
        let vars = r##""variables":{"--hk-bg":"#000"}"##;
        assert!(load(&manifest(&format!("{{{vars}}}")), &files()).is_ok());
        assert!(load(&manifest(&format!("{{{vars},\"contract\":1}}")), &files()).is_ok());
        let e = load(&manifest(&format!("{{{vars},\"contract\":99}}")), &files()).unwrap_err();
        assert!(e.to_string().contains("nowszej wersji programu"), "{e}");
        assert!(load(&manifest(&format!("{{{vars},\"contract\":0}}")), &files()).is_err());
    }

    #[test]
    fn parts_outside_contract_are_listed() {
        let m = manifest(r#"{"stylesheet":"skin.css"}"#);
        let mut f = files();
        f.0.insert("skin.css", b".contact, .obca { color: red }".to_vec());
        assert_eq!(load(&m, &f).unwrap().outside_contract, [".obca"]);
    }

    #[test]
    fn templates_are_checked_strictly_on_install_and_leniently_on_disk() {
        let m = manifest(r#"{"templates":{"group":"t/grupa.html","contact":"t/kontakt.html"}}"#);
        let mut f = files();
        f.0.insert(
            "t/grupa.html",
            b"<div class=\"sk-linia\">{{name}}</div>".to_vec(),
        );
        f.0.insert(
            "t/kontakt.html",
            b"<div>{{name}}<script></script></div>".to_vec(),
        );
        let e = load(&m, &f).unwrap_err().to_string();
        assert!(
            e.contains("t/kontakt.html, wiersz 1: niedozwolony element <script>"),
            "{e}"
        );
        let style = load_installed(&m, &f).unwrap();
        assert!(style.templates.contains_key("group"));
        assert!(!style.templates.contains_key("contact"));
        assert_eq!(style.template_errors.len(), 1);
        // Obrazek szablonu – z katalogu pliku szablonu.
        f.0.insert(
            "t/kontakt.html",
            b"<div>{{name}}<img src=\"tlo.png\" alt=\"\"></div>".to_vec(),
        );
        f.0.insert("t/tlo.png", b"\x89PNG".to_vec());
        let style = load(&m, &f).unwrap();
        let json = serde_json::to_string(&style.templates["contact"]).unwrap();
        assert!(json.contains("data:image/png;base64,"), "{json}");
    }

    #[test]
    fn template_names_paths_and_counts() {
        let e = load(&manifest(r#"{"templates":{"frmMain":"x.html"}}"#), &files()).unwrap_err();
        assert!(e.to_string().contains("nieznany szablon"), "{e}");
        let e = load(
            &manifest(r#"{"templates":{"group":"../x.html"}}"#),
            &files(),
        )
        .unwrap_err();
        assert!(e.to_string().contains("ścieżka"), "{e}");
        let e = load(
            &manifest(r#"{"templates":{"group":"brak.html"}}"#),
            &files(),
        )
        .unwrap_err();
        assert!(e.to_string().contains("brak szablonu"), "{e}");
    }
}
