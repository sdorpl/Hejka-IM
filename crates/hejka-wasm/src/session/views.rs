//! Widoki wtyczki sieci (API 3, od 0.9.8): okna (na Androidzie – widoki), gdy `dialog` nie
//! wystarcza – listy, tabele z wyborem wiersza, galerie, pola i przyciski, kilka naraz i bez
//! czekania na odpowiedź.
//!
//! Treść jest **deklaratywna**: wtyczka podaje bloki (`text`, `list`, `table`, `images`, `fields`,
//! `buttons`), program je sprawdza tutaj i sam składa okno – bez HTML ani skryptów wtyczki (te
//! same zasady co `dialog`). Akcje: `view-open` (otwarcie albo podmiana treści, ten sam `view`),
//! `view-close`. Zdarzenia: `view-event` (przycisk, wybrany element listy albo wiersz tabeli,
//! wartości pól) i `view-closed` (zamknięte przez użytkownika). Odpowiedź z okna jest obca: sesja
//! przyjmuje tylko przyciski i elementy z treści otwartego widoku.
//!
//! Od 0.9.15: blok `section` (tytuł) dzieli widok na sekcje – okno pokazuje je z nawigacją z boku
//! (np. ustawienia serwera), do [`MAX_BLOCKS`] bloków; pole z `options` (wybór z listy) albo
//! `check` (przełącznik, wartość „1” albo pusta), pole z `send: true` wysyła `view-event`
//! z `field` od razu po zmianie; przycisk z `danger: true` – w kolorze ostrzeżenia. Starszy
//! program odrzuca blok `section` – wtyczka sprawdza wersję programu.
//!
//! Od 0.9.20 („Widoki dodatków 2”, `docs/PLAN.md`): grupy, ikony, liczniki i działy ostrzegawcze
//! sekcji; pasek niezapisanych zmian (`commit: "bar"` → `action: "save"`); bogatsze elementy listy
//! (kolor, ikona, licznik, wcięcie, nagłówek, przełącznik w wierszu, menu „⋮”, filtr, przeciąganie);
//! przycisk główny (`primary`). Nowe pola są opcjonalne – starszy program je pomija. Podstrona: widok
//! z `back` (tytuł powrotu → `action: "back"`) i `tabs` (zakładki z blokami → `tab` z numerem). Blok
//! `perms` – uprawnienia w grupach: przełącznik albo trzy stany (`allow`, `inherit`, `deny`). Pola: kolor
//! (`color`, `palette`), liczba (`number`), przedział (`range`), wybór kartami (`choice: "cards"`) albo
//! symbolami (`style: "symbols"`). Tabela: `rowMenu` i obrazek wiersza. Bloki `notice` (ostrzeżenie
//! z przyciskami) i `person` (karta osoby). Plik użytkownika: pole `image` (kształt podglądu) i przycisk
//! z `file` – okno wybiera plik, tu sprawdzany jest typ po zawartości i rozmiar. `view-patch` podmienia
//! bloki o podanych `id`; `busy: "wait"` – blok albo przycisk czeka na odpowiedź wtyczki. Szkielety okna
//! (`layout`: `sections`, `settings`, `form`, `master-detail`, `wizard`) i bloki układu (`row`, `card`,
//! `collapse`, `divider`) – rysuje je program, wtyczka podaje bloki do miejsc. Z kontraktem okien
//! (`ui-contract.json`) bloki, elementy list, wiersze i przyciski mają `part`, `state` i `vars`, a bloki
//! i elementy list – `hook` (szablon ze skórki albo wtyczki) ze znacznikami `markers`.

use hejka_core::tr;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use hejka_core::plugin_ui::{self, ViewUi};
use hejka_core::{contact, media};
use serde_json::{Map, Value, json};
use unicode_segmentation::UnicodeSegmentation;

use super::Session;
use super::dialog::{
    MAX_SYMBOL, RANGE_LIMIT, card, dialog_image, line, lines, range_value, valid_field_name,
};

/// Najwięcej otwartych widoków jednej sesji (konta).
pub const MAX_VIEWS: usize = 4;
/// Najwięcej bloków w widoku (od 0.9.21; 0.9.15–0.9.20 – 64, starszy program – 24).
pub const MAX_BLOCKS: usize = 128;
/// Najwięcej pól całego widoku (pola są w kilku blokach, np. w sekcjach).
pub const MAX_VIEW_VALUES: usize = 32;
/// Najwięcej pozycji wyboru pola.
pub const MAX_VIEW_OPTIONS: usize = 50;
/// Najwięcej elementów listy i wierszy tabeli.
pub const MAX_ITEMS: usize = 200;
pub const MAX_VIEW_ROWS: usize = 500;
/// Najwięcej kolumn tabeli.
pub const MAX_VIEW_COLUMNS: usize = 8;
/// Najwięcej przycisków i pól w bloku.
pub const MAX_VIEW_BUTTONS: usize = 8;
pub const MAX_VIEW_FIELDS: usize = 8;
/// Obrazki widoku: liczba i łączny rozmiar (każdy do 256 KiB, jak w `dialog`).
pub const MAX_VIEW_IMAGES: usize = 16;
pub const MAX_VIEW_IMAGE_BYTES: usize = 2 * 1024 * 1024;
/// Tytuł, tekst bloku, etykiety, komórki, opisy (znaki).
pub const MAX_VIEW_TITLE: usize = 80;
pub const MAX_VIEW_TEXT: usize = 4000;
pub const MAX_VIEW_LABEL: usize = 120;
pub const MAX_VIEW_CELL: usize = 200;
pub const MAX_VIEW_DESC: usize = 300;
/// Pole tekstowe widoku: domyślna i największa długość wartości.
pub const VIEW_FIELD_DEFAULT: usize = 200;
pub const VIEW_FIELD_MAX: usize = 2000;
/// Od 0.9.20: nagłówek grupy sekcji i tytuł powrotu (znaki).
pub const MAX_VIEW_GROUP: usize = 40;
/// Licznik sekcji albo elementu listy (np. „5”, „18/50”) – znaki.
pub const MAX_VIEW_BADGE: usize = 8;
/// Ikona – jeden znak widziany (emoji z łącznikami też), najwyżej tyle bajtów.
pub const MAX_VIEW_ICON_BYTES: usize = 32;
/// Menu „⋮” elementu: najwięcej pozycji i znaków pozycji.
pub const MAX_VIEW_MENU: usize = 8;
pub const MAX_VIEW_MENU_LABEL: usize = 40;
/// Stany z kontraktu wtyczki na jednym elemencie (`state`, rozdzielone odstępem).
pub const MAX_VIEW_STATES: usize = 4;
/// Najgłębsze wcięcie elementu listy.
pub const MAX_VIEW_INDENT: u64 = 3;
/// Najwięcej zakładek podstrony (`tabs`); bloki zakładek liczą się do [`MAX_BLOCKS`].
pub const MAX_VIEW_TABS: usize = 8;
/// Blok uprawnień: najwięcej pozycji w widoku (poza limitem pól) i grup w bloku.
pub const MAX_VIEW_PERMS: usize = 100;
pub const MAX_VIEW_PERM_GROUPS: usize = 20;
/// Kolory palety pola koloru.
pub const MAX_VIEW_PALETTE: usize = 20;
/// Możliwości pola z symbolami (`style: "symbols"`) i przyciski ostrzeżenia (`notice`).
pub const MAX_VIEW_SYMBOLS: usize = 6;
pub const MAX_NOTICE_BUTTONS: usize = 2;
/// Zagnieżdżenie bloków układu (`row`, `card`, `collapse`) i bloki obok siebie w `row`.
pub const MAX_VIEW_NEST: usize = 2;
pub const MAX_VIEW_ROW: usize = 3;
/// Kroki kreatora (`wizard`).
pub const MAX_VIEW_STEPS: usize = 10;
/// Szkielety okna; nieznany – `sections`.
const LAYOUTS: &[&str] = &["sections", "settings", "form", "master-detail", "wizard"];
/// Plik z okna widoku (pole `image`, przycisk z `file`) – granica i wartość domyślna `max_bytes`.
/// Z zapasem na base64 mieści się w limicie wiadomości dla wtyczki (6 MiB, `sandbox.rs`).
pub const MAX_VIEW_FILE: usize = 4 * 1024 * 1024;
/// Wartości uprawnienia w trybie `toggle` i `tri`.
/// Rozmiar osobnego okna widoku (`window`) – granice podpowiedzi wtyczki (px logiczne).
pub const VIEW_WINDOW_WIDTH: (u64, u64) = (320, 1600);
pub const VIEW_WINDOW_HEIGHT: (u64, u64) = (240, 1200);

const PERM_TOGGLE: &[&str] = &["1", ""];
const PERM_TRI: &[&str] = &["allow", "inherit", "deny"];

/// Od 0.9.20: pole z wartością o ustalonej postaci.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Rule {
    /// `#rrggbb`.
    Color,
    /// Liczba całkowita w granicach.
    Number(i64, i64),
    /// Przedział „od,do” w granicach.
    Range(i64, i64),
}

impl Rule {
    /// Wartość w postaci dla wtyczki i okna; `None` – zła.
    fn check(self, t: &str) -> Option<String> {
        match self {
            Rule::Color => is_color(t).then(|| t.to_ascii_lowercase()),
            Rule::Number(lo, hi) => t
                .trim()
                .parse::<i64>()
                .ok()
                .filter(|n| (lo..=hi).contains(n))
                .map(|n| n.to_string()),
            Rule::Range(lo, hi) => range_value(t, lo, hi).map(|(a, b)| format!("{a},{b}")),
        }
    }
}

fn is_color(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c.bytes().skip(1).all(|b| b.is_ascii_hexdigit())
}

/// Rodzaj pliku, o który prosi pole albo przycisk.
#[derive(Debug, Clone, Copy, PartialEq)]
enum FileKind {
    Image,
    Audio,
}

/// Plik z okna: `{name, data}` (base64) → `{name, type, data}`; typ po zawartości (obrazek PNG, JPEG,
/// GIF, WebP albo nagranie OGG, MP3), nazwa bez ścieżki. Program sprawdza nim plik od razu, żeby
/// pokazać błąd użytkownikowi; sesja – jeszcze raz, z rodzajem i limitem z treści widoku.
pub fn view_file(data: &Value) -> Result<Value, String> {
    checked_file(data, MAX_VIEW_FILE).map(|(v, _)| v)
}

fn checked_file(data: &Value, max: usize) -> Result<(Value, FileKind), String> {
    let too_big = || tr!("Plik jest za duży (najwięcej {max} KiB)", max = max / 1024);
    let b64 = data.get("data").and_then(Value::as_str).unwrap_or_default();
    if b64.len() > max / 3 * 4 + 8 {
        return Err(too_big());
    }
    let bytes = B64.decode(b64).map_err(|_| tr!("Nieczytelny plik"))?;
    if bytes.len() > max {
        return Err(too_big());
    }
    let name = data
        .get("name")
        .and_then(Value::as_str)
        .map(|n| media::safe_file_name(&n.chars().take(200).collect::<String>()))
        .unwrap_or_default();
    use media::{AudioKind, ImageKind};
    let (mime, kind) = match (media::sniff(&bytes), media::sniff_audio(&bytes, &name)) {
        (Some(k @ (ImageKind::Png | ImageKind::Jpeg | ImageKind::Gif | ImageKind::Webp)), _) => {
            (k.mime(), FileKind::Image)
        }
        (_, Some(k @ (AudioKind::Ogg | AudioKind::Mp3))) => (k.mime(), FileKind::Audio),
        _ => {
            return Err(tr!(
                "Nieobsługiwany rodzaj pliku (PNG, JPEG, GIF, WebP, OGG, MP3)"
            ));
        }
    };
    Ok((
        json!({ "name": name, "type": mime, "data": B64.encode(&bytes) }),
        kind,
    ))
}

/// Limit pliku pola albo przycisku: `max_bytes`, domyślnie [`MAX_VIEW_FILE`].
fn max_bytes(v: &Value, what: &str) -> Result<usize, String> {
    match v.get("max_bytes") {
        None | Some(Value::Null) => Ok(MAX_VIEW_FILE),
        Some(n) => n
            .as_u64()
            .filter(|n| (1..=MAX_VIEW_FILE as u64).contains(n))
            .map(|n| n as usize)
            .ok_or(format!("{what}: „max_bytes” od 1 do {MAX_VIEW_FILE}")),
    }
}

/// Oczekiwanie (`busy`) – na razie tylko koło z puli programu.
fn busy(v: &Value, what: &str) -> Result<bool, String> {
    match v.get("busy") {
        None | Some(Value::Null) => Ok(false),
        Some(Value::String(b)) if b == "wait" => Ok(true),
        Some(_) => Err(format!("{what}: „busy” – tylko „wait”")),
    }
}

/// Granice `min` < `max` pola liczby i przedziału.
fn bounds(v: &Value, what: &str) -> Result<(i64, i64), String> {
    let num = |k: &str| v.get(k).and_then(Value::as_i64);
    match (num("min"), num("max")) {
        (Some(lo), Some(hi)) if lo < hi && lo >= -RANGE_LIMIT && hi <= RANGE_LIMIT => Ok((lo, hi)),
        _ => Err(format!(
            "{what}: „min” < „max”, liczby całkowite w granicach ±{RANGE_LIMIT}"
        )),
    }
}

/// Pozycje menu „⋮” (element listy albo wspólne dla wierszy tabeli); brak – pusta lista.
fn menu(v: &Value, key: &str, what: &str) -> Result<Vec<String>, String> {
    let Some(m) = v.get(key).filter(|m| !m.is_null()) else {
        return Ok(Vec::new());
    };
    m.as_array()
        .filter(|m| !m.is_empty() && m.len() <= MAX_VIEW_MENU)
        .ok_or(format!("{what}: „{key}” – od 1 do {MAX_VIEW_MENU} pozycji"))?
        .iter()
        .map(|e| {
            e.as_str()
                .map(|e| contact::clean_text(e, MAX_VIEW_MENU_LABEL))
                .filter(|e| !e.is_empty())
                .ok_or(format!("{what}: pozycja menu – niepusty tekst"))
        })
        .collect()
}

