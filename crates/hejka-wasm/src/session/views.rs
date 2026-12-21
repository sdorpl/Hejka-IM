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
//! przycisk główny (`primary`). Nowe pola są opcjonalne – starszy program je pomija.

use std::collections::{HashMap, HashSet};

use hejka_core::contact;
use serde_json::{Map, Value, json};
use unicode_segmentation::UnicodeSegmentation;

use super::Session;
use super::dialog::{dialog_image, line, lines, valid_field_name};

/// Najwięcej otwartych widoków jednej sesji (konta).
pub const MAX_VIEWS: usize = 4;
/// Najwięcej bloków w widoku.
pub const MAX_BLOCKS: usize = 64;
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
/// Najgłębsze wcięcie elementu listy.
pub const MAX_VIEW_INDENT: u64 = 3;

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
    /// Od 0.9.20: blok → elementy z przełącznikiem w wierszu (`toggle`).
    toggles: HashMap<String, HashSet<String>>,
    /// Blok → element → liczba pozycji menu „⋮”.
    menus: HashMap<String, HashMap<String, usize>>,
    /// Blok z przeciąganiem (`reorder`) → wszystkie elementy bloku.
    orders: HashMap<String, HashSet<String>>,
    /// Widok ma pola z paskiem zapisu (`commit: "bar"`) – okno może wysłać `action: "save"`.
    save: bool,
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
            .filter(|c| {
                c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())
            })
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
struct Ctx {
    v: View,
    ids: HashSet<String>,
    images: usize,
    image_bytes: usize,
}

impl Ctx {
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

