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

use std::collections::{HashMap, HashSet};

use hejka_core::contact;
use serde_json::{Map, Value, json};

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

/// Sprawdzony widok: dane dla okna programu i to, co okno może odesłać.
#[derive(Debug, Clone, PartialEq)]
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

impl View {
    /// Widok z akcji `view-open`: `view` (identyfikator), `title`, `blocks`.
    pub fn parse(args: &Value) -> Result<(String, View), String> {
        let id = id_of(args, "view", "widok")?;
        let title = line(args, "title", MAX_VIEW_TITLE);
        let blocks = list(args, "blocks", MAX_BLOCKS, "widok")?;
        let mut v = View {
            view: Value::Null,
            buttons: HashSet::new(),
            items: HashMap::new(),
            fields: HashMap::new(),
            choices: HashMap::new(),
            sends: HashSet::new(),
        };
        let mut ids: HashSet<String> = HashSet::new();
        let (mut images, mut image_bytes) = (0usize, 0usize);
        let mut image = |d: &Value, what: &str| -> Result<Value, String> {
            let d = d.as_str().ok_or(format!("{what}: obrazek w base64"))?;
            let (img, len) = dialog_image(d, what)?;
            images += 1;
            image_bytes += len;
            if images > MAX_VIEW_IMAGES || image_bytes > MAX_VIEW_IMAGE_BYTES {
                return Err(format!(
                    "widok: najwięcej {MAX_VIEW_IMAGES} obrazków, razem do {} KiB",
                    MAX_VIEW_IMAGE_BYTES / 1024
                ));
            }
            Ok(img)
        };
        let mut out = Vec::with_capacity(blocks.len());
        for b in blocks {
            let kind = b.get("kind").and_then(Value::as_str).unwrap_or("");
            // Identyfikator bloku – potrzebny tam, gdzie okno coś odsyła.
            let block_id = |ids: &mut HashSet<String>| -> Result<String, String> {
                let id = id_of(b, "id", "blok")?;
                if !ids.insert(id.clone()) {
                    return Err(format!("blok „{id}” powtórzony"));
                }
                Ok(id)
            };
            let view_block = match kind {
                "section" => {
                    let title = line(b, "title", MAX_VIEW_LABEL);
                    if title.is_empty() {
                        return Err("sekcja: brak „title”".into());
                    }
                    json!({ "kind": "section", "title": title })
                }
                "text" => {
                    let style = match b.get("style").and_then(Value::as_str) {
                        None | Some("normal") => "normal",
                        Some("heading") => "heading",
                        Some("dim") => "dim",
                        Some(_) => {
                            return Err("blok tekstu: „style” – normal, heading albo dim".into());
                        }
                    };
                    let text = b
                        .get("text")
                        .and_then(Value::as_str)
                        .map(|t| lines(t, MAX_VIEW_TEXT))
                        .unwrap_or_default();
                    json!({ "kind": "text", "style": style, "text": text })
                }
                "list" => {
                    let id = block_id(&mut ids)?;
                    let mut seen = HashSet::new();
                    let mut items = Vec::new();
                    for it in list(b, "items", MAX_ITEMS, "lista")? {
                        let item = id_of(it, "id", "element listy")?;
                        if !seen.insert(item.clone()) {
                            return Err(format!("element listy „{item}” powtórzony"));
                        }
                        let label = line(it, "label", MAX_VIEW_LABEL);
                        if label.is_empty() {
                            return Err("element listy: brak „label”".into());
                        }
                        let img = match it.get("image") {
                            None | Some(Value::Null) => Value::Null,
                            Some(d) => image(d, "element listy")?,
                        };
                        items.push(json!({
                            "id": item,
                            "label": label,
                            "description": line(it, "description", MAX_VIEW_DESC),
                            "image": img,
                        }));
                    }
                    v.items.insert(id.clone(), seen);
                    json!({ "kind": "list", "id": id, "items": items })
                }
                "table" => {
                    let id = block_id(&mut ids)?;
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
                    v.items.insert(id.clone(), seen);
                    json!({ "kind": "table", "id": id, "columns": columns, "rows": rows })
                }
                "images" => {
                    let mut out = Vec::new();
                    for it in list(b, "images", MAX_VIEW_IMAGES, "galeria")? {
                        out.push(json!({
                            "image": image(it.get("data").unwrap_or(&Value::Null), "galeria")?,
                            "label": line(it, "label", MAX_VIEW_LABEL),
                        }));
                    }
                    json!({ "kind": "images", "images": out })
                }
                "fields" => {
                    let mut out = Vec::new();
                    for f in list(b, "fields", MAX_VIEW_FIELDS, "pola")? {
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
                        let check = f.get("check").and_then(Value::as_bool) == Some(true);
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
                        if f.get("send").and_then(Value::as_bool) == Some(true) {
                            v.sends.insert(name.clone());
                        }
                        out.push(json!({
                            "name": name,
                            "label": line(f, "label", MAX_VIEW_LABEL),
                            "value": value,
                            "max": max,
                            "multiline": f.get("multiline").and_then(Value::as_bool) == Some(true),
                            "options": if options.is_empty() { Value::Null } else { json!(options) },
                            "check": check && options.is_empty(),
                            "send": v.sends.contains(&name),
                            "description": line(f, "description", MAX_VIEW_DESC),
                        }));
                    }
                    json!({ "kind": "fields", "fields": out })
                }
                "buttons" => {
                    let mut out = Vec::new();
                    for btn in list(b, "buttons", MAX_VIEW_BUTTONS, "przyciski")? {
                        let id = id_of(btn, "id", "przycisk")?;
                        let label = line(btn, "label", MAX_VIEW_LABEL);
                        if label.is_empty() || !v.buttons.insert(id.clone()) {
                            return Err(format!("przycisk „{id}”: brak „label” albo powtórzony"));
                        }
                        let danger = btn.get("danger").and_then(Value::as_bool) == Some(true);
                        out.push(json!({ "id": id, "label": label, "danger": danger }));
                    }
                    json!({ "kind": "buttons", "buttons": out })
                }
                _ => {
                    return Err(
                        "blok: „kind” – section, text, list, table, images, fields albo buttons"
                            .into(),
                    );
                }
            };
            out.push(view_block);
        }
        v.view = json!({ "view": id, "title": title, "blocks": out });
        Ok((id, v))
    }

    /// Działanie z okna (`block`, `item` albo `action`, `values`) → dane `view-event`.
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
        if let Some(f) = data.get("field").filter(|f| !f.is_null()) {
            let f = f.as_str().filter(|f| self.sends.contains(*f));
            let f = f.ok_or("pole bez „send”")?;
            if data.get("action").is_some_and(|a| !a.is_null())
                || data.get("item").is_some_and(|i| !i.is_null())
            {
                return Err("działanie widoku: pole albo przycisk albo element".into());
            }
            ev["field"] = json!(f);
            return Ok(ev);
        }
        match (data.get("action").and_then(Value::as_str), data.get("item")) {
            (Some(a), None) if self.buttons.contains(a) => ev["action"] = json!(a),
            (None, Some(Value::String(item))) => {
                let block = data
                    .get("block")
                    .and_then(Value::as_str)
                    .ok_or("brak „block”")?;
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
        assert_eq!(b[0], json!({ "kind": "section", "title": "Powiadomienia" }));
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