/// Sprawdzony widok: dane dla okna programu i to, co okno może odesłać.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct View {
    /// Treść dla okna (`view`, `title`, `blocks`).
    pub view: Value,
    /// Identyfikatory przycisków.
    buttons: HashSet<String>,
    /// Blok listy albo tabeli → identyfikatory elementów do wyboru.
    items: HashMap<String, HashSet<String>>,
    /// Pola: nazwa → najdłuższa wartość.
    fields: HashMap<String, usize>,
    /// Pola wyboru i przełączniki: nazwa → dozwolone wartości.
    choices: HashMap<String, HashSet<String>>,
    /// Pola wysyłane od razu po zmianie (`send`).
    sends: HashSet<String>,
    /// Pola hasła (`password`, od 0.9.30) – wartość bez przycinania.
    passwords: HashSet<String>,
    /// Od 0.9.20: blok → elementy z przełącznikiem w wierszu (`toggle`).
    toggles: HashMap<String, HashSet<String>>,
    /// Blok → element → liczba pozycji menu „⋮”.
    menus: HashMap<String, HashMap<String, usize>>,
    /// Blok z przeciąganiem (`reorder`) → wszystkie elementy bloku.
    orders: HashMap<String, HashSet<String>>,
    /// Widok ma pola z paskiem zapisu (`commit: "bar"`) – okno może wysłać `action: "save"`.
    save: bool,
    /// Podstrona z powrotem (`back`) – okno może wysłać `action: "back"`.
    back: bool,
    /// Treść można odświeżyć (`refresh: true`, od 0.9.25) – okno może wysłać `action: "refresh"`.
    refresh: bool,
    /// Liczba zakładek podstrony (`tabs`) – okno może wysłać `tab` z numerem.
    tabs: usize,
    /// Liczba działów (bloki `section`) – okno może wysłać `section` z numerem.
    sections: usize,
    /// Blok uprawnień → (dozwolone wartości, pozycje).
    perms: HashMap<String, (&'static [&'static str], HashSet<String>)>,
    /// Pola koloru, liczby i przedziału: nazwa → postać wartości.
    rules: HashMap<String, Rule>,
    /// Pola obrazka: nazwa → największy plik.
    file_fields: HashMap<String, usize>,
    /// Przyciski z wyborem pliku: identyfikator → (rodzaj, największy plik).
    file_buttons: HashMap<String, (FileKind, usize)>,
    /// Kreator: (bieżący krok od 0, liczba kroków) – okno może wysłać `next`, `finish`, `back`.
    wizard: Option<(usize, usize)>,
    /// Argumenty `view-open` po zmianach `view-patch` – kolejna zmiana sprawdza cały widok od nowa.
    source: Value,
    /// Kolejność otwarcia w sesji (przy przekroczeniu limitu zamyka się najstarszy).
    opened: u64,
    /// Numer treści – okno wie, że wtyczka odpowiedziała (`busy`, „‹”).
    rev: u64,
}

fn id_of(v: &Value, key: &str, what: &str) -> Result<String, String> {
    v.get(key)
        .and_then(Value::as_str)
        .filter(|n| valid_field_name(n))
        .map(str::to_owned)
        .ok_or(format!(
            "{what}: zły „{key}” (litery, cyfry, _ i -, do 32 znaków)"
        ))
}

fn list<'a>(v: &'a Value, key: &str, max: usize, what: &str) -> Result<&'a Vec<Value>, String> {
    let l = v
        .get(key)
        .and_then(Value::as_array)
        .ok_or(format!("{what}: „{key}” – lista"))?;
    if l.len() > max {
        return Err(format!("{what}: „{key}” – najwyżej {max}"));
    }
    Ok(l)
}

/// `window` w `view-open` (od 0.9.20): `mode: "own"` – osobne okno na komputerze z podpowiedzią rozmiaru
/// (przyciętą do granic) i ikoną z `plugin.icons`; `"tab"` albo brak – zakładka wspólnego okna (`None`).
fn own_window(args: &Value) -> Result<Option<Value>, String> {
    let Some(w) = args.get("window").filter(|w| !w.is_null()) else {
        return Ok(None);
    };
    if !w.is_object() {
        return Err("widok: „window” – obiekt".into());
    }
    match w.get("mode").and_then(Value::as_str) {
        None | Some("tab") => return Ok(None),
        Some("own") => {}
        Some(_) => return Err("widok: „window.mode” – „tab” albo „own”".into()),
    }
    let size = |key: &str, (min, max): (u64, u64)| match w.get(key).filter(|v| !v.is_null()) {
        None => Ok(None),
        Some(v) => v
            .as_u64()
            .map(|n| Some(n.clamp(min, max)))
            .ok_or(format!("widok: „window.{key}” – liczba całkowita")),
    };
    let mut out = json!({ "mode": "own" });
    if let Some(n) = size("width", VIEW_WINDOW_WIDTH)? {
        out["width"] = json!(n);
    }
    if let Some(n) = size("height", VIEW_WINDOW_HEIGHT)? {
        out["height"] = json!(n);
    }
    if w.get("icon").is_some_and(|i| !i.is_null()) {
        out["icon"] = json!(id_of(w, "icon", "okno widoku")?);
    }
    Ok(Some(out))
}

/// Pole `true`/`false` (brak – `false`).
fn flag(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_bool) == Some(true)
}

/// Kolor `#rrggbb` (małe litery); brak – `None`.
pub fn view_color(v: &Value, key: &str, what: &str) -> Result<Option<String>, String> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(c) => c
            .as_str()
            .filter(|c| is_color(c))
            .map(|c| Some(c.to_ascii_lowercase()))
            .ok_or(format!("{what}: „{key}” – kolor #rrggbb")),
    }
}

/// Ikona: jeden znak widziany (grafem, także emoji), bez odstępów i znaków sterujących.
fn icon(v: &Value, what: &str) -> Result<String, String> {
    match v.get("icon") {
        None | Some(Value::Null) => Ok(String::new()),
        Some(i) => i
            .as_str()
            .filter(|i| {
                i.len() <= MAX_VIEW_ICON_BYTES
                    && i.graphemes(true).count() == 1
                    && !i.chars().any(|c| c.is_control() || c.is_whitespace())
            })
            .map(str::to_owned)
            .ok_or(format!("{what}: „icon” – jeden znak")),
    }
}

/// Stan sprawdzania jednego widoku: identyfikatory bloków, obrazki i to, co okno może odesłać.
struct Ctx<'a> {
    /// Kontrakt okien wtyczki – `part`, `state`, `vars` i `hook` tylko z niego.
    ui: Option<&'a ViewUi>,
    v: View,
    ids: HashSet<String>,
    images: usize,
    image_bytes: usize,
    perms: usize,
    /// Bloki całego widoku (także w zakładkach i blokach układu) i bieżące zagnieżdżenie.
    count: usize,
    depth: usize,
}