    fn block(&mut self, b: &Value) -> Result<Value, String> {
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
            "buttons" => {
                Ok(json!({ "kind": "buttons", "buttons": self.buttons(b, MAX_VIEW_BUTTONS)? }))
            }
            _ => {
                Err("blok: „kind” – section, text, list, table, images, fields albo buttons".into())
            }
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
            let mut menu = Vec::new();
            if let Some(m) = it.get("menu").filter(|m| !m.is_null()) {
                let m = m
                    .as_array()
                    .filter(|m| !header && !m.is_empty() && m.len() <= MAX_VIEW_MENU)
                    .ok_or(format!(
                        "element „{item}”: „menu” – od 1 do {MAX_VIEW_MENU} pozycji"
                    ))?;
                for e in m {
                    let e = e
                        .as_str()
                        .map(|e| contact::clean_text(e, MAX_VIEW_MENU_LABEL))
                        .filter(|e| !e.is_empty())
                        .ok_or(format!("element „{item}”: pozycja menu – niepusty tekst"))?;
                    menu.push(e);
                }
                menus.insert(item.clone(), menu.len());
            }
            if !header {
                pick.insert(item.clone());
            }
            items.push(json!({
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
            }));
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
        let mut seen = HashSet::new();
        let mut rows = Vec::new();
        for r in list(b, "rows", MAX_VIEW_ROWS, "tabela")? {
            // Wiersz: lista komórek albo `{ "id", "cells" }` – wiersz do wyboru.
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
            rows.push(json!({ "id": row_id, "cells": cells }));
        }
        self.v.items.insert(id.clone(), seen);
        Ok(json!({ "kind": "table", "id": id, "columns": columns, "rows": rows }))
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
            out.push(self.field(f)?);
        }
        Ok(
            json!({ "kind": "fields", "fields": out, "commit": if bar { json!("bar") } else { Value::Null } }),
        )
    }

    fn field(&mut self, f: &Value) -> Result<Value, String> {
        let v = &mut self.v;
        let name = id_of(f, "name", "pole")?;
        let max = match f.get("max") {
            None | Some(Value::Null) => VIEW_FIELD_DEFAULT,
            Some(m) => m
                .as_u64()
                .filter(|n| (1..=VIEW_FIELD_MAX as u64).contains(n))
                .ok_or(format!("pole: „max” od 1 do {VIEW_FIELD_MAX}"))?
                as usize,
        };
        if v.fields.insert(name.clone(), max).is_some() {
            return Err(format!("pole „{name}” powtórzone"));
        }
        if v.fields.len() > MAX_VIEW_VALUES {
            return Err(format!("widok: najwięcej {MAX_VIEW_VALUES} pól"));
        }
        let value = f
            .get("value")
            .and_then(Value::as_str)
            .map(|t| lines(t, max))
            .unwrap_or_default();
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
                options.push(json!({ "value": val,
                    "label": if label.is_empty() { val.to_owned() } else { label } }));
            }
            v.choices.insert(name.clone(), allowed);
        } else if check {
            v.choices
                .insert(name.clone(), ["1".to_owned(), String::new()].into());
        }
        if let Some(allowed) = v.choices.get(&name)
            && !allowed.contains(&value)
        {
            return Err(format!("pole „{name}”: wartość spoza wyboru"));
        }
        if flag(f, "send") {
            v.sends.insert(name.clone());
        }
        Ok(json!({
            "name": name,
            "label": line(f, "label", MAX_VIEW_LABEL),
            "value": value,
            "max": max,
            "multiline": flag(f, "multiline"),
            "options": if options.is_empty() { Value::Null } else { json!(options) },
            "check": check && options.is_empty(),
            "send": v.sends.contains(&name),
            "description": line(f, "description", MAX_VIEW_DESC),
        }))
    }

    /// Przyciski (`buttons` bloku): `id`, `label`, `danger`, od 0.9.20 `primary`.
    fn buttons(&mut self, b: &Value, max: usize) -> Result<Vec<Value>, String> {
        let mut out = Vec::new();
        for btn in list(b, "buttons", max, "przyciski")? {
            let id = id_of(btn, "id", "przycisk")?;
            let label = line(btn, "label", MAX_VIEW_LABEL);
            if label.is_empty() || !self.v.buttons.insert(id.clone()) {
                return Err(format!("przycisk „{id}”: brak „label” albo powtórzony"));
            }
            out.push(
                json!({ "id": id, "label": label, "danger": flag(btn, "danger"),
                "primary": flag(btn, "primary") }),
            );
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

impl View {
    /// Widok z akcji `view-open`: `view` (identyfikator), `title`, `blocks`.
    pub fn parse(args: &Value) -> Result<(String, View), String> {
        let id = id_of(args, "view", "widok")?;
        let title = line(args, "title", MAX_VIEW_TITLE);
        let blocks = list(args, "blocks", MAX_BLOCKS, "widok")?;
        let mut cx = Ctx {
            v: View::default(),
            ids: HashSet::new(),
            images: 0,
            image_bytes: 0,
        };
        let mut out = Vec::with_capacity(blocks.len());
        for b in blocks {
            out.push(cx.block(b)?);
        }
        let mut v = cx.v;
        v.view = json!({ "view": id, "title": title, "blocks": out });
        Ok((id, v))
    }

    /// Działanie z okna → dane `view-event`. Okno podaje `values` i jedno z: `field` (pole z
    /// `send`), `action` (przycisk, od 0.9.20 też `save`), `block` + `item` (wybór elementu),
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
                values.insert(k.clone(), Value::String(lines(t, *max)));
            }
        }
        let mut ev = json!({ "view": id, "values": values });
        let has = |k: &str| data.get(k).is_some_and(|x| !x.is_null());
        let only = |keys: &[&str]| {
            ["field", "action", "item", "value", "menu", "order", "block"]
                .iter()
                .all(|k| keys.contains(k) || !has(k))
        };
        let bad = || Err::<Value, String>("działanie widoku: jedno działanie naraz".into());
        let block = data.get("block").and_then(Value::as_str);
        let item = data.get("item").and_then(Value::as_str);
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
            if !self.toggles.get(block).is_some_and(|s| s.contains(item))
                || !(val == "1" || val.is_empty())
            {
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
                if !has("block") && (self.buttons.contains(a) || (a == "save" && self.save)) =>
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

impl Session {
    /// `view-open` i `view-close`.
    pub(super) fn view_action(&mut self, name: &str, args: &Value) -> Result<(), String> {
        let host = self.cfg.host.clone().ok_or("widoki wtyczki niedostępne")?;
        if name == "view-close" {
            let id = id_of(args, "view", "widok")?;
            if self.views.remove(&id).is_some() {
                host.view(&id, None)?;
            }
            return Ok(());
        }
        let (id, view) = View::parse(args)?;
        if !self.views.contains_key(&id) && self.views.len() >= MAX_VIEWS {
            return Err(format!("najwięcej {MAX_VIEWS} widoków naraz"));
        }
        host.view(&id, Some(&view.view))?;
        self.views.insert(id, view);
        Ok(())
    }

    /// Z okna programu: `view-event` (działanie) albo `view-closed` (zamknięcie przez
    /// użytkownika). Nieznany widok albo działanie spoza jego treści – pomijane.
    pub(super) fn view_command(&mut self, name: &str, data: &Value) -> Option<Value> {
        let id = data.get("view").and_then(Value::as_str)?.to_owned();
        if name == "view-closed" {
            self.views.remove(&id)?;
            return Some(self.event("view-closed", json!({ "view": id })));
        }
        match self.views.get(&id)?.event(&id, data) {
            Ok(ev) => {
                self.gesture = Some(tokio::time::Instant::now());
                Some(self.event("view-event", ev))
            }
            Err(e) => {
                eprintln!("wtyczka {}: view-event: {e}", self.cfg.plugin);
                None
            }
        }
    }

    /// Koniec sesji: okna widoków się zamykają.
    pub(super) fn close_views(&mut self) {
        let ids: Vec<String> = self.views.drain().map(|(id, _)| id).collect();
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
}