impl Ctx<'_> {
    /// Wygląd z kontraktu wtyczki (od 0.9.20): część, stan, wartości zmiennych `runtime` i – gdy `hooks` –
    /// hook ze znacznikami. Znaczniki o nazwach pól elementu (`label`, `badge`, `title`…) wypełniają się same.
    fn decorate(&self, v: &Value, out: &mut Value, what: &str, hooks: bool) -> Result<(), String> {
        let given = |k: &str| v.get(k).filter(|x| !x.is_null());
        if !["part", "state", "vars", "hook", "markers"]
            .iter()
            .any(|k| given(k).is_some())
        {
            return Ok(());
        }
        let ui = self.ui(what)?;
        if let Some(p) = given("part") {
            let p = p
                .as_str()
                .filter(|p| ui.contract.parts.contains_key(*p))
                .ok_or(format!("{what}: „part” spoza kontraktu okien"))?;
            out["part"] = json!(plugin_ui::part_name(&ui.plugin, p));
        }
        if let Some(st) = given("state") {
            let st: Vec<&str> = st.as_str().unwrap_or("?").split_whitespace().collect();
            if st.len() > MAX_VIEW_STATES || st.iter().any(|s| !ui.contract.states.contains_key(*s))
            {
                return Err(format!(
                    "{what}: „state” spoza kontraktu okien albo więcej niż {MAX_VIEW_STATES}"
                ));
            }
            if !st.is_empty() {
                out["state"] = json!(st.join(" "));
            }
        }
        if let Some(vars) = given("vars") {
            let vars = vars.as_object().ok_or(format!("{what}: „vars” – obiekt"))?;
            let mut set = Map::new();
            for (name, value) in vars {
                let short: String = contact::clean_text(name, 32);
                let var = ui
                    .contract
                    .variables
                    .get(name)
                    .filter(|v| v.runtime)
                    .ok_or(format!(
                        "{what}: „vars”: „{short}” – nie ma jej w kontrakcie albo nie ma „runtime”"
                    ))?;
                let text = match value {
                    Value::String(s) => s.clone(),
                    Value::Number(n) => n.to_string(),
                    _ => String::new(),
                };
                let value = plugin_ui::check_runtime(var.kind, &text)
                    .ok_or(format!("{what}: „vars”: zła wartość „{short}”"))?;
                set.insert(plugin_ui::var_name(&ui.plugin, name), json!(value));
            }
            out["vars"] = Value::Object(set);
        }
        if let Some(h) = given("hook") {
            let h = h
                .as_str()
                .filter(|h| hooks && ui.contract.hooks.contains_key(*h))
                .ok_or(format!("{what}: „hook” spoza kontraktu okien"))?;
            if out.get("id").is_none_or(Value::is_null) {
                return Err(format!("{what}: „hook” wymaga „id”"));
            }
            out["hook"] = json!(h);
            out["values"] = self.markers(h, v, out, what)?;
        } else if given("markers").is_some() && !v.get("busy").is_some_and(Value::is_string) {
            return Err(format!("{what}: „markers” bez „hook”"));
        }
        Ok(())
    }

    fn ui(&self, what: &str) -> Result<&ViewUi, String> {
        self.ui.ok_or(format!(
            "{what}: „part”, „state”, „vars” i „hook” – tylko z kontraktem okien (część „ui” opisu dodatku)"
        ))
    }

    /// Wartości znaczników hooka: z pól elementu o tej samej nazwie i z `markers` wtyczki.
    fn markers(&self, hook: &str, v: &Value, out: &Value, what: &str) -> Result<Value, String> {
        let ui = self.ui(what)?;
        let known = ui.contract.hooks.get(hook).map(|h| &h.markers);
        let known = known.ok_or(format!("{what}: hook spoza kontraktu okien"))?;
        let mut values = Map::new();
        for name in known.keys() {
            if let Some(t) = out.get(name).and_then(Value::as_str) {
                values.insert(name.clone(), json!(t));
            }
        }
        if let Some(m) = v.get("markers").filter(|m| !m.is_null()) {
            let m = m.as_object().ok_or(format!("{what}: „markers” – obiekt"))?;
            for (name, value) in m {
                let short = contact::clean_text(name, 32);
                let text = value
                    .as_str()
                    .filter(|_| known.contains_key(name))
                    .ok_or(format!(
                        "{what}: „markers”: „{short}” spoza hooka albo nie tekst"
                    ))?;
                values.insert(name.clone(), json!(lines(text, MAX_VIEW_DESC)));
            }
        }
        Ok(Value::Object(values))
    }

    /// Oczekiwanie bloku: koło programu (`wait`) albo hook wtyczki z własną animacją.
    fn busy_block(&self, b: &Value, out: &mut Value) -> Result<(), String> {
        let name = match b.get("busy") {
            None | Some(Value::Null) => return Ok(()),
            Some(Value::String(n)) => n,
            Some(_) => return Err("blok: „busy” – „wait” albo hook wtyczki".into()),
        };
        if name != plugin_ui::BUSY_WAIT {
            if !self.ui.is_some_and(|u| u.contract.hooks.contains_key(name)) {
                return Err("blok: „busy” – „wait” albo hook z kontraktu okien".into());
            }
            if out.get("id").is_none() {
                return Err("blok: „busy” z hookiem wymaga „id”".into());
            }
            out["values"] = self.markers(name, b, out, "blok")?;
        }
        out["busy"] = json!(name);
        Ok(())
    }

    fn image(&mut self, d: &Value, what: &str) -> Result<Value, String> {
        let d = d.as_str().ok_or(format!("{what}: obrazek w base64"))?;
        let (img, len) = dialog_image(d, what)?;
        self.images += 1;
        self.image_bytes += len;
        if self.images > MAX_VIEW_IMAGES || self.image_bytes > MAX_VIEW_IMAGE_BYTES {
            return Err(format!(
                "widok: najwięcej {MAX_VIEW_IMAGES} obrazków, razem do {} KiB",
                MAX_VIEW_IMAGE_BYTES / 1024
            ));
        }
        Ok(img)
    }

    /// Identyfikator bloku – potrzebny tam, gdzie okno coś odsyła; niepowtarzalny w widoku.
    fn block_id(&mut self, b: &Value) -> Result<String, String> {
        let id = id_of(b, "id", "blok")?;
        if !self.ids.insert(id.clone()) {
            return Err(format!("blok „{id}” powtórzony"));
        }
        Ok(id)
    }

    /// Blok; `id` (dla `view-patch`) i `busy` może mieć każdy rodzaj.
    fn block(&mut self, b: &Value) -> Result<Value, String> {
        self.count += 1;
        if self.count > MAX_BLOCKS {
            return Err(format!("widok: najwięcej {MAX_BLOCKS} bloków"));
        }
        let mut out = self.kind(b)?;
        if out.get("id").is_none() && b.get("id").is_some_and(|i| !i.is_null()) {
            out["id"] = json!(self.block_id(b)?);
        }
        self.decorate(b, &mut out, "blok", true)?;
        self.busy_block(b, &mut out)?;
        Ok(out)
    }

    fn kind(&mut self, b: &Value) -> Result<Value, String> {
        match b.get("kind").and_then(Value::as_str).unwrap_or("") {
            "section" => section(b),
            "text" => text(b),
            "list" => self.list(b),
            "table" => self.table(b),
            "images" => {
                let mut out = Vec::new();
                for it in list(b, "images", MAX_VIEW_IMAGES, "galeria")? {
                    out.push(json!({
                        "image": self.image(it.get("data").unwrap_or(&Value::Null), "galeria")?,
                        "label": line(it, "label", MAX_VIEW_LABEL),
                    }));
                }
                Ok(json!({ "kind": "images", "images": out }))
            }
            "fields" => self.fields(b),
            "perms" => self.perms(b),
            "notice" => self.notice(b),
            "row" => {
                let blocks = self.nested(b, MAX_VIEW_ROW, "rząd")?;
                if blocks.len() < 2 {
                    return Err(format!("rząd: od 2 do {MAX_VIEW_ROW} bloków"));
                }
                Ok(json!({ "kind": "row", "blocks": blocks }))
            }
            "card" => {
                let button = match b.get("button") {
                    None | Some(Value::Null) => Value::Null,
                    Some(btn) => self.buttons(&json!({ "buttons": [btn] }), 1)?.remove(0),
                };
                let blocks = self.nested(b, MAX_BLOCKS, "karta")?;
                Ok(
                    json!({ "kind": "card", "title": line(b, "title", MAX_VIEW_LABEL),
                    "button": button, "blocks": blocks }),
                )
            }
            "collapse" => {
                let title = line(b, "title", MAX_VIEW_LABEL);
                if title.is_empty() {
                    return Err("zwijana grupa: brak „title”".into());
                }
                let blocks = self.nested(b, MAX_BLOCKS, "zwijana grupa")?;
                Ok(json!({ "kind": "collapse", "title": title, "open": flag(b, "open"),
                    "blocks": blocks }))
            }
            "divider" => Ok(json!({ "kind": "divider" })),
            "person" => {
                let mut c = card(b).map_err(|e| format!("osoba: {}", e.replace("card", "person")))?;
                c["kind"] = json!("person");
                c["image"] = match b.get("image") {
                    None | Some(Value::Null) => Value::Null,
                    Some(d) => self.image(d, "osoba")?,
                };
                Ok(c)
            }
            "buttons" => {
                Ok(json!({ "kind": "buttons", "buttons": self.buttons(b, MAX_VIEW_BUTTONS)? }))
            }
            _ => Err(
                "blok: „kind” – section, text, list, table, images, fields, perms, notice, person, buttons, \
                 row, card, collapse albo divider"
                    .into(),
            ),
        }
    }

    fn list(&mut self, b: &Value) -> Result<Value, String> {
        let id = self.block_id(b)?;
        let mut all = HashSet::new();
        let mut pick = HashSet::new();
        let mut toggles = HashSet::new();
        let mut menus = HashMap::new();
        let mut items = Vec::new();
        for it in list(b, "items", MAX_ITEMS, "lista")? {
            let item = id_of(it, "id", "element listy")?;
            if !all.insert(item.clone()) {
                return Err(format!("element listy „{item}” powtórzony"));
            }
            let label = line(it, "label", MAX_VIEW_LABEL);
            if label.is_empty() {
                return Err("element listy: brak „label”".into());
            }
            let img = match it.get("image") {
                None | Some(Value::Null) => Value::Null,
                Some(d) => self.image(d, "element listy")?,
            };
            // Od 0.9.20: nagłówek kategorii (bez wyboru), wcięcie, przełącznik, menu „⋮”.
            let header = flag(it, "header");
            let indent = match it.get("indent") {
                None | Some(Value::Null) => 0,
                Some(n) => n.as_u64().filter(|n| *n <= MAX_VIEW_INDENT).ok_or(format!(
                    "element „{item}”: „indent” od 0 do {MAX_VIEW_INDENT}"
                ))?,
            };
            let toggle = match it.get("toggle") {
                None | Some(Value::Null) => Value::Null,
                Some(Value::String(t)) if !header && (t == "1" || t.is_empty()) => {
                    toggles.insert(item.clone());
                    json!(t)
                }
                Some(_) => return Err(format!("element „{item}”: „toggle” – „1” albo „”")),
            };
            let menu = menu(it, "menu", &format!("element „{item}”"))?;
            if !menu.is_empty() {
                if header {
                    return Err(format!("element „{item}”: nagłówek bez „menu”"));
                }
                menus.insert(item.clone(), menu.len());
            }
            if !header {
                pick.insert(item.clone());
            }
            let mut o = json!({
                "id": item,
                "label": label,
                "description": line(it, "description", MAX_VIEW_DESC),
                "image": img,
                "color": view_color(it, "color", "element listy")?,
                "icon": icon(it, "element listy")?,
                "badge": line(it, "badge", MAX_VIEW_BADGE),
                "indent": indent,
                "header": header,
                "toggle": toggle,
                "selected": !header && flag(it, "selected"),
                "menu": if menu.is_empty() { Value::Null } else { json!(menu) },
                "open": !header && flag(it, "open"),
            });
            self.decorate(it, &mut o, &format!("element „{item}”"), true)?;
            items.push(o);
        }
        let reorder = flag(b, "reorder");
        if reorder {
            self.v.orders.insert(id.clone(), all);
        }
        self.v.items.insert(id.clone(), pick);
        if !toggles.is_empty() {
            self.v.toggles.insert(id.clone(), toggles);
        }
        if !menus.is_empty() {
            self.v.menus.insert(id.clone(), menus);
        }
        Ok(json!({ "kind": "list", "id": id, "items": items,
            "filter": line(b, "filter", MAX_VIEW_TITLE),
            "reorder": reorder,
            "empty": line(b, "empty", MAX_VIEW_DESC) }))
    }

    fn table(&mut self, b: &Value) -> Result<Value, String> {
        let id = self.block_id(b)?;
        let columns: Vec<String> = list(b, "columns", MAX_VIEW_COLUMNS, "tabela")?
            .iter()
            .map(|c| c.as_str().map(|c| contact::clean_text(c, MAX_VIEW_LABEL)))
            .collect::<Option<_>>()
            .ok_or("tabela: „columns” – napisy")?;
        if columns.is_empty() {
            return Err("tabela: co najmniej jedna kolumna".into());
        }
        // Od 0.9.20: menu „⋮” wspólne dla wierszy z `id` i obrazek w pierwszej kolumnie.
        let row_menu = menu(b, "rowMenu", "tabela")?;
        let mut menus = HashMap::new();
        let mut seen = HashSet::new();
        let mut rows = Vec::new();
        for r in list(b, "rows", MAX_VIEW_ROWS, "tabela")? {
            // Wiersz: lista komórek albo `{ "id", "cells" }` – wiersz do wyboru.
            let mut img = Value::Null;
            let (row_id, cells) = match r {
                Value::Array(c) => (Value::Null, c),
                Value::Object(_) => {
                    let rid = id_of(r, "id", "wiersz tabeli")?;
                    if !seen.insert(rid.clone()) {
                        return Err(format!("wiersz „{rid}” powtórzony"));
                    }
                    let c = r
                        .get("cells")
                        .and_then(Value::as_array)
                        .ok_or("wiersz tabeli: „cells” – lista")?;
                    if let Some(d) = r.get("image").filter(|d| !d.is_null()) {
                        img = self.image(d, "wiersz tabeli")?;
                    }
                    if !row_menu.is_empty() {
                        menus.insert(rid.clone(), row_menu.len());
                    }
                    (Value::String(rid), c)
                }
                _ => return Err("tabela: wiersz – lista albo obiekt".into()),
            };
            let cells: Vec<String> = (0..columns.len())
                .map(|i| match cells.get(i) {
                    Some(Value::String(s)) => contact::clean_text(s, MAX_VIEW_CELL),
                    Some(Value::Number(n)) => n.to_string(),
                    _ => String::new(),
                })
                .collect();
            let mut o = json!({ "id": row_id, "cells": cells, "image": img });
            self.decorate(r, &mut o, "wiersz tabeli", false)?;
            rows.push(o);
        }
        self.v.items.insert(id.clone(), seen);
        if !menus.is_empty() {
            self.v.menus.insert(id.clone(), menus);
        }
        Ok(
            json!({ "kind": "table", "id": id, "columns": columns, "rows": rows,
            "rowMenu": if row_menu.is_empty() { Value::Null } else { json!(row_menu) } }),
        )
    }

    /// Ostrzeżenie (od 0.9.20): `tone`, `text`, do [`MAX_NOTICE_BUTTONS`] przycisków.
    fn notice(&mut self, b: &Value) -> Result<Value, String> {
        let tone = match b.get("tone") {
            None | Some(Value::Null) => "info",
            Some(t) => t
                .as_str()
                .filter(|t| ["info", "warn", "error"].contains(t))
                .ok_or("ostrzeżenie: „tone” – info, warn albo error")?,
        };
        let text = b
            .get("text")
            .and_then(Value::as_str)
            .map(|t| lines(t, MAX_VIEW_TEXT))
            .filter(|t| !t.is_empty())
            .ok_or("ostrzeżenie: brak „text”")?;
        let buttons = match b.get("buttons") {
            None | Some(Value::Null) => Vec::new(),
            _ => self.buttons(b, MAX_NOTICE_BUTTONS)?,
        };
        Ok(json!({ "kind": "notice", "tone": tone, "text": text, "buttons": buttons }))
    }

    /// Uprawnienia (od 0.9.20): grupy pozycji z przełącznikiem (`toggle`) albo trzema stanami (`tri`).
    fn perms(&mut self, b: &Value) -> Result<Value, String> {
        let id = self.block_id(b)?;
        let (mode, allowed) = match b.get("mode").and_then(Value::as_str) {
            None if b.get("mode").is_none_or(Value::is_null) => ("toggle", PERM_TOGGLE),
            Some("toggle") => ("toggle", PERM_TOGGLE),
            Some("tri") => ("tri", PERM_TRI),
            _ => return Err("uprawnienia: „mode” – toggle albo tri".into()),
        };
        let mut all = HashSet::new();
        let mut groups = Vec::new();
        for g in list(b, "groups", MAX_VIEW_PERM_GROUPS, "uprawnienia")? {
            let mut items = Vec::new();
            for it in list(g, "items", MAX_VIEW_PERMS, "uprawnienia")? {
                let item = id_of(it, "id", "uprawnienie")?;
                if !all.insert(item.clone()) {
                    return Err(format!("uprawnienie „{item}” powtórzone"));
                }
                self.perms += 1;
                if self.perms > MAX_VIEW_PERMS {
                    return Err(format!("widok: najwięcej {MAX_VIEW_PERMS} uprawnień"));
                }
                let label = line(it, "label", MAX_VIEW_LABEL);
                if label.is_empty() {
                    return Err(format!("uprawnienie „{item}”: brak „label”"));
                }
                let value = it
                    .get("value")
                    .and_then(Value::as_str)
                    .filter(|x| allowed.contains(x))
                    .ok_or(format!(
                        "uprawnienie „{item}”: „value” – jedno z: {}",
                        allowed
                            .iter()
                            .map(|a| format!("„{a}”"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ))?;
                items.push(json!({ "id": item, "label": label, "value": value,
                    "description": line(it, "description", MAX_VIEW_DESC) }));
            }
            groups.push(json!({ "title": line(g, "title", MAX_VIEW_LABEL), "items": items }));
        }
        self.v.perms.insert(id.clone(), (allowed, all));
        Ok(
            json!({ "kind": "perms", "id": id, "mode": mode, "groups": groups,
            "filter": line(b, "filter", MAX_VIEW_TITLE) }),
        )
    }

    /// Bloki wewnątrz bloku układu, zakładki albo szczegółów – bez sekcji, bo dzielą one cały widok.
    fn inner(&mut self, v: &Value, max: usize, what: &str) -> Result<Vec<Value>, String> {
        let mut out = Vec::new();
        for b in list(v, "blocks", max, what)? {
            if b.get("kind").and_then(Value::as_str) == Some("section") {
                return Err(format!("{what}: bez bloku „section”"));
            }
            out.push(self.block(b)?);
        }
        Ok(out)
    }

    fn nested(&mut self, v: &Value, max: usize, what: &str) -> Result<Vec<Value>, String> {
        if self.depth >= MAX_VIEW_NEST {
            return Err(format!(
                "{what}: najwyżej {MAX_VIEW_NEST} poziomy zagnieżdżenia"
            ));
        }
        self.depth += 1;
        let out = self.inner(v, max, what);
        self.depth -= 1;
        out
    }

    fn tabs(&mut self, args: &Value) -> Result<Vec<Value>, String> {
        let mut out = Vec::new();
        for t in list(args, "tabs", MAX_VIEW_TABS, "widok")? {
            let title = line(t, "title", MAX_VIEW_GROUP);
            if title.is_empty() {
                return Err("zakładka: brak „title”".into());
            }
            out.push(json!({ "title": title, "blocks": self.inner(t, MAX_BLOCKS, "zakładka")? }));
        }
        Ok(out)
    }

    /// Szkielet okna i jego miejsca: `header`, `detail` (master-detail), `step`/`steps` (wizard).
    fn layout(&mut self, args: &Value, view: &mut Value) -> Result<(), String> {
        let layout = args
            .get("layout")
            .and_then(Value::as_str)
            .filter(|l| LAYOUTS.contains(l))
            .unwrap_or("sections");
        if layout != "sections" {
            view["layout"] = json!(layout);
        }
        if let Some(h) = args.get("header").filter(|h| !h.is_null()) {
            let title = line(h, "title", MAX_VIEW_TITLE);
            if title.is_empty() {
                return Err("nagłówek: brak „title”".into());
            }
            let img = match h.get("image") {
                None | Some(Value::Null) => Value::Null,
                Some(d) => self.image(d, "nagłówek")?,
            };
            // `id` tylko dla `decorate` (hook go wymaga) – okno wtyczki ma jeden nagłówek.
            let mut header = json!({ "id": "header", "title": title, "image": img,
                "subtitle": line(h, "subtitle", MAX_VIEW_LABEL) });
            if let Some(d) = h.get("banner").filter(|d| !d.is_null()) {
                header["banner"] = self.image(d, "nagłówek")?;
            }
            self.decorate(h, &mut header, "nagłówek", true)?;
            view["header"] = header;
        }
        if !["master-detail", "wizard"].contains(&layout) {
            return Ok(());
        }
        let section = view["blocks"]
            .as_array()
            .is_some_and(|l| l.iter().any(|b| b["kind"] == "section"));
        if section || view.get("tabs").is_some() || view.get("back").is_some() {
            return Err(format!("układ „{layout}”: bez „section”, „tabs” i „back”"));
        }
        if layout == "master-detail" {
            if let Some(d) = args.get("detail").filter(|d| !d.is_null()) {
                view["detail"] = json!({ "title": line(d, "title", MAX_VIEW_TITLE),
                    "blocks": self.inner(d, MAX_BLOCKS, "szczegóły")? });
            }
            return Ok(());
        }
        let steps = list(args, "steps", MAX_VIEW_STEPS, "kreator")?
            .iter()
            .map(|t| {
                t.as_str()
                    .map(|t| contact::clean_text(t, MAX_VIEW_GROUP))
                    .filter(|t| !t.is_empty())
                    .ok_or("kreator: „steps” – niepuste tytuły kroków")
            })
            .collect::<Result<Vec<_>, _>>()?;
        let step = args
            .get("step")
            .and_then(Value::as_u64)
            .filter(|n| *n < steps.len() as u64)
            .ok_or("kreator: „step” – numer kroku od 0")? as usize;
        self.v.wizard = Some((step, steps.len()));
        view["steps"] = json!(steps);
        view["step"] = json!(step);
        Ok(())
    }

    fn fields(&mut self, b: &Value) -> Result<Value, String> {
        // Od 0.9.20: `commit: "bar"` – zmiany pól bez `send` zbiera okno, „Zapisz” wysyła `save`.
        let bar = match b.get("commit") {
            None | Some(Value::Null) => false,
            Some(Value::String(c)) if c == "bar" => true,
            Some(_) => return Err("pola: „commit” – tylko „bar”".into()),
        };
        self.v.save |= bar;
        let mut out = Vec::new();
        for f in list(b, "fields", MAX_VIEW_FIELDS, "pola")? {
            let mut o = self.field(f)?;
            match f.get("width") {
                None | Some(Value::Null) => {}
                Some(Value::String(w)) if ["s", "m", "l"].contains(&w.as_str()) => {
                    o["width"] = json!(w);
                }
                Some(_) => return Err("pole: „width” – s, m albo l".into()),
            }
            let hint = line(f, "placeholder", MAX_VIEW_LABEL);
            if !hint.is_empty() {
                o["placeholder"] = json!(hint);
            }
            if flag(f, "required") {
                o["required"] = json!(true);
            }
            out.push(o);
        }
        let mut out = json!({ "kind": "fields", "fields": out,
            "commit": if bar { json!("bar") } else { Value::Null } });
        // Od 0.9.20: `inline` – pola obok siebie (np. filtry).
        if flag(b, "inline") {
            out["inline"] = json!(true);
        }
        Ok(out)
    }

    fn field(&mut self, f: &Value) -> Result<Value, String> {
        if f.get("image").is_some_and(|i| !i.is_null()) {
            return self.image_field(f);
        }
        let v = &mut self.v;
        let name = id_of(f, "name", "pole")?;
        let given = |k: &str| f.get(k).is_some_and(|x| !x.is_null());
        // Od 0.9.20: kolor, liczba, przedział – wartość o ustalonej postaci.
        let what = format!("pole „{name}”");
        // Od 0.9.30: hasło – zamaskowane, zawsze puste od wtyczki, wartość bez przycinania.
        let password = flag(f, "password");
        if password
            && (["color", "range", "check", "multiline", "send"]
                .iter()
                .any(|k| flag(f, k))
                || given("number")
                || given("options"))
        {
            return Err(format!(
                "{what}: „password” to zwykłe pole tekstowe bez „send”"
            ));
        }
        let color = flag(f, "color");
        let range = flag(f, "range");
        let kinds = [color, range, given("number"), given("options")];
        if kinds.iter().filter(|k| **k).count() > 1
            || (flag(f, "check") && kinds[..3].contains(&true))
        {
            return Err(format!("{what}: jeden rodzaj pola naraz"));
        }
        let mut step = 1;
        let rule = if color {
            Some(Rule::Color)
        } else if range {
            let (lo, hi) = bounds(f, &what)?;
            Some(Rule::Range(lo, hi))
        } else if let Some(n) = f.get("number").filter(|n| !n.is_null()) {
            let (lo, hi) = bounds(n, &what)?;
            if let Some(st) = n.get("step").filter(|s| !s.is_null()) {
                step = st
                    .as_i64()
                    .filter(|s| (1..=hi - lo).contains(s))
                    .ok_or(format!("{what}: „step” – od 1 do {}", hi - lo))?;
            }
            Some(Rule::Number(lo, hi))
        } else {
            None
        };
        let max = match f.get("max") {
            _ if rule.is_some() => 32,
            None | Some(Value::Null) => VIEW_FIELD_DEFAULT,
            Some(m) => m
                .as_u64()
                .filter(|n| (1..=VIEW_FIELD_MAX as u64).contains(n))
                .ok_or(format!("pole: „max” od 1 do {VIEW_FIELD_MAX}"))?
                as usize,
        };
        if v.file_fields.contains_key(&name) || v.fields.insert(name.clone(), max).is_some() {
            return Err(format!("pole „{name}” powtórzone"));
        }
        if v.fields.len() + v.file_fields.len() > MAX_VIEW_VALUES {
            return Err(format!("widok: najwięcej {MAX_VIEW_VALUES} pól"));
        }
        if password {
            v.passwords.insert(name.clone());
        }
        let value = f
            .get("value")
            .and_then(Value::as_str)
            .filter(|_| !password)
            .map(|t| lines(t, max))
            .unwrap_or_default();
        let value = match rule {
            None => value,
            Some(rule) => {
                let given = match f.get("value") {
                    Some(Value::Number(n)) => n.to_string(),
                    _ => value,
                };
                v.rules.insert(name.clone(), rule);
                rule.check(&given).ok_or(format!(
                    "{what}: zła „value” (kolor, liczba albo przedział w granicach)"
                ))?
            }
        };
        let mut palette = Vec::new();
        if color && given("palette") {
            for c in list(f, "palette", MAX_VIEW_PALETTE, &what)? {
                let c = c
                    .as_str()
                    .filter(|c| is_color(c))
                    .ok_or(format!("{what}: „palette” – kolory #rrggbb"))?;
                palette.push(c.to_ascii_lowercase());
            }
        }
        let cards = match f.get("choice") {
            None | Some(Value::Null) => false,
            Some(Value::String(c)) if c == "cards" && given("options") => true,
            Some(_) => return Err(format!("{what}: „choice” – tylko „cards” pola z „options”")),
        };
        let check = flag(f, "check");
        let mut options = Vec::new();
        if let Some(o) = f.get("options").filter(|o| !o.is_null()) {
            let o = o
                .as_array()
                .filter(|o| !o.is_empty() && o.len() <= MAX_VIEW_OPTIONS)
                .ok_or(format!(
                    "pole „{name}”: „options” – od 1 do {MAX_VIEW_OPTIONS}"
                ))?;
            let mut allowed = HashSet::new();
            for it in o {
                let val = it
                    .get("value")
                    .and_then(Value::as_str)
                    .filter(|x| x.chars().count() <= max)
                    .ok_or(format!("pole „{name}”: pozycja bez „value”"))?;
                if !allowed.insert(val.to_owned()) {
                    return Err(format!("pole „{name}”: „{val}” powtórzone"));
                }
                let label = line(it, "label", MAX_VIEW_LABEL);
                let mut o = json!({ "value": val,
                    "label": if label.is_empty() { val.to_owned() } else { label } });
                let desc = line(it, "description", MAX_VIEW_LABEL);
                if !desc.is_empty() {
                    o["description"] = json!(desc);
                }
                options.push(o);
            }
            v.choices.insert(name.clone(), allowed);
        } else if check {
            v.choices
                .insert(name.clone(), ["1".to_owned(), String::new()].into());
        }
        // Symbole możliwości (jak w `dialog`): tyle, ile `options`.
        let symbols: Vec<String> = match f.get("style") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::String(s)) if s == "symbols" && !options.is_empty() && !cards => {
                let l = list(f, "symbols", MAX_VIEW_SYMBOLS, &what)?;
                if l.len() != options.len() {
                    return Err(format!("{what}: „symbols” – tyle, ile „options”"));
                }
                l.iter()
                    .map(|s| {
                        s.as_str()
                            .map(|s| contact::clean_text(s, MAX_SYMBOL))
                            .filter(|s| !s.is_empty())
                            .ok_or(format!("{what}: „symbols” – niepuste napisy"))
                    })
                    .collect::<Result<_, _>>()?
            }
            Some(_) => {
                return Err(format!(
                    "{what}: „style” – tylko „symbols” pola z „options”"
                ));
            }
        };
        if let Some(allowed) = v.choices.get(&name)
            && !allowed.contains(&value)
        {
            return Err(format!("pole „{name}”: wartość spoza wyboru"));
        }
        if flag(f, "send") {
            v.sends.insert(name.clone());
        }
        let mut out = json!({
            "name": name,
            "label": line(f, "label", MAX_VIEW_LABEL),
            "value": value,
            "max": max,
            "multiline": flag(f, "multiline"),
            "options": if options.is_empty() { Value::Null } else { json!(options) },
            "check": check && options.is_empty(),
            "send": v.sends.contains(&name),
            "description": line(f, "description", MAX_VIEW_DESC),
        });
        match rule {
            Some(Rule::Color) => {
                out["color"] = json!(true);
                out["palette"] = json!(palette);
            }
            Some(Rule::Number(lo, hi)) => {
                out["number"] = json!({ "min": lo, "max": hi, "step": step });
            }
            Some(Rule::Range(lo, hi)) => out["range"] = json!({ "min": lo, "max": hi }),
            None => {}
        }
        if password {
            out["password"] = json!(true);
        }
        if cards {
            out["choice"] = json!("cards");
        }
        if !symbols.is_empty() {
            out["symbols"] = json!(symbols);
        }
        Ok(out)
    }

    /// Pole obrazka (od 0.9.20): `image` – kształt podglądu, `value` – obrazek od wtyczki (base64) albo
    /// nic. Wybrany plik idzie od razu (`field` + `file`), „Usuń” – `field` + `remove`; w `values` go nie ma.
    fn image_field(&mut self, f: &Value) -> Result<Value, String> {
        let name = id_of(f, "name", "pole")?;
        let what = format!("pole „{name}”");
        let shape = f
            .get("image")
            .and_then(Value::as_str)
            .filter(|s| ["round", "banner", "square"].contains(s))
            .ok_or(format!("{what}: „image” – round, banner albo square"))?;
        let given = |k: &str| f.get(k).is_some_and(|x| !x.is_null());
        if ["color", "range", "check"].iter().any(|k| flag(f, k))
            || given("number")
            || given("options")
        {
            return Err(format!("{what}: jeden rodzaj pola naraz"));
        }
        let max = max_bytes(f, &what)?;
        if self.v.fields.contains_key(&name)
            || self.v.file_fields.insert(name.clone(), max).is_some()
        {
            return Err(format!("{what} powtórzone"));
        }
        if self.v.fields.len() + self.v.file_fields.len() > MAX_VIEW_VALUES {
            return Err(format!("widok: najwięcej {MAX_VIEW_VALUES} pól"));
        }
        let preview = match f.get("value") {
            None | Some(Value::Null) => Value::Null,
            Some(Value::String(d)) if d.is_empty() => Value::Null,
            Some(d) => self.image(d, &what)?,
        };
        Ok(
            json!({ "name": name, "label": line(f, "label", MAX_VIEW_LABEL), "value": "",
            "image": shape, "preview": preview, "max_bytes": max,
            "description": line(f, "description", MAX_VIEW_DESC) }),
        )
    }

    /// Przyciski (`buttons` bloku): `id`, `label`, `danger`, od 0.9.20 `primary`, `busy` (po kliknięciu
    /// czeka na odpowiedź) i `file` (wybór pliku).
    fn buttons(&mut self, b: &Value, max: usize) -> Result<Vec<Value>, String> {
        let mut out = Vec::new();
        for btn in list(b, "buttons", max, "przyciski")? {
            let id = id_of(btn, "id", "przycisk")?;
            let label = line(btn, "label", MAX_VIEW_LABEL);
            if label.is_empty() || !self.v.buttons.insert(id.clone()) {
                return Err(format!("przycisk „{id}”: brak „label” albo powtórzony"));
            }
            let what = format!("przycisk „{id}”");
            let mut o = json!({ "id": id, "label": label, "danger": flag(btn, "danger"),
                "primary": flag(btn, "primary") });
            if busy(btn, &what)? {
                o["busy"] = json!("wait");
            }
            let kind = match btn.get("file") {
                None | Some(Value::Null) => None,
                Some(Value::String(k)) if k == "image" => Some(FileKind::Image),
                Some(Value::String(k)) if k == "audio" => Some(FileKind::Audio),
                Some(_) => return Err(format!("{what}: „file” – image albo audio")),
            };
            if let Some(kind) = kind {
                let max = max_bytes(btn, &what)?;
                self.v.file_buttons.insert(id, (kind, max));
                o["file"] = btn["file"].clone();
                o["max_bytes"] = json!(max);
            }
            self.decorate(btn, &mut o, &what, false)?;
            out.push(o);
        }
        Ok(out)
    }
}

/// Sekcja: `title`, od 0.9.20 `group` (nagłówek grupy w nawigacji), `icon`, `badge`, `danger`.
fn section(b: &Value) -> Result<Value, String> {
    let title = line(b, "title", MAX_VIEW_LABEL);
    if title.is_empty() {
        return Err("sekcja: brak „title”".into());
    }
    Ok(json!({ "kind": "section", "title": title,
        "group": line(b, "group", MAX_VIEW_GROUP),
        "icon": icon(b, "sekcja")?,
        "badge": line(b, "badge", MAX_VIEW_BADGE),
        "danger": flag(b, "danger") }))
}

fn text(b: &Value) -> Result<Value, String> {
    let style = match b.get("style").and_then(Value::as_str) {
        None | Some("normal") => "normal",
        Some("heading") => "heading",
        Some("dim") => "dim",
        Some(_) => return Err("blok tekstu: „style” – normal, heading albo dim".into()),
    };
    let text = b
        .get("text")
        .and_then(Value::as_str)
        .map(|t| lines(t, MAX_VIEW_TEXT))
        .unwrap_or_default();
    Ok(json!({ "kind": "text", "style": style, "text": text }))
}

/// Podmienia bloki w `blocks` (także zagnieżdżone), `tabs[].blocks` i `detail.blocks` (dane sprawdzone przy otwarciu widoku).
fn replace_blocks(v: &mut Value, new: &mut HashMap<String, &Value>) {
    for b in v
        .get_mut("blocks")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        if let Some(n) = b
            .get("id")
            .and_then(Value::as_str)
            .and_then(|i| new.remove(i))
        {
            *b = n.clone();
        } else {
            replace_blocks(b, new);
        }
    }
    for t in v
        .get_mut("tabs")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        replace_blocks(t, new);
    }
    if let Some(d) = v.get_mut("detail") {
        replace_blocks(d, new);
    }
}

impl View {
    /// Widok z akcji `view-open`: `view` (identyfikator), `title`, `blocks`, od 0.9.20 `back`
    /// (podstrona z powrotem) i `tabs` (zakładki; `blocks` – wtedy opcjonalne, nad zakładkami).
    pub fn parse(args: &Value) -> Result<(String, View), String> {
        Self::parse_ui(args, None)
    }

    /// Jak [`View::parse`], z kontraktem okien wtyczki.
    pub fn parse_ui(args: &Value, ui: Option<&ViewUi>) -> Result<(String, View), String> {
        let id = id_of(args, "view", "widok")?;
        let title = line(args, "title", MAX_VIEW_TITLE);
        let none = Vec::new();
        let given = |k: &str| args.get(k).is_some_and(|x| !x.is_null());
        let has_tabs = given("tabs");
        let blocks = if has_tabs && !given("blocks") {
            &none
        } else {
            list(args, "blocks", MAX_BLOCKS, "widok")?
        };
        let mut cx = Ctx {
            ui,
            v: View::default(),
            ids: HashSet::new(),
            images: 0,
            image_bytes: 0,
            perms: 0,
            count: 0,
            depth: 0,
        };
        let mut out = Vec::with_capacity(blocks.len());
        for b in blocks {
            out.push(cx.block(b)?);
        }
        let tabs = if has_tabs {
            if out.iter().any(|b| b["kind"] == "section") {
                return Err("widok: „tabs” bez bloków „section”".into());
            }
            cx.tabs(args)?
        } else {
            Vec::new()
        };
        cx.v.sections = out.iter().filter(|b| b["kind"] == "section").count();
        let back = line(args, "back", MAX_VIEW_GROUP);
        let mut view = json!({ "view": id, "title": title, "blocks": out });
        if !back.is_empty() {
            cx.v.back = true;
            view["back"] = json!(back);
        }
        // Od 0.9.25: odświeżanie gestem (telefon), przyciskiem i klawiszem F5.
        match args.get("refresh") {
            None | Some(Value::Null | Value::Bool(false)) => {}
            Some(Value::Bool(true)) => {
                cx.v.refresh = true;
                view["refresh"] = json!(true);
            }
            Some(_) => return Err("widok: „refresh” – true albo false".into()),
        }
        if !tabs.is_empty() {
            cx.v.tabs = tabs.len();
            view["tabs"] = json!(tabs);
        }
        cx.layout(args, &mut view)?;
        if let Some(w) = own_window(args)? {
            view["window"] = w;
        }
        let mut v = cx.v;
        v.view = view;
        v.source = args.clone();
        Ok((id, v))
    }

    /// `view-patch`: podmienia bloki o tych samych `id` (także w zakładkach) i sprawdza cały widok od
    /// nowa – te same limity co przy otwarciu. Blok bez `id` albo spoza widoku – odmowa całości.
    fn patched(&self, args: &Value, ui: Option<&ViewUi>) -> Result<View, String> {
        let mut new = HashMap::new();
        for b in list(args, "blocks", MAX_BLOCKS, "zmiana widoku")? {
            let id = id_of(b, "id", "blok")?;
            if new.insert(id.clone(), b).is_some() {
                return Err(format!("blok „{id}” powtórzony"));
            }
        }
        let mut source = self.source.clone();
        replace_blocks(&mut source, &mut new);
        if let Some(id) = new.keys().next() {
            return Err(format!("zmiana widoku: brak bloku „{id}”"));
        }
        View::parse_ui(&source, ui).map(|(_, v)| v)
    }

    /// Działanie z okna → dane `view-event`. Okno podaje `values` i jedno z: `field` (pole z
    /// `send`), `action` (przycisk, od 0.9.20 też `save` i `back`, od 0.9.25 `refresh`), `tab` (zakładka), `section` (dział),
    /// `block` + `item` (wybór elementu),
    /// `block` + `item` + `value` (przełącznik w wierszu), `block` + `item` + `menu` (pozycja menu
    /// „⋮” – do wtyczki jako `action` z numerem), `block` + `order` (nowa kolejność).
    pub fn event(&self, id: &str, data: &Value) -> Result<Value, String> {
        let mut values = Map::new();
        if let Some(Value::Object(m)) = data.get("values") {
            for (k, val) in m {
                let max = self
                    .fields
                    .get(k)
                    .ok_or(format!("nieznane pole „{}”", contact::clean_text(k, 32)))?;
                let t = val.as_str().ok_or("wartość pola – tekst")?;
                if self.choices.get(k).is_some_and(|c| !c.contains(t)) {
                    return Err("wartość pola spoza wyboru".into());
                }
                let t = match self.rules.get(k) {
                    // Hasło bez przycinania i poprawek – znaki sterujące to błąd.
                    _ if self.passwords.contains(k) => {
                        if t.chars().count() > *max || t.chars().any(char::is_control) {
                            return Err("złe hasło w polu".into());
                        }
                        t.to_owned()
                    }
                    Some(rule) => rule.check(t).ok_or("zła wartość pola")?,
                    None => lines(t, *max),
                };
                values.insert(k.clone(), Value::String(t));
            }
        }
        let mut ev = json!({ "view": id, "values": values });
        let has = |k: &str| data.get(k).is_some_and(|x| !x.is_null());
        let only = |keys: &[&str]| {
            [
                "field", "action", "item", "value", "menu", "order", "block", "tab", "section",
                "file", "remove",
            ]
            .iter()
            .all(|k| keys.contains(k) || !has(k))
        };
        let bad = || Err::<Value, String>("działanie widoku: jedno działanie naraz".into());
        let block = data.get("block").and_then(Value::as_str);
        let item = data.get("item").and_then(Value::as_str);
        if has("file") || has("remove") {
            // Plik wybrany przez użytkownika (pole obrazka, przycisk z `file`) albo „Usuń” pola.
            let field = data.get("field").and_then(Value::as_str);
            let action = data.get("action").and_then(Value::as_str);
            let (kind, max) = match (field, action) {
                (Some(f), None) if only(&["field", "file"]) || only(&["field", "remove"]) => {
                    ev["field"] = json!(f);
                    let max = self.file_fields.get(f).ok_or("pole nie przyjmuje pliku")?;
                    (FileKind::Image, *max)
                }
                (None, Some(a)) if only(&["action", "file"]) => {
                    ev["action"] = json!(a);
                    *self
                        .file_buttons
                        .get(a)
                        .ok_or("przycisk nie przyjmuje pliku")?
                }
                _ => return bad(),
            };
            if has("remove") {
                ev["remove"] = json!(true);
                return Ok(ev);
            }
            let (file, got) = checked_file(&data["file"], max)?;
            if got != kind {
                return Err("plik innego rodzaju".into());
            }
            ev["file"] = file;
            return Ok(ev);
        }
        if has("field") {
            if !only(&["field"]) {
                return bad();
            }
            let f = data.get("field").and_then(Value::as_str);
            let f = f
                .filter(|f| self.sends.contains(*f))
                .ok_or("pole bez „send”")?;
            ev["field"] = json!(f);
            return Ok(ev);
        }
        for (key, count, what) in [
            ("tab", self.tabs, "zakładka spoza widoku"),
            ("section", self.sections, "dział spoza widoku"),
        ] {
            if !has(key) {
                continue;
            }
            if !only(&[key]) {
                return bad();
            }
            let n = data
                .get(key)
                .and_then(Value::as_u64)
                .filter(|n| *n < count as u64)
                .ok_or(what)?;
            ev[key] = json!(n);
            return Ok(ev);
        }
        if has("order") {
            if !only(&["order", "block"]) {
                return bad();
            }
            let block = block.ok_or("brak „block”")?;
            let all = self.orders.get(block).ok_or("blok bez „reorder”")?;
            let order = data
                .get("order")
                .and_then(Value::as_array)
                .ok_or("„order” – lista")?;
            let got: HashSet<&str> = order.iter().filter_map(Value::as_str).collect();
            if order.len() != all.len()
                || got.len() != all.len()
                || !got.iter().all(|i| all.contains(*i))
            {
                return Err("„order” – nie permutacja elementów bloku".into());
            }
            ev["block"] = json!(block);
            ev["order"] = json!(order);
            return Ok(ev);
        }
        if has("value") {
            if !only(&["value", "block", "item"]) {
                return bad();
            }
            let (block, item) = (block.ok_or("brak „block”")?, item.ok_or("brak „item”")?);
            let val = data.get("value").and_then(Value::as_str).unwrap_or("-");
            let toggle = self.toggles.get(block).is_some_and(|s| s.contains(item))
                && (val == "1" || val.is_empty());
            let perm = self
                .perms
                .get(block)
                .is_some_and(|(vals, s)| s.contains(item) && vals.contains(&val));
            if !toggle && !perm {
                return Err("przełącznik spoza widoku albo zła wartość".into());
            }
            ev["block"] = json!(block);
            ev["item"] = json!(item);
            ev["value"] = json!(val);
            return Ok(ev);
        }
        if has("menu") {
            if !only(&["menu", "block", "item"]) {
                return bad();
            }
            let (block, item) = (block.ok_or("brak „block”")?, item.ok_or("brak „item”")?);
            let n = data.get("menu").and_then(Value::as_u64).unwrap_or(u64::MAX);
            let len = self.menus.get(block).and_then(|m| m.get(item)).copied();
            if !len.is_some_and(|l| n < l as u64) {
                return Err("pozycja menu spoza widoku".into());
            }
            ev["block"] = json!(block);
            ev["item"] = json!(item);
            ev["action"] = json!(n);
            return Ok(ev);
        }
        match (data.get("action").and_then(Value::as_str), item) {
            (Some(a), None)
                if !has("block")
                    && ((self.buttons.contains(a) && !self.file_buttons.contains_key(a))
                        || (a == "save" && self.save)
                        || (a == "refresh" && self.refresh)
                        || (a == "back"
                            && (self.back || self.wizard.is_some_and(|(n, _)| n > 0)))
                        || (a == "next" && self.wizard.is_some_and(|(n, all)| n + 1 < all))
                        || (a == "finish" && self.wizard.is_some_and(|(n, all)| n + 1 == all))) =>
            {
                ev["action"] = json!(a)
            }
            (None, Some(item)) if !has("action") => {
                let block = block.ok_or("brak „block”")?;
                if !self.items.get(block).is_some_and(|s| s.contains(item)) {
                    return Err("nieznany element widoku".into());
                }
                ev["block"] = json!(block);
                ev["item"] = json!(item);
            }
            _ => return Err("działanie widoku: przycisk albo element".into()),
        }
        Ok(ev)
    }
}

/// Otwarte widoki jednego właściciela – konta wtyczki sieci (sesja) albo wtyczki bez konta (skrypt JS, od
/// 0.9.20). Bez stanu sesji: treść pokazuje i zamyka funkcja `show` podana przez program.
#[derive(Debug, Default)]
pub struct ViewSet {
    open: HashMap<String, View>,
    /// Kontrakt okien wtyczki (sekcja `ui` opisu dodatku); `None` – wtyczka go nie ma.
    ui: Option<Arc<ViewUi>>,
}

impl ViewSet {
    pub fn new(ui: Option<Arc<ViewUi>>) -> Self {
        Self {
            open: HashMap::new(),
            ui,
        }
    }

    /// Kontrakt po ponownym wczytaniu wtyczki (otwarte widoki zostają do następnej treści).
    pub fn set_ui(&mut self, ui: Option<Arc<ViewUi>>) {
        self.ui = ui;
    }

    /// `view-open`, `view-patch` (od 0.9.20) i `view-close`. `show(widok, treść)` pokazuje treść w oknie
    /// programu (`None` – zamyka). Zwraca widok zamknięty z powodu limitu [`MAX_VIEWS`] – wtyczka
    /// dostaje o nim `view-closed`.
    pub fn action(
        &mut self,
        name: &str,
        args: &Value,
        mut show: impl FnMut(&str, Option<&Value>) -> Result<(), String>,
    ) -> Result<Option<String>, String> {
        if name == "view-close" {
            let id = id_of(args, "view", "widok")?;
            if self.open.remove(&id).is_some() {
                show(&id, None)?;
            }
            return Ok(None);
        }
        let (id, mut view) = if name == "view-patch" {
            let id = id_of(args, "view", "widok")?;
            // Użytkownik mógł właśnie zamknąć widok (`view-closed` w drodze) – zmiana przepada bez błędu.
            let Some(old) = self.open.get(&id) else {
                return Ok(None);
            };
            let view = old.patched(args, self.ui.as_deref())?;
            (id, view)
        } else {
            View::parse_ui(args, self.ui.as_deref())?
        };
        (view.opened, view.rev) = match self.open.get(&id) {
            Some(old) => (old.opened, old.rev + 1),
            None => (
                self.open.values().map(|v| v.opened).max().unwrap_or(0) + 1,
                1,
            ),
        };
        view.view["rev"] = json!(view.rev);
        // Ponad limit: zamyka się najstarszy widok wtyczki, a ona dostaje `view-closed`.
        let mut dropped = None;
        if !self.open.contains_key(&id)
            && self.open.len() >= MAX_VIEWS
            && let Some(old) = self
                .open
                .iter()
                .min_by_key(|(_, v)| v.opened)
                .map(|(id, _)| id.clone())
        {
            self.open.remove(&old);
            let _ = show(&old, None);
            dropped = Some(old);
        }
        // Odmowa programu (za dużo widoków wszystkich wtyczek) – widok się nie otwiera, ale o zamkniętym
        // z powodu limitu wtyczka i tak musi się dowiedzieć.
        match show(&id, Some(&view.view)) {
            Ok(()) => {
                self.open.insert(id, view);
                Ok(dropped)
            }
            Err(e) if dropped.is_none() => Err(e),
            Err(e) => {
                eprintln!("widok „{id}”: {e}");
                Ok(dropped)
            }
        }
    }

    /// Widok ze szkieletem i kołem czekania (`opens` w opisie dodatku, od 0.9.20) – pokazany od razu po
    /// kliknięciu polecenia, zanim wtyczka przyśle treść. Otwarty widok zostaje, jaki jest – `show`
    /// dostaje jego treść, żeby okno wyszło na wierzch.
    pub fn placeholder(
        &mut self,
        id: &str,
        title: &str,
        window: &Value,
        mut show: impl FnMut(&str, Option<&Value>) -> Result<(), String>,
    ) -> Result<Option<String>, String> {
        if let Some(v) = self.open.get(id) {
            show(id, Some(&v.view))?;
            return Ok(None);
        }
        let args = json!({ "view": id, "title": title, "window": window,
            "blocks": [{ "kind": "text", "id": "czekaj", "text": tr!("Wczytywanie…"), "busy": "wait" }] });
        self.action("view-open", &args, show)
    }

    /// Z okna programu: `view-event` (działanie) albo `view-closed` (zamknięcie przez użytkownika) →
    /// dane zdarzenia dla wtyczki. `None` – nieznany widok; błąd – działanie spoza jego treści.
    pub fn event(&mut self, name: &str, data: &Value) -> Option<Result<Value, String>> {
        let id = data.get("view").and_then(Value::as_str)?;
        if name == "view-closed" {
            self.open.remove(id)?;
            return Some(Ok(json!({ "view": id })));
        }
        Some(self.open.get(id)?.event(id, data))
    }

    /// Zapomina wszystkie widoki (koniec sesji albo wtyczki); zwraca ich identyfikatory.
    pub fn clear(&mut self) -> Vec<String> {
        self.open.drain().map(|(id, _)| id).collect()
    }
}

impl Session {
    pub(super) fn view_action(&mut self, name: &str, args: &Value) -> Result<(), String> {
        let host = self.cfg.host.clone().ok_or("widoki wtyczki niedostępne")?;
        let dropped = self.views.action(name, args, |id, v| host.view(id, v))?;
        self.view_dropped(dropped);
        Ok(())
    }

    /// Polecenie z `opens` (od 0.9.20): widok ze szkieletem, zanim wtyczka odpowie na `command`.
    pub(super) fn view_placeholder(&mut self, id: &str, title: &str, window: &Value) {
        let Some(host) = self.cfg.host.clone() else {
            return;
        };
        match self
            .views
            .placeholder(id, title, window, |id, v| host.view(id, v))
        {
            Ok(dropped) => self.view_dropped(dropped),
            Err(e) => eprintln!("wtyczka {}: opens: {e}", self.cfg.plugin),
        }
    }

    fn view_dropped(&mut self, dropped: Option<String>) {
        if let Some(old) = dropped {
            eprintln!(
                "wtyczka {}: najwięcej {MAX_VIEWS} widoków naraz – zamknięto „{old}”",
                self.cfg.plugin
            );
            let ev = self.event("view-closed", json!({ "view": old }));
            self.queue.push_back(ev);
            if old == super::account::VIEW {
                self.account_window_end(None);
            }
        }
    }

    /// Z okna programu: `view-event` albo `view-closed`. Nieznany widok albo działanie spoza jego
    /// treści – pomijane.
    pub(super) fn view_command(&mut self, name: &str, data: &Value) -> Option<Value> {
        match self.views.event(name, data)? {
            Ok(ev) => {
                if name == "view-event" {
                    self.gesture = Some(tokio::time::Instant::now());
                    self.location_grant = self.gesture;
                }
                Some(self.event(name, ev))
            }
            Err(e) => {
                eprintln!("wtyczka {}: view-event: {e}", self.cfg.plugin);
                None
            }
        }
    }

    /// Koniec sesji: okna widoków się zamykają.
    pub(super) fn close_views(&mut self) {
        let ids = self.views.clear();
        if let Some(host) = &self.cfg.host {
            for id in ids {
                let _ = host.view(&id, None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(blocks: Value) -> Result<View, String> {
        View::parse(&json!({ "view": "s", "title": "Serwer", "blocks": blocks })).map(|(_, v)| v)
    }

    /// Pole hasła (od 0.9.30): bez wartości od wtyczki, wpisana wraca co do znaku.
    #[test]
    fn password_field() {
        let field = |extra: Value| {
            let mut f = json!({ "name": "haslo", "label": "Hasło", "password": true, "value": "x", "max": 8 });
            for (k, v) in extra.as_object().unwrap() {
                f[k] = v.clone();
            }
            view(json!([{ "kind": "fields", "fields": [f] },
                { "kind": "buttons", "buttons": [{ "id": "ok", "label": "OK" }] }]))
        };
        let v = field(json!({})).unwrap();
        let f = &v.view["blocks"][0]["fields"][0];
        assert_eq!((&f["password"], &f["value"]), (&json!(true), &json!("")));
        let send = |t: &str| v.event("s", &json!({ "action": "ok", "values": { "haslo": t } }));
        assert_eq!(send(" a b ").unwrap()["values"]["haslo"], " a b ");
        assert!(send("123456789").is_err());
        assert!(send("a\nb").is_err());
        for bad in [
            json!({ "send": true }),
            json!({ "multiline": true }),
            json!({ "check": true }),
            json!({ "options": [{ "value": "x" }] }),
        ] {
            assert!(field(bad.clone()).is_err(), "{bad}");
        }
    }

    /// Sekcje, wybór, przełącznik, pole wysyłane po zmianie, przycisk ostrzegawczy (od 0.9.15).
    #[test]
    fn sections_choices_switches_and_sent_fields() {
        let v = view(json!([
            { "kind": "section", "title": "Powiadomienia" },
            { "kind": "fields", "fields": [
                { "name": "level", "label": "Powiadomienia", "value": "mentions", "send": true,
                  "options": [{ "value": "all", "label": "Wszystkie" }, { "value": "mentions" }] },
                { "name": "mute", "check": true, "value": "", "send": true },
                { "name": "nick", "value": "Ola" }
            ] },
            { "kind": "section", "title": "Opuść" },
            { "kind": "buttons", "buttons": [{ "id": "leave", "label": "Opuść serwer", "danger": true }] }
        ]))
        .unwrap();
        let b = &v.view["blocks"];
        assert_eq!(
            (b[0]["kind"].as_str(), b[0]["title"].as_str()),
            (Some("section"), Some("Powiadomienia"))
        );
        assert_eq!(
            b[1]["fields"][0]["options"][1],
            json!({ "value": "mentions", "label": "mentions" })
        );
        assert_eq!(
            (
                b[1]["fields"][1]["check"].as_bool(),
                b[1]["fields"][2]["send"].as_bool()
            ),
            (Some(true), Some(false))
        );
        assert_eq!(b[3]["buttons"][0]["danger"], true);
        // Zmiana pola z `send` – zdarzenie z `field`.
        let ev = v
            .event(
                "s",
                &json!({ "field": "mute", "values": { "mute": "1", "level": "all", "nick": "x" } }),
            )
            .unwrap();
        assert_eq!(
            ev,
            json!({ "view": "s", "field": "mute",
            "values": { "mute": "1", "level": "all", "nick": "x" } })
        );
        // Pole bez `send`, wartość spoza wyboru, pole razem z przyciskiem – odrzucone.
        assert!(
            v.event("s", &json!({ "field": "nick", "values": {} }))
                .is_err()
        );
        assert!(
            v.event(
                "s",
                &json!({ "action": "leave", "values": { "level": "zle" } })
            )
            .is_err()
        );
        assert!(
            v.event(
                "s",
                &json!({ "action": "leave", "values": { "mute": "tak" } })
            )
            .is_err()
        );
        assert!(
            v.event(
                "s",
                &json!({ "field": "mute", "action": "leave", "values": {} })
            )
            .is_err()
        );
        assert!(
            v.event("s", &json!({ "action": "leave", "values": {} }))
                .is_ok()
        );
        // Złe opisy: sekcja bez tytułu, wartość spoza wyboru, pusty wybór, powtórzona pozycja.
        for bad in [
            json!([{ "kind": "section" }]),
            json!([{ "kind": "fields", "fields": [{ "name": "a", "value": "x", "options": [{ "value": "y" }] }] }]),
            json!([{ "kind": "fields", "fields": [{ "name": "a", "options": [] }] }]),
            json!([{ "kind": "fields", "fields": [{ "name": "a", "value": "y", "options": [{ "value": "y" }, { "value": "y" }] }] }]),
            json!([{ "kind": "fields", "fields": [{ "name": "a", "check": true, "value": "tak" }] }]),
        ] {
            assert!(view(bad.clone()).is_err(), "{bad}");
        }
    }
}

/// Widoki dodatków 2 (od 0.9.20) – sprawdzanie nowych pól i zdarzeń okna.
#[cfg(test)]
mod api3_views2 {
    use super::*;

    fn view(blocks: Value) -> Result<View, String> {
        View::parse(&json!({ "view": "s", "title": "Serwer", "blocks": blocks })).map(|(_, v)| v)
    }

    /// A1: grupy, ikony, liczniki i działy ostrzegawcze sekcji.
    #[test]
    fn api3_views_section_groups() {
        let v = view(json!([
            { "kind": "section", "title": "Przegląd", "group": "Ustawienia", "icon": "⚙", "badge": "18/50" },
            { "kind": "section", "title": "Członkowie", "icon": "👩‍👩‍👧", "badge": "123456789" },
            { "kind": "section", "title": "Usuń serwer", "danger": true }
        ]))
        .unwrap();
        let b = &v.view["blocks"];
        assert_eq!(
            b[0],
            json!({ "kind": "section", "title": "Przegląd", "group": "Ustawienia", "icon": "⚙",
                "badge": "18/50", "danger": false })
        );
        // Emoji z łącznikami to jeden znak; licznik przycięty do 8 znaków.
        assert_eq!(
            (b[1]["icon"].as_str(), b[1]["badge"].as_str()),
            (Some("👩‍👩‍👧"), Some("12345678"))
        );
        assert_eq!(b[2]["danger"], true);
        for bad in [
            json!([{ "kind": "section", "title": "a", "icon": "ab" }]),
            json!([{ "kind": "section", "title": "a", "icon": " " }]),
            json!([{ "kind": "section", "title": "a", "icon": 5 }]),
        ] {
            assert!(view(bad.clone()).is_err(), "{bad}");
        }
    }

    /// Odświeżanie (od 0.9.25): `action: "refresh"` tylko dla widoku z `refresh: true`.
    #[test]
    fn refresh_only_when_view_allows() {
        let parse = |r: Value| {
            View::parse_ui(&json!({ "view": "s", "refresh": r, "blocks": [] }), None)
                .map(|(_, v)| v)
        };
        let v = parse(json!(true)).unwrap();
        assert_eq!(v.view["refresh"], true);
        assert_eq!(
            v.event("s", &json!({ "action": "refresh", "values": {} }))
                .unwrap(),
            json!({ "view": "s", "action": "refresh", "values": {} })
        );
        assert!(
            v.event("s", &json!({ "action": "refresh", "tab": 0 }))
                .is_err()
        );
        for off in [json!(false), Value::Null] {
            let v = parse(off).unwrap();
            assert!(v.view.get("refresh").is_none());
            assert!(v.event("s", &json!({ "action": "refresh" })).is_err());
        }
        assert!(parse(json!("tak")).is_err());
    }

    /// A3: pasek zapisu – `commit: "bar"` i zdarzenie `save`; A12: przycisk główny.
    #[test]
    fn api3_views_commit_bar_and_primary() {
        let v = view(json!([
            { "kind": "fields", "commit": "bar", "fields": [{ "name": "name", "value": "BTB" }] },
            { "kind": "buttons", "buttons": [{ "id": "new", "label": "Nowa rola", "primary": true }] }
        ]))
        .unwrap();
        assert_eq!(v.view["blocks"][0]["commit"], "bar");
        assert_eq!(v.view["blocks"][1]["buttons"][0]["primary"], true);
        let ev = v
            .event(
                "s",
                &json!({ "action": "save", "values": { "name": "Nowa" } }),
            )
            .unwrap();
        assert_eq!(
            ev,
            json!({ "view": "s", "action": "save", "values": { "name": "Nowa" } })
        );
        // Bez paska `save` nie przejdzie; zły `commit` – odmowa.
        let plain = view(json!([{ "kind": "fields", "fields": [{ "name": "a" }] }])).unwrap();
        assert!(
            plain
                .event("s", &json!({ "action": "save", "values": {} }))
                .is_err()
        );
        assert!(view(json!([{ "kind": "fields", "commit": "now", "fields": [] }])).is_err());
    }

    /// A8: elementy listy – kolor, ikona, licznik, wcięcie, nagłówek, przełącznik, menu, przeciąganie.
    #[test]
    fn api3_views_rich_list() {
        let v = view(json!([{ "kind": "list", "id": "roles", "filter": "Szukaj ról", "reorder": true,
            "empty": "Brak ról", "items": [
            { "id": "cat", "label": "TEKSTOWE", "header": true },
            { "id": "r1", "label": "Redakcja", "color": "#E91E63", "icon": "#", "badge": "5", "indent": 1,
              "toggle": "1", "selected": true, "menu": ["Edytuj", "Usuń"], "open": true },
            { "id": "r2", "label": "Widzowie" }
        ] }]))
        .unwrap();
        let l = &v.view["blocks"][0];
        assert_eq!(
            (
                l["filter"].as_str(),
                l["reorder"].as_bool(),
                l["empty"].as_str()
            ),
            (Some("Szukaj ról"), Some(true), Some("Brak ról"))
        );
        let r1 = &l["items"][1];
        assert_eq!(r1["color"], "#e91e63");
        assert_eq!(
            (
                r1["indent"].as_u64(),
                r1["toggle"].as_str(),
                r1["open"].as_bool()
            ),
            (Some(1), Some("1"), Some(true))
        );
        assert_eq!(r1["menu"], json!(["Edytuj", "Usuń"]));
        assert_eq!(l["items"][0]["header"], true);
        // Zdarzenia: przełącznik, menu (numer pozycji → `action`), kolejność, wybór.
        let ev = v
            .event(
                "s",
                &json!({ "block": "roles", "item": "r1", "value": "", "values": {} }),
            )
            .unwrap();
        assert_eq!(
            ev,
            json!({ "view": "s", "block": "roles", "item": "r1", "value": "", "values": {} })
        );
        let ev = v
            .event(
                "s",
                &json!({ "block": "roles", "item": "r1", "menu": 1, "values": {} }),
            )
            .unwrap();
        assert_eq!(ev["action"], 1);
        let ev = v
            .event(
                "s",
                &json!({ "block": "roles", "order": ["r2", "cat", "r1"], "values": {} }),
            )
            .unwrap();
        assert_eq!(ev["order"], json!(["r2", "cat", "r1"]));
        assert!(
            v.event(
                "s",
                &json!({ "block": "roles", "item": "r2", "values": {} })
            )
            .is_ok()
        );
        for bad in [
            json!({ "block": "roles", "item": "cat", "values": {} }), // nagłówek nie do wyboru
            json!({ "block": "roles", "item": "r2", "value": "1", "values": {} }), // bez przełącznika
            json!({ "block": "roles", "item": "r1", "value": "tak", "values": {} }),
            json!({ "block": "roles", "item": "r1", "menu": 2, "values": {} }),
            json!({ "block": "roles", "item": "r2", "menu": 0, "values": {} }),
            json!({ "block": "roles", "order": ["r1", "r2"], "values": {} }),
            json!({ "block": "roles", "order": ["r1", "r1", "r2"], "values": {} }),
            json!({ "block": "roles", "order": ["r1", "r2", "x"], "values": {} }),
            json!({ "block": "roles", "item": "r1", "menu": 0, "value": "1", "values": {} }),
        ] {
            assert!(v.event("s", &bad).is_err(), "{bad}");
        }
        for bad in [
            json!([{ "kind": "list", "id": "l", "items": [{ "id": "a", "label": "a", "color": "red" }] }]),
            json!([{ "kind": "list", "id": "l", "items": [{ "id": "a", "label": "a", "indent": 4 }] }]),
            json!([{ "kind": "list", "id": "l", "items": [{ "id": "a", "label": "a", "toggle": "0" }] }]),
            json!([{ "kind": "list", "id": "l", "items": [{ "id": "a", "label": "a", "header": true, "toggle": "1" }] }]),
            json!([{ "kind": "list", "id": "l", "items": [{ "id": "a", "label": "a", "menu": [] }] }]),
            json!([{ "kind": "list", "id": "l", "items": [{ "id": "a", "label": "a", "menu": ["1","2","3","4","5","6","7","8","9"] }] }]),
            json!([{ "kind": "list", "id": "l", "items": [{ "id": "a", "label": "a", "menu": [""] }] }]),
        ] {
            assert!(view(bad.clone()).is_err(), "{bad}");
        }
    }

    /// A2: podstrona – powrót i zakładki, wspólne limity i identyfikatory.
    #[test]
    fn api3_views_subpage_back_and_tabs() {
        let parse = |v: Value| View::parse(&v).map(|(_, v)| v);
        let page = json!({ "view": "s", "title": "Redakcja", "back": "Role", "tabs": [
            { "title": "Wygląd", "blocks": [{ "kind": "fields", "commit": "bar",
                "fields": [{ "name": "name", "value": "Redakcja" }] }] },
            { "title": "Członkowie", "blocks": [{ "kind": "list", "id": "m",
                "items": [{ "id": "ola", "label": "Ola" }] }] }
        ] });
        let v = parse(page).unwrap();
        assert_eq!(v.view["back"], "Role");
        assert_eq!(v.view["blocks"], json!([]));
        assert_eq!(v.view["tabs"][1]["title"], "Członkowie");
        for (ok, ev) in [
            (true, json!({ "action": "back", "values": {} })),
            (
                true,
                json!({ "action": "save", "values": { "name": "Nowa" } }),
            ),
            (true, json!({ "tab": 1, "values": {} })),
            (
                true,
                json!({ "block": "m", "item": "ola", "values": { "name": "x" } }),
            ),
            (false, json!({ "tab": 2, "values": {} })),
            (false, json!({ "tab": -1, "values": {} })),
            (false, json!({ "tab": 0, "action": "back", "values": {} })),
        ] {
            assert_eq!(v.event("s", &ev).is_ok(), ok, "{ev}");
        }
        assert_eq!(v.event("s", &json!({ "tab": 1 })).unwrap()["tab"], 1);
        assert!(v.event("s", &json!({ "section": 0 })).is_err());
        // Działy strony głównej: numer w granicach, jedno działanie naraz.
        let main = view(
            json!([{ "kind": "text", "text": "a" }, { "kind": "section", "title": "A" },
            { "kind": "section", "title": "B" }]),
        )
        .unwrap();
        assert_eq!(
            main.event("s", &json!({ "section": 1 })).unwrap()["section"],
            1
        );
        for bad in [
            json!({ "section": 2 }),
            json!({ "section": -1 }),
            json!({ "section": "B" }),
            json!({ "section": 0, "action": "back" }),
        ] {
            assert!(main.event("s", &bad).is_err(), "{bad}");
        }
        // Zwykły widok: bez powrotu i zakładek, a okno nie dostaje nowych pól.
        let plain = view(json!([{ "kind": "text", "text": "a" }])).unwrap();
        assert!(plain.view.get("back").is_none() && plain.view.get("tabs").is_none());
        assert!(plain.event("s", &json!({ "action": "back" })).is_err());
        assert!(plain.event("s", &json!({ "tab": 0 })).is_err());
        let text = json!({ "kind": "text", "text": "a" });
        let many = |n: usize| json!(vec![text.clone(); n]);
        for bad in [
            json!({ "view": "s", "back": "Role" }), // ani bloków, ani zakładek
            json!({ "view": "s", "tabs": [{ "title": "", "blocks": [] }] }),
            json!({ "view": "s", "tabs": [{ "title": "a" }] }),
            json!({ "view": "s", "tabs": vec![json!({ "title": "a", "blocks": [] }); MAX_VIEW_TABS + 1] }),
            json!({ "view": "s", "tabs": [{ "title": "a", "blocks": [{ "kind": "section", "title": "b" }] }] }),
            json!({ "view": "s", "blocks": [{ "kind": "section", "title": "b" }], "tabs": [{ "title": "a", "blocks": [] }] }),
            // Limit bloków i niepowtarzalność identyfikatorów – wspólne dla wszystkich zakładek.
            json!({ "view": "s", "blocks": many(2), "tabs": [{ "title": "a", "blocks": many(MAX_BLOCKS / 2) }, { "title": "b", "blocks": many(MAX_BLOCKS / 2 - 1) }] }),
            json!({ "view": "s", "tabs": [
                { "title": "a", "blocks": [{ "kind": "list", "id": "l", "items": [] }] },
                { "title": "b", "blocks": [{ "kind": "list", "id": "l", "items": [] }] }] }),
        ] {
            assert!(parse(bad.clone()).is_err(), "{bad}");
        }
    }

    /// A10: blok uprawnień – przełączniki i trzy stany, osobny limit pozycji.
    #[test]
    fn api3_views_permissions() {
        let v = view(json!([
            { "kind": "perms", "id": "role", "filter": "Szukaj uprawnień", "groups": [
                { "title": "Ogólne", "items": [
                    { "id": "view", "label": "Wyświetlanie kanałów", "description": "opis", "value": "1" },
                    { "id": "manage", "label": "Zarządzanie kanałami", "value": "" }] }] },
            { "kind": "perms", "id": "chan", "mode": "tri", "groups": [
                { "items": [{ "id": "send", "label": "Wysyłanie", "value": "inherit" }] }] }
        ]))
        .unwrap();
        let b = &v.view["blocks"];
        assert_eq!(
            (b[0]["mode"].as_str(), b[1]["mode"].as_str()),
            (Some("toggle"), Some("tri"))
        );
        assert_eq!(b[0]["groups"][0]["items"][0]["value"], "1");
        assert_eq!(
            v.event(
                "s",
                &json!({ "block": "chan", "item": "send", "value": "deny" })
            )
            .unwrap(),
            json!({ "view": "s", "block": "chan", "item": "send", "value": "deny", "values": {} })
        );
        for (ok, ev) in [
            (
                true,
                json!({ "block": "role", "item": "view", "value": "" }),
            ),
            (
                false,
                json!({ "block": "role", "item": "view", "value": "deny" }),
            ),
            (
                false,
                json!({ "block": "chan", "item": "send", "value": "1" }),
            ),
            (
                false,
                json!({ "block": "chan", "item": "view", "value": "allow" }),
            ),
            (false, json!({ "block": "role", "item": "view" })), // samo wybranie pozycji
        ] {
            assert_eq!(v.event("s", &ev).is_ok(), ok, "{ev}");
        }
        let items = |from: usize, n: usize| -> Vec<Value> {
            (from..from + n)
                .map(|i| json!({ "id": format!("p{i}"), "label": "x", "value": "" }))
                .collect()
        };
        assert!(view(json!([{ "kind": "perms", "id": "a", "groups": [{ "items": items(0, MAX_VIEW_PERMS) }] }])).is_ok());
        for bad in [
            json!([{ "kind": "perms", "groups": [] }]),
            json!([{ "kind": "perms", "id": "a", "mode": "four", "groups": [] }]),
            json!([{ "kind": "perms", "id": "a", "mode": 3, "groups": [] }]),
            json!([{ "kind": "perms", "id": "a", "groups": [{ "items": [{ "id": "x", "label": "x" }] }] }]),
            json!([{ "kind": "perms", "id": "a", "groups": [{ "items": [{ "id": "x", "value": "" }] }] }]),
            json!([{ "kind": "perms", "id": "a", "mode": "tri", "groups": [{ "items": [{ "id": "x", "label": "x", "value": "" }] }] }]),
            json!([{ "kind": "perms", "id": "a", "groups": [{ "items": items(0, 1) }, { "items": items(0, 1) }] }]),
            json!([{ "kind": "perms", "id": "a", "groups": [{ "items": items(0, 60) }] },
                   { "kind": "perms", "id": "b", "groups": [{ "items": items(0, 41) }] }]),
        ] {
            assert!(view(bad.clone()).is_err(), "{bad}");
        }
    }

    /// A4, A5, A13: kolor, liczba, przedział; A7: karty; A13: symbole.
    #[test]
    fn api3_views_field_kinds() {
        let one = |f: Value| view(json!([{ "kind": "fields", "fields": [f] }]));
        let v = view(json!([{ "kind": "fields", "fields": [
            { "name": "c", "color": true, "value": "#FF0000", "palette": ["#00FF00"] },
            { "name": "n", "number": { "min": 0, "max": 99, "step": 5 }, "value": 10 },
            { "name": "r", "range": true, "min": 16, "max": 120, "value": "18,30" },
            { "name": "k", "choice": "cards", "value": "low", "options": [
                { "value": "none", "label": "Brak", "description": "Bez ograniczeń" }, { "value": "low" }] },
            { "name": "g", "style": "symbols", "symbols": ["♀", "♂"], "value": "f",
              "options": [{ "value": "f", "label": "Kobiety" }, { "value": "m", "label": "Mężczyźni" }] }
        ] }]))
        .unwrap();
        let f = &v.view["blocks"][0]["fields"];
        assert_eq!(
            (f[0]["value"].as_str(), &f[0]["palette"]),
            (Some("#ff0000"), &json!(["#00ff00"]))
        );
        assert_eq!(
            (f[1]["value"].as_str(), &f[1]["number"]),
            (Some("10"), &json!({ "min": 0, "max": 99, "step": 5 }))
        );
        assert_eq!(f[2]["range"], json!({ "min": 16, "max": 120 }));
        assert_eq!(f[3]["choice"], "cards");
        assert_eq!(f[3]["options"][0]["description"], "Bez ograniczeń");
        assert_eq!(f[4]["symbols"], json!(["♀", "♂"]));
        // Okno może odesłać tylko wartość we właściwej postaci.
        let v = view(json!([
            { "kind": "fields", "commit": "bar", "fields": [
                { "name": "c", "color": true, "value": "#ff0000" },
                { "name": "n", "number": { "min": 0, "max": 99 }, "value": "10" },
                { "name": "r", "range": true, "min": 16, "max": 120, "value": "18,30" }] }
        ]))
        .unwrap();
        for (ok, vals) in [
            (true, json!({ "c": "#ABCDEF", "n": "99", "r": "16,120" })),
            (false, json!({ "c": "red" })),
            (false, json!({ "c": "#ąbcd" })),
            (false, json!({ "n": "100" })),
            (false, json!({ "n": "" })),
            (false, json!({ "r": "30,18" })),
        ] {
            let got = v.event("s", &json!({ "action": "save", "values": vals }));
            assert_eq!(got.is_ok(), ok, "{vals}");
        }
        for bad in [
            json!({ "name": "a", "color": true }),
            json!({ "name": "a", "color": true, "value": "#ff0000", "palette": ["x"] }),
            json!({ "name": "a", "color": true, "value": "#ff0000", "palette": vec!["#000000"; MAX_VIEW_PALETTE + 1] }),
            json!({ "name": "a", "color": true, "number": { "min": 0, "max": 1 }, "value": "1" }),
            json!({ "name": "a", "color": true, "check": true, "value": "#ff0000" }),
            json!({ "name": "a", "number": { "min": 5, "max": 5 }, "value": 5 }),
            json!({ "name": "a", "number": { "min": 0, "max": 2_000_000 }, "value": 5 }),
            json!({ "name": "a", "number": { "min": 0, "max": 9, "step": 0 }, "value": 5 }),
            json!({ "name": "a", "number": { "min": 0, "max": 9 }, "value": 10 }),
            json!({ "name": "a", "range": true, "min": 0, "max": 9, "value": "5" }),
            json!({ "name": "a", "choice": "cards" }),
            json!({ "name": "a", "choice": "x", "value": "b", "options": [{ "value": "b" }] }),
            json!({ "name": "a", "style": "symbols", "value": "x" }),
            json!({ "name": "a", "style": "symbols", "symbols": [], "value": "b", "options": [{ "value": "b" }] }),
        ] {
            assert!(one(bad.clone()).is_err(), "{bad}");
        }
    }

    /// A9: menu wierszy i obrazek; A11: ostrzeżenie; A14: karta osoby.
    #[test]
    fn api3_views_table_menu_notice_person() {
        let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
        let v = view(json!([
            { "kind": "table", "id": "t", "columns": ["Emoji"], "rowMenu": ["Zmień", "Usuń"], "rows": [
                { "id": "e1", "cells": [":ok:"], "image": png }, ["bez id"]] },
            { "kind": "notice", "tone": "warn", "text": "Nagły napływ", "buttons": [{ "id": "pause", "label": "Wstrzymaj" }] },
            { "kind": "person", "name": "Ola", "image": png, "details": [["Wiek", 20]] }
        ]))
        .unwrap();
        let b = &v.view["blocks"];
        assert_eq!(b[0]["rowMenu"], json!(["Zmień", "Usuń"]));
        assert_eq!(b[0]["rows"][0]["image"]["type"], "image/png");
        assert_eq!(b[1]["tone"], "warn");
        assert_eq!(
            (b[2]["name"].as_str(), &b[2]["details"]),
            (Some("Ola"), &json!([["Wiek", "20"]]))
        );
        assert_eq!(
            v.event("s", &json!({ "block": "t", "item": "e1", "menu": 1 }))
                .unwrap()["action"],
            1
        );
        assert!(v.event("s", &json!({ "action": "pause" })).is_ok());
        assert!(
            v.event("s", &json!({ "block": "t", "item": "e1", "menu": 2 }))
                .is_err()
        );
        let button = |i: usize| json!({ "id": format!("b{i}"), "label": "x" });
        for bad in [
            json!([{ "kind": "table", "id": "t", "columns": ["a"], "rows": [], "rowMenu": [] }]),
            json!([{ "kind": "table", "id": "t", "columns": ["a"], "rows": [{ "id": "a", "cells": [], "image": "???" }] }]),
            json!([{ "kind": "notice", "text": "" }]),
            json!([{ "kind": "notice", "text": "a", "tone": "zly" }]),
            json!([{ "kind": "notice", "text": "a", "buttons": [button(0), button(1), button(2)] }]),
            json!([{ "kind": "person" }]),
            json!([{ "kind": "person", "name": "a", "details": vec![json!(["a", "b"]); 13] }]),
        ] {
            assert!(view(bad.clone()).is_err(), "{bad}");
        }
    }

    /// A6: plik użytkownika – typ po zawartości, rodzaj i limit z treści widoku, „Usuń”.
    #[test]
    fn api3_views_user_files() {
        let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
        let ogg = B64.encode(b"OggS1234");
        let v = view(json!([
            { "kind": "fields", "fields": [
                { "name": "icon", "image": "round", "value": png }, { "name": "tiny", "image": "banner", "max_bytes": 10 }] },
            { "kind": "buttons", "buttons": [
                { "id": "emoji", "label": "Dodaj…", "file": "image" }, { "id": "sound", "label": "Dźwięk…", "file": "audio" }] }
        ]))
        .unwrap();
        let f = &v.view["blocks"][0]["fields"];
        assert_eq!(f[0]["preview"]["type"], "image/png");
        assert_eq!(f[1]["preview"], Value::Null);
        let file = |d: &str| json!({ "name": "../../a.png", "data": d });
        let ev = v
            .event("s", &json!({ "field": "icon", "file": file(png) }))
            .unwrap();
        assert_eq!(ev["file"]["type"], "image/png");
        assert!(!ev["file"]["name"].as_str().unwrap().contains('/'));
        for (ok, ev) in [
            (true, json!({ "field": "icon", "remove": true })),
            (true, json!({ "action": "emoji", "file": file(png) })),
            (true, json!({ "action": "sound", "file": file(&ogg) })),
            (false, json!({ "action": "sound", "file": file(png) })),
            (false, json!({ "action": "emoji", "file": file(&ogg) })),
            (
                false,
                json!({ "action": "emoji", "file": file(&B64.encode("tekst")) }),
            ),
            (false, json!({ "action": "emoji", "file": file("???") })),
            (false, json!({ "action": "emoji" })), // bez wybranego pliku
            (false, json!({ "action": "emoji", "remove": true })),
            (false, json!({ "field": "tiny", "file": file(png) })), // ponad `max_bytes`
            (
                false,
                json!({ "field": "icon", "file": file(png), "remove": true }),
            ),
            (
                false,
                json!({ "field": "icon", "action": "emoji", "file": file(png) }),
            ),
            (
                false,
                json!({ "values": { "icon": "x" }, "action": "emoji", "file": file(png) }),
            ),
        ] {
            assert_eq!(v.event("s", &ev).is_ok(), ok, "{ev}");
        }
        let big = B64.encode(vec![0u8; MAX_VIEW_FILE + 1]);
        assert!(view_file(&file(&big)).unwrap_err().contains("za duży"));
        for bad in [
            json!([{ "kind": "fields", "fields": [{ "name": "a", "image": "oval" }] }]),
            json!([{ "kind": "fields", "fields": [{ "name": "a", "image": "round", "max_bytes": MAX_VIEW_FILE + 1 }] }]),
            json!([{ "kind": "fields", "fields": [{ "name": "a", "image": "round" }, { "name": "a" }] }]),
            json!([{ "kind": "fields", "fields": [{ "name": "a", "image": "round", "color": true }] }]),
            json!([{ "kind": "buttons", "buttons": [{ "id": "a", "label": "a", "file": "video" }] }]),
        ] {
            assert!(view(bad.clone()).is_err(), "{bad}");
        }
    }

    /// B3: podmiana bloków po `id` z limitami całego widoku; B4: `busy`.
    #[test]
    fn api3_views_patch_and_busy() {
        let v = View::parse(&json!({ "view": "s", "title": "T",
            "blocks": [{ "kind": "text", "id": "info", "text": "stary" }],
            "tabs": [{ "title": "a", "blocks": [
                { "kind": "list", "id": "m", "busy": "wait", "items": [] },
                { "kind": "buttons", "buttons": [{ "id": "go", "label": "Go", "busy": "wait" }] }] }] }))
        .unwrap()
        .1;
        assert_eq!(v.view["tabs"][0]["blocks"][0]["busy"], "wait");
        assert_eq!(v.view["tabs"][0]["blocks"][1]["buttons"][0]["busy"], "wait");
        let p = v
            .patched(
                &json!({ "view": "s", "blocks": [
                { "kind": "list", "id": "m", "items": [{ "id": "ola", "label": "Ola" }] },
                { "kind": "notice", "id": "info", "text": "nowy" }] }),
                None,
            )
            .unwrap();
        assert_eq!(p.view["blocks"][0]["kind"], "notice");
        assert!(p.view["tabs"][0]["blocks"][0].get("busy").is_none());
        assert!(
            p.event("s", &json!({ "block": "m", "item": "ola" }))
                .is_ok()
        );
        assert!(
            v.event("s", &json!({ "block": "m", "item": "ola" }))
                .is_err()
        );
        // Kolejna zmiana widzi poprzednią.
        assert!(
            p.patched(
                &json!({ "blocks": [{ "kind": "text", "id": "info", "text": "x" }] }),
                None
            )
            .is_ok()
        );
        for bad in [
            json!({}),
            json!({ "blocks": [{ "kind": "text", "text": "x" }] }),
            json!({ "blocks": [{ "kind": "text", "id": "nie-ma", "text": "x" }] }),
            json!({ "blocks": [{ "kind": "zly", "id": "info" }] }),
            json!({ "blocks": [{ "kind": "text", "id": "info" }, { "kind": "text", "id": "info" }] }),
            json!({ "blocks": [{ "kind": "buttons", "id": "info", "buttons": [{ "id": "go", "label": "drugi" }] }] }),
        ] {
            assert!(v.patched(&bad, None).is_err(), "{bad}");
        }
        assert!(view(json!([{ "kind": "text", "text": "a", "busy": "draw" }])).is_err());
    }

    /// C1: szkielety – nagłówek, szczegóły, kreator; C2: bloki układu; C3: pola w układzie.
    #[test]
    fn api3_views_layouts() {
        let parse = |v: Value| View::parse(&v).map(|(_, v)| v);
        let text = json!({ "kind": "text", "text": "a" });
        let v = parse(json!({ "view": "s", "layout": "settings", "header": { "title": "BTB", "subtitle": "213 online" },
            "blocks": [{ "kind": "section", "title": "a" }, text] }))
        .unwrap();
        assert_eq!(
            (&v.view["layout"], &v.view["header"]["subtitle"]),
            (&json!("settings"), &json!("213 online"))
        );
        // Nieznany szkielet – zwykły widok.
        let v = parse(json!({ "view": "s", "layout": "cube", "blocks": [] })).unwrap();
        assert!(v.view.get("layout").is_none());

        let v = parse(json!({ "view": "s", "layout": "master-detail",
            "blocks": [{ "kind": "list", "id": "l", "items": [{ "id": "a", "label": "a" }] }],
            "detail": { "title": "A", "blocks": [{ "kind": "buttons", "id": "b", "buttons": [{ "id": "go", "label": "x" }] }] } }))
        .unwrap();
        assert!(v.event("s", &json!({ "action": "go" })).is_ok());
        assert!(
            v.patched(
                &json!({ "blocks": [{ "kind": "divider", "id": "b" }] }),
                None
            )
            .is_ok()
        );

        let wizard = |step: Value| {
            parse(
                json!({ "view": "s", "layout": "wizard", "steps": ["Konto", "Gotowe"], "step": step, "blocks": [text] }),
            )
        };
        let (first, last) = (wizard(json!(0)).unwrap(), wizard(json!(1)).unwrap());
        for (v, ok) in [(&first, [true, false, false]), (&last, [false, true, true])] {
            for (a, ok) in ["next", "finish", "back"].iter().zip(ok) {
                assert_eq!(v.event("s", &json!({ "action": a })).is_ok(), ok, "{a}");
            }
        }
        assert!(wizard(json!(2)).is_err() && wizard(Value::Null).is_err());

        let v = view(json!([
            { "kind": "row", "blocks": [
                { "kind": "card", "title": "Karta", "button": { "id": "edit", "label": "Zmień" }, "blocks": [{ "kind": "text", "id": "t", "text": "a" }] },
                { "kind": "collapse", "title": "Więcej", "open": true, "blocks": [] }] },
            { "kind": "divider" },
            { "kind": "fields", "inline": true, "fields": [
                { "name": "q", "width": "s", "placeholder": "Szukaj", "required": true }] }
        ]))
        .unwrap();
        assert!(v.event("s", &json!({ "action": "edit" })).is_ok());
        let f = &v.view["blocks"][2]["fields"][0];
        assert_eq!(
            (&f["width"], &f["placeholder"], &f["required"]),
            (&json!("s"), &json!("Szukaj"), &json!(true))
        );
        // Zmiana bloku wewnątrz karty w rzędzie.
        let p = v
            .patched(
                &json!({ "blocks": [{ "kind": "text", "id": "t", "text": "b" }] }),
                None,
            )
            .unwrap();
        assert_eq!(p.view["blocks"][0]["blocks"][0]["blocks"][0]["text"], "b");
        // Limit bloków: równo tyle przechodzi, o jeden więcej – nie.
        assert!(view(json!(vec![text.clone(); MAX_BLOCKS])).is_ok());
        assert!(view(json!(vec![text.clone(); MAX_BLOCKS + 1])).is_err());
        let card = |inner: Value| json!({ "kind": "card", "blocks": [inner] });
        assert!(view(json!([card(card(text.clone()))])).is_ok());
        for bad in [
            json!([card(card(card(text.clone())))]),
            json!([{ "kind": "row", "blocks": [text] }]),
            json!([{ "kind": "row", "blocks": [text, text, text, text] }]),
            json!([{ "kind": "collapse", "blocks": [] }]),
            json!([card(json!({ "kind": "section", "title": "a" }))]),
            json!([{ "kind": "card", "blocks": vec![text.clone(); MAX_BLOCKS] }]), // karta też jest blokiem
            json!([{ "kind": "fields", "fields": [{ "name": "q", "width": "xl" }] }]),
        ] {
            assert!(view(bad.clone()).is_err(), "{bad}");
        }
        for bad in [
            json!({ "view": "s", "layout": "wizard", "steps": [], "step": 0, "blocks": [] }),
            json!({ "view": "s", "layout": "wizard", "steps": ["a"], "step": 0, "back": "x", "blocks": [] }),
            json!({ "view": "s", "layout": "master-detail", "blocks": [{ "kind": "section", "title": "a" }] }),
            json!({ "view": "s", "header": {}, "blocks": [] }),
        ] {
            assert!(parse(bad.clone()).is_err(), "{bad}");
        }
    }

    /// Od 0.9.20 (B1): zbiór widoków bez sesji – limit, zmiana, zdarzenia i zamknięcie.
    #[test]
    fn api3_views_set_without_session() {
        let mut set = ViewSet::default();
        let mut shown: Vec<(String, bool)> = Vec::new();
        let open = |id: &str| {
            json!({ "view": id, "title": id, "blocks": [
            { "kind": "buttons", "id": "p", "buttons": [{ "id": "ok", "label": "OK" }] }] })
        };
        for id in ["a", "b", "c", "d"] {
            let r = set.action("view-open", &open(id), |i, v| {
                shown.push((i.into(), v.is_some()));
                Ok(())
            });
            assert_eq!(r, Ok(None));
        }
        // Piąty zamyka najstarszy.
        let r = set.action("view-open", &open("e"), |i, v| {
            shown.push((i.into(), v.is_some()));
            Ok(())
        });
        assert_eq!(r, Ok(Some("a".into())));
        assert_eq!(shown[4..], [("a".into(), false), ("e".into(), true)]);
        // Odmowa programu – widoku nie ma.
        set.action("view-close", &json!({ "view": "e" }), |_, _| Ok(()))
            .unwrap();
        assert!(
            set.action("view-open", &open("f"), |_, _| Err("pełno".into()))
                .is_err()
        );
        assert!(
            set.event("view-event", &json!({ "view": "f", "action": "ok" }))
                .is_none()
        );
        let ev = set.event(
            "view-event",
            &json!({ "view": "b", "action": "ok", "values": {} }),
        );
        assert_eq!(ev.unwrap().unwrap()["action"], "ok");
        assert!(
            set.event(
                "view-event",
                &json!({ "view": "b", "action": "zle", "values": {} })
            )
            .unwrap()
            .is_err()
        );
        assert_eq!(
            set.event("view-closed", &json!({ "view": "b" })),
            Some(Ok(json!({ "view": "b" })))
        );
        assert!(set.event("view-closed", &json!({ "view": "b" })).is_none());
        let mut left = set.clear();
        left.sort();
        assert_eq!(left, ["c", "d"]);
    }

    /// Od 0.9.20 (B2): osobne okno – rozmiar w granicach, zły opis odrzucony, zmiana go nie gubi.
    #[test]
    fn api3_views_own_window() {
        let args = |w: Value| {
            json!({ "view": "v", "title": "T", "window": w,
            "blocks": [{ "kind": "text", "id": "t", "text": "x" }] })
        };
        let v = View::parse(&args(json!({ "mode": "own", "width": 9000, "height": 10,
            "icon": "logo" })))
        .unwrap()
        .1;
        assert_eq!(
            v.view["window"],
            json!({ "mode": "own", "width": 1600, "height": 240, "icon": "logo" })
        );
        let p = v
            .patched(
                &json!({ "blocks": [{ "kind": "text", "id": "t", "text": "y" }] }),
                None,
            )
            .unwrap();
        assert_eq!(p.view["window"], v.view["window"]);
        for tab in [
            json!(null),
            json!({}),
            json!({ "mode": "tab", "width": 500 }),
        ] {
            assert!(
                View::parse(&args(tab))
                    .unwrap()
                    .1
                    .view
                    .get("window")
                    .is_none()
            );
        }
        for bad in [
            json!("own"),
            json!({ "mode": "x" }),
            json!({ "mode": "own", "width": "5" }),
            json!({ "mode": "own", "icon": "../x" }),
        ] {
            assert!(View::parse(&args(bad)).is_err());
        }
    }

    /// Od 0.9.20 (B5): widok ze szkieletem do odpowiedzi wtyczki; otwartego nie podmienia.
    #[test]
    fn api3_views_placeholder() {
        let mut set = ViewSet::default();
        let mut last = Value::Null;
        set.placeholder("ust", "Ustawienia", &json!({ "mode": "own" }), |_, v| {
            last = v.cloned().unwrap_or_default();
            Ok(())
        })
        .unwrap();
        assert_eq!(last["title"], "Ustawienia");
        assert_eq!(last["window"]["mode"], "own");
        assert_eq!(last["blocks"][0]["busy"], "wait");
        let open = json!({ "view": "ust", "title": "Gotowe", "blocks": [] });
        set.action("view-open", &open, |_, _| Ok(())).unwrap();
        set.placeholder("ust", "Ustawienia", &json!({ "mode": "own" }), |_, v| {
            last = v.cloned().unwrap_or_default();
            Ok(())
        })
        .unwrap();
        assert_eq!(last["title"], "Gotowe");
    }
}

#[cfg(test)]
mod api3_ui {
    use super::*;

    fn ui() -> ViewUi {
        let c = json!({ "version": 1,
            "variables": { "role": { "type": "color", "default": "red", "runtime": true },
                "gap": { "type": "length", "default": "1px" } },
            "parts": { "row": "" }, "states": { "active": "", "muted": "" },
            "hooks": { "row": { "markers": { "label": "", "badge": "", "extra": "" } },
                "reel": { "markers": { "text": "" } } } });
        ViewUi {
            plugin: "role".into(),
            contract: plugin_ui::Contract::parse(c.to_string().as_bytes()).unwrap(),
        }
    }

    fn view(block: Value, ui: Option<&ViewUi>) -> Result<Value, String> {
        View::parse_ui(&json!({ "view": "s", "blocks": [block] }), ui)
            .map(|(_, v)| v.view["blocks"][0].clone())
    }

    /// Nagłówek okna: część, stan, zmienne i hook z kontraktu (od 0.9.29), baner obok obrazka.
    #[test]
    fn api3_ui_header_has_hook_and_banner() {
        let ui = {
            let mut u = ui();
            let c = json!({ "version": 1, "parts": { "card": "" },
                "hooks": { "top": { "markers": { "title": "", "subtitle": "", "extra": "" }, "slots": { "image": "" } } } });
            u.contract = plugin_ui::Contract::parse(c.to_string().as_bytes()).unwrap();
            u
        };
        let header = |more: Value, ui: Option<&ViewUi>| {
            let mut h = json!({ "title": "BTB", "subtitle": "213 online" });
            h.as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            View::parse_ui(&json!({ "view": "s", "header": h, "blocks": [] }), ui)
                .map(|(_, v)| v.view["header"].clone())
        };
        let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
        let h = header(
            json!({ "part": "card", "hook": "top", "markers": { "extra": "x" }, "banner": png }),
            Some(&ui),
        )
        .unwrap();
        assert_eq!(h["part"], "role.card");
        assert_eq!(
            h["values"],
            json!({ "title": "BTB", "subtitle": "213 online", "extra": "x" })
        );
        assert!(h["banner"].is_object() || h["banner"].is_string());
        assert!(h["image"].is_null());
        // Bez dodatków – jak dotąd; hook spoza kontraktu, bez kontraktu i zły baner – odmowa.
        assert!(header(json!({}), None).unwrap().get("hook").is_none());
        assert!(header(json!({ "hook": "inny" }), Some(&ui)).is_err());
        assert!(header(json!({ "hook": "top" }), None).is_err());
        assert!(header(json!({ "banner": "%%" }), None).is_err());
    }

    #[test]
    fn api3_ui_parts_states_vars_and_hooks() {
        let ui = ui();
        let list = |it: Value| {
            let mut o = json!({ "id": "a", "label": "Moderator", "badge": "3" });
            o.as_object_mut()
                .unwrap()
                .extend(it.as_object().unwrap().clone());
            json!({ "kind": "list", "id": "l", "items": [o] })
        };
        let b = view(
            list(
                json!({ "part": "row", "state": "active muted", "vars": { "role": "#AABBCC" },
                "hook": "row", "markers": { "extra": "{{label}} <b>" } }),
            ),
            Some(&ui),
        )
        .unwrap();
        let it = &b["items"][0];
        assert_eq!(
            (&it["part"], &it["state"]),
            (&json!("role.row"), &json!("active muted"))
        );
        assert_eq!(it["vars"], json!({ "--px-role-role": "#aabbcc" }));
        // Znaczniki: z pól elementu i z `markers`, zawsze dosłowny tekst.
        assert_eq!(
            it["values"],
            json!({ "label": "Moderator", "badge": "3", "extra": "{{label}} <b>" })
        );
        for bad in [
            json!({ "part": "inna" }),
            json!({ "part": "role.row" }),
            json!({ "state": "active zle" }),
            json!({ "state": 1 }),
            json!({ "vars": { "role": "red" } }),
            json!({ "vars": { "role": "#aabbcc;x:y" } }),
            json!({ "vars": { "gap": "2px" } }),
            json!({ "vars": { "--hk-bg": "#aabbcc" } }),
            json!({ "vars": [] }),
            json!({ "hook": "brak" }),
            json!({ "hook": "row", "markers": { "inny": "x" } }),
            json!({ "hook": "row", "markers": { "extra": 1 } }),
            json!({ "markers": { "extra": "x" } }),
        ] {
            assert!(view(list(bad.clone()), Some(&ui)).is_err(), "{bad}");
        }
        // Wtyczka bez kontraktu.
        assert!(view(list(json!({ "part": "row" })), None).is_err());
        assert!(view(list(json!({})), None).is_ok());
        // Przycisk: część tak, hook nie.
        let btn = |k: &str, v: &str| json!({ "kind": "buttons", "buttons": [{ "id": "a", "label": "A", k: v }] });
        assert!(view(btn("part", "row"), Some(&ui)).is_ok());
        assert!(view(btn("hook", "row"), Some(&ui)).is_err());
    }

    #[test]
    fn api3_ui_busy_hook() {
        let ui = ui();
        let b = |busy: &str| json!({ "kind": "text", "id": "t", "text": "Szukam…", "busy": busy, "part": "row" });
        let ok = view(b("reel"), Some(&ui)).unwrap();
        assert_eq!(
            (&ok["busy"], &ok["values"]),
            (&json!("reel"), &json!({ "text": "Szukam…" }))
        );
        assert_eq!(view(b("wait"), Some(&ui)).unwrap()["busy"], "wait");
        assert!(view(b("inne"), Some(&ui)).is_err());
        assert!(view(json!({ "kind": "text", "text": "a", "busy": "reel" }), None).is_err());
    }

    /// `view-patch` sprawdza zmienione bloki z tym samym kontraktem.
    #[test]
    fn api3_ui_patch() {
        let mut set = ViewSet::new(Some(Arc::new(ui())));
        let mut last = Value::Null;
        let mut act = |set: &mut ViewSet, name: &str, part: &str| {
            let args = json!({ "view": "s", "blocks": [{ "kind": "text", "id": "t", "text": "x", "part": part }] });
            set.action(name, &args, |_, v| {
                last = v.cloned().unwrap_or_default();
                Ok(())
            })
        };
        assert!(act(&mut set, "view-open", "row").is_ok());
        assert!(act(&mut set, "view-patch", "inna").is_err());
        assert!(act(&mut set, "view-patch", "row").is_ok());
        assert_eq!(last["blocks"][0]["part"], "role.row");
    }
}
