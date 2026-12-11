//! Okno dialogowe wtyczki protokołowej (API 3): akcja `dialog` i zdarzenie `dialog-reply`.
//!
//! Granica danych: wtyczka nie podaje HTML – tylko tekst, przyciski z listy stałych, pola
//! tekstowe i hasła, obrazek PNG/JPEG/GIF i tabelę. Rdzeń sprawdza i przycina wszystko tutaj,
//! a okno programu składa się z tych danych (tekst wstawiany jako tekst, nie HTML). Odpowiedź
//! z okna też jest obca (przychodzi przez polecenie programu) – przechodzi tylko przycisk
//! z tego okna i wartości jego pól, przycięte do limitu pola.

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use hejka_core::contact;
use hejka_core::media::{ImageKind, sniff};
use serde_json::{Map, Value, json};

/// Przyciski okna (stała lista – napisy daje program).
pub const BUTTONS: &[&str] = &["ok", "cancel", "yes", "no", "accept", "reject"];
/// Najwięcej przycisków, pól, kolumn i wierszy tabeli.
pub const MAX_BUTTONS: usize = 4;
pub const MAX_FIELDS: usize = 8;
pub const MAX_COLUMNS: usize = 8;
pub const MAX_ROWS: usize = 100;
/// Najdłuższy tytuł, treść, etykieta pola i komórka tabeli (znaki).
pub const MAX_TITLE: usize = 120;
pub const MAX_TEXT: usize = 2000;
pub const MAX_LABEL: usize = 80;
pub const MAX_CELL: usize = 200;
/// Najdłuższa nazwa pola (ASCII) i domyślny oraz największy limit wartości pola (znaki).
pub const MAX_FIELD_NAME: usize = 32;
pub const FIELD_DEFAULT: usize = 200;
pub const FIELD_MAX: usize = 1000;
/// Największy obrazek okna (bajty po dekodowaniu base64).
pub const MAX_IMAGE: usize = 64 * 1024;
/// Najdłuższy własny napis przycisku (znaki) i najwięcej możliwości pola wyboru.
pub const MAX_BUTTON_LABEL: usize = 30;
pub const MAX_OPTIONS: usize = 16;

/// Sprawdzone okno wtyczki: numer prośby, dane dla okna programu (`view`) i to, czego trzeba
/// do sprawdzenia odpowiedzi.
#[derive(Debug, Clone, PartialEq)]
pub struct Dialog {
    pub request: u32,
    /// Dane okna: `request`, `title`, `text`, `buttons`, `fields` (`name`, `label`, `kind` –
    /// `text`/`password`, `max`, `value`), `image` (`type`, `data` base64) albo `null`,
    /// `table` (`columns`, `rows`) albo `null`.
    pub view: Value,
    buttons: Vec<&'static str>,
    /// Pola: nazwa, limit, pole hasła.
    fields: Vec<(String, usize, bool)>,
    /// Pola wyboru: nazwa → możliwości (odpowiedź spoza listy – pierwsza możliwość).
    choices: Vec<(String, Vec<String>)>,
}

fn line(args: &Value, key: &str, max: usize) -> String {
    args.get(key)
        .and_then(Value::as_str)
        .map(|t| contact::clean_text(t, max))
        .unwrap_or_default()
}

/// Treść okna – wiele wierszy (bez innych znaków sterujących), do [`MAX_TEXT`] znaków.
fn body(args: &Value) -> String {
    args.get("text")
        .and_then(Value::as_str)
        .map(|t| {
            t.chars()
                .filter(|c| *c == '\n' || !c.is_control())
                .take(MAX_TEXT)
                .collect::<String>()
                .trim()
                .to_owned()
        })
        .unwrap_or_default()
}

fn valid_field_name(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= MAX_FIELD_NAME
        && n.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

/// Wartość pola: jeden wiersz, bez znaków sterujących, do `max` znaków.
fn field_value(v: &str, max: usize) -> String {
    v.chars().filter(|c| !c.is_control()).take(max).collect()
}

impl Dialog {
    /// Okno z argumentów akcji `dialog`; `Err` – powód odmowy (do dziennika wtyczki).
    pub fn parse(args: &Value) -> Result<Self, String> {
        let request = args
            .get("request")
            .and_then(Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
            .ok_or("brak „request”")?;
        let title = line(args, "title", MAX_TITLE);
        let text = body(args);

        let buttons: Vec<&'static str> = match args.get("buttons") {
            None | Some(Value::Null) => vec!["ok"],
            Some(Value::Array(list)) => {
                let mut out = Vec::new();
                for b in list {
                    let b = b.as_str().ok_or("„buttons”: lista nazw")?;
                    let known = BUTTONS.iter().find(|x| **x == b).ok_or_else(|| {
                        format!("nieznany przycisk „{}”", contact::clean_text(b, 20))
                    })?;
                    if !out.contains(known) {
                        out.push(*known);
                    }
                }
                if out.is_empty() || out.len() > MAX_BUTTONS {
                    return Err(format!("od 1 do {MAX_BUTTONS} przycisków"));
                }
                out
            }
            Some(_) => return Err("„buttons”: lista nazw".into()),
        };
        // Własne napisy przycisków (np. „Losuj ponownie”) – tylko dla przycisków tego okna.
        let mut labels = Map::new();
        match args.get("labels") {
            None | Some(Value::Null) => {}
            Some(Value::Object(m)) => {
                for (b, l) in m {
                    if !buttons.contains(&b.as_str()) {
                        return Err(format!(
                            "„labels”: przycisku „{}” nie ma w oknie",
                            contact::clean_text(b, 20)
                        ));
                    }
                    let l = l
                        .as_str()
                        .map(|l| contact::clean_text(l, MAX_BUTTON_LABEL))
                        .filter(|l| !l.is_empty())
                        .ok_or("„labels”: napisy – niepusty tekst")?;
                    labels.insert(b.clone(), Value::String(l));
                }
            }
            Some(_) => return Err("„labels”: obiekt { przycisk: napis }".into()),
        }

        let mut fields = Vec::new();
        let mut choices = Vec::new();
        let mut field_views = Vec::new();
        if let Some(list) = args.get("fields").filter(|f| !f.is_null()) {
            let list = list.as_array().ok_or("„fields”: lista pól")?;
            if list.len() > MAX_FIELDS {
                return Err(format!("najwięcej {MAX_FIELDS} pól"));
            }
            for f in list {
                let name = f
                    .get("name")
                    .and_then(Value::as_str)
                    .filter(|n| valid_field_name(n))
                    .ok_or("pole: zła „name” (litery, cyfry, _ i -, do 32 znaków)")?;
                if fields.iter().any(|(n, _, _)| n == name) {
                    return Err(format!("pole „{name}” powtórzone"));
                }
                let kind = match f.get("kind").and_then(Value::as_str) {
                    None | Some("text") => "text",
                    Some("password") => "password",
                    Some("choice") => "choice",
                    Some(_) => return Err("pole: „kind” – text, password albo choice".into()),
                };
                let options: Vec<String> = if kind == "choice" {
                    let list = f
                        .get("options")
                        .and_then(Value::as_array)
                        .ok_or("pole wyboru: brak „options”")?;
                    let opts: Vec<String> = list
                        .iter()
                        .map(|o| o.as_str().map(|o| contact::clean_text(o, MAX_LABEL)))
                        .collect::<Option<_>>()
                        .ok_or("„options”: lista napisów")?;
                    if opts.is_empty()
                        || opts.len() > MAX_OPTIONS
                        || opts.iter().any(String::is_empty)
                    {
                        return Err(format!("„options”: od 1 do {MAX_OPTIONS} niepustych"));
                    }
                    opts
                } else {
                    Vec::new()
                };
                let max = match f.get("max") {
                    None | Some(Value::Null) => FIELD_DEFAULT,
                    Some(v) => v
                        .as_u64()
                        .filter(|n| (1..=FIELD_MAX as u64).contains(n))
                        .ok_or_else(|| format!("pole: „max” od 1 do {FIELD_MAX}"))?
                        as usize,
                };
                // Hasło nie wraca do okna z wtyczki – pole hasła jest zawsze puste.
                let value = match kind {
                    "password" => String::new(),
                    "choice" => f
                        .get("value")
                        .and_then(Value::as_str)
                        .filter(|v| options.iter().any(|o| o == v))
                        .unwrap_or(&options[0])
                        .to_owned(),
                    _ => f
                        .get("value")
                        .and_then(Value::as_str)
                        .map(|v| field_value(v, max))
                        .unwrap_or_default(),
                };
                field_views.push(json!({
                    "name": name,
                    "label": line(f, "label", MAX_LABEL),
                    "kind": kind,
                    "max": max,
                    "value": value,
                    "options": options,
                }));
                if kind == "choice" {
                    choices.push((name.to_owned(), options));
                }
                fields.push((name.to_owned(), max, kind == "password"));
            }
        }

        let image = match args.get("image") {
            None | Some(Value::Null) => Value::Null,
            Some(Value::String(d)) => {
                if d.len() > MAX_IMAGE * 4 / 3 + 4 {
                    return Err(format!("obrazek większy niż {} KiB", MAX_IMAGE / 1024));
                }
                let data = B64.decode(d).map_err(|_| "zły „image” (base64)")?;
                let kind = sniff(&data)
                    .filter(|k| matches!(k, ImageKind::Png | ImageKind::Jpeg | ImageKind::Gif))
                    .filter(|_| data.len() <= MAX_IMAGE)
                    .ok_or("„image”: obrazek PNG, JPEG albo GIF do 64 KiB")?;
                json!({ "type": kind.mime(), "data": B64.encode(&data) })
            }
            Some(_) => return Err("zły „image”".into()),
        };

        let table = match args.get("table") {
            None | Some(Value::Null) => Value::Null,
            Some(t) => {
                let columns: Vec<String> = t
                    .get("columns")
                    .and_then(Value::as_array)
                    .ok_or("„table”: brak „columns”")?
                    .iter()
                    .map(|c| c.as_str().map(|c| contact::clean_text(c, MAX_LABEL)))
                    .collect::<Option<_>>()
                    .ok_or("„table.columns”: lista napisów")?;
                if columns.is_empty() || columns.len() > MAX_COLUMNS {
                    return Err(format!("tabela: od 1 do {MAX_COLUMNS} kolumn"));
                }
                let rows = t
                    .get("rows")
                    .and_then(Value::as_array)
                    .ok_or("„table”: brak „rows”")?;
                if rows.len() > MAX_ROWS {
                    return Err(format!("tabela: najwięcej {MAX_ROWS} wierszy"));
                }
                let mut out = Vec::with_capacity(rows.len());
                for r in rows {
                    let cells = r.as_array().ok_or("„table.rows”: wiersz to lista")?;
                    // Wiersz ma tyle komórek, ile kolumn: brakujące puste, nadmiarowe pominięte.
                    let row: Vec<String> = (0..columns.len())
                        .map(|i| match cells.get(i) {
                            Some(Value::String(s)) => contact::clean_text(s, MAX_CELL),
                            Some(Value::Number(n)) => n.to_string(),
                            _ => String::new(),
                        })
                        .collect();
                    out.push(row);
                }
                json!({ "columns": columns, "rows": out })
            }
        };

        if title.is_empty() && text.is_empty() && fields.is_empty() && table.is_null() {
            return Err("puste okno (bez „title”, „text”, „fields” i „table”)".into());
        }
        let view = json!({
            "request": request,
            "title": title,
            "text": text,
            "buttons": buttons,
            "labels": labels,
            "fields": field_views,
            "image": image,
            "table": table,
        });
        Ok(Self {
            request,
            view,
            buttons,
            fields,
            choices,
        })
    }

    /// Odpowiedź z okna (`request`, `button`, `values`) → dane zdarzenia `dialog-reply`.
    /// Zamknięcie okna to zawsze `cancel`; inny przycisk – tylko z tego okna.
    pub fn reply(&self, data: &Value) -> Result<Value, String> {
        if data.get("request").and_then(Value::as_u64) != Some(u64::from(self.request)) {
            return Err("odpowiedź na inne okno".into());
        }
        let button = data
            .get("button")
            .and_then(Value::as_str)
            .and_then(|b| {
                self.buttons
                    .iter()
                    .copied()
                    .chain(["cancel"])
                    .find(|x| *x == b)
            })
            .ok_or("przycisku nie ma w tym oknie")?;
        let given = data.get("values").and_then(Value::as_object);
        let mut values = Map::new();
        for (name, max, _) in &self.fields {
            let v = given
                .and_then(|g| g.get(name))
                .and_then(Value::as_str)
                .map(|v| field_value(v, *max))
                .unwrap_or_default();
            let v = match self.choices.iter().find(|(n, _)| n == name) {
                Some((_, opts)) if !opts.contains(&v) => opts[0].clone(),
                _ => v,
            };
            values.insert(name.clone(), Value::String(v));
        }
        Ok(json!({ "request": self.request, "button": button, "values": values }))
    }

    /// Niepuste wartości pól hasła z odpowiedzi [`Dialog::reply`] potwierdzonej przyciskiem
    /// `ok`, `yes` albo `accept` – hasła wpisane i zatwierdzone przez użytkownika (dla
    /// `account-password`).
    pub fn typed_passwords(&self, reply: &Value) -> Vec<String> {
        if !matches!(reply["button"].as_str(), Some("ok" | "yes" | "accept")) {
            return Vec::new();
        }
        self.fields
            .iter()
            .filter(|(_, _, password)| *password)
            .filter_map(|(name, _, _)| reply["values"][name].as_str())
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIF: &[u8] = b"GIF89a\x01\0\x01\0\0\0\0;";

    #[test]
    fn dialog_is_checked_and_trimmed() {
        let d = Dialog::parse(&json!({
            "request": 7,
            "title": "Aktywne\nsesje",
            "text": "Wiersz 1\nWiersz 2\u{7}",
            "buttons": ["reject", "ok", "ok"],
            "fields": [
                { "name": "kod", "label": "Kod z obrazka", "max": 6, "value": "abcdefgh" },
                { "name": "haslo", "kind": "password", "value": "nie-wraca" }
            ],
            "image": B64.encode(GIF),
            "table": { "columns": ["Adres", "Program"], "rows": [["1.2.3.4", "GG", "nadmiar"], [5]] }
        }))
        .unwrap();
        assert_eq!(d.view["title"], "Aktywne sesje");
        assert_eq!(d.view["text"], "Wiersz 1\nWiersz 2");
        assert_eq!(d.view["buttons"], json!(["reject", "ok"]));
        assert_eq!(d.view["fields"][0]["value"], "abcdef");
        assert_eq!(d.view["fields"][1]["value"], "");
        assert_eq!(d.view["image"]["type"], "image/gif");
        assert_eq!(
            d.view["table"]["rows"],
            json!([["1.2.3.4", "GG"], ["5", ""]])
        );
    }

    #[test]
    fn bad_dialogs_are_refused() {
        let bad = [
            json!({ "title": "x" }),
            json!({ "request": 1 }),
            json!({ "request": 1, "title": "x", "buttons": ["usun"] }),
            json!({ "request": 1, "title": "x", "buttons": [] }),
            json!({ "request": 1, "title": "x", "buttons": ["ok", "cancel", "yes", "no", "accept"] }),
            json!({ "request": 1, "fields": [{ "name": "a b" }] }),
            json!({ "request": 1, "fields": [{ "name": "a" }, { "name": "a" }] }),
            json!({ "request": 1, "fields": [{ "name": "a", "kind": "html" }] }),
            json!({ "request": 1, "fields": [{ "name": "a", "max": 5000 }] }),
            json!({ "request": 1, "fields": (0..9).map(|i| json!({ "name": format!("p{i}") })).collect::<Vec<_>>() }),
            json!({ "request": 1, "title": "x", "image": B64.encode(b"<svg/>") }),
            json!({ "request": 1, "title": "x", "image": B64.encode(vec![b'G'; MAX_IMAGE + 1]) }),
            json!({ "request": 1, "table": { "columns": [], "rows": [] } }),
            json!({ "request": 1, "table": { "columns": ["a"], "rows": vec![json!(["x"]); MAX_ROWS + 1] } }),
        ];
        for args in bad {
            assert!(Dialog::parse(&args).is_err(), "{args}");
        }
    }

    #[test]
    fn labels_and_choices() {
        let d = Dialog::parse(&json!({
            "request": 5, "title": "Losuj", "buttons": ["ok", "cancel"],
            "labels": { "ok": "Losuj\nponownie" },
            "fields": [{ "name": "plec", "kind": "choice", "options": ["Wszyscy", "Kobiety"],
                         "value": "Inne" }]
        }))
        .unwrap();
        assert_eq!(d.view["labels"], json!({ "ok": "Losuj ponownie" }));
        assert_eq!(d.view["fields"][0]["value"], "Wszyscy");
        assert_eq!(
            d.view["fields"][0]["options"],
            json!(["Wszyscy", "Kobiety"])
        );
        let r = |v: &str| {
            d.reply(&json!({ "request": 5, "button": "ok", "values": { "plec": v } }))
                .unwrap()["values"]["plec"]
                .clone()
        };
        assert_eq!(r("Kobiety"), "Kobiety");
        assert_eq!(r("Mężczyźni"), "Wszyscy");
        for bad in [
            json!({ "request": 1, "title": "x", "labels": { "yes": "Tak!" } }),
            json!({ "request": 1, "title": "x", "labels": { "ok": "" } }),
            json!({ "request": 1, "title": "x", "labels": ["ok"] }),
            json!({ "request": 1, "fields": [{ "name": "a", "kind": "choice" }] }),
            json!({ "request": 1, "fields": [{ "name": "a", "kind": "choice", "options": [] }] }),
            json!({ "request": 1, "fields": [{ "name": "a", "kind": "choice", "options": [1] }] }),
        ] {
            assert!(Dialog::parse(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn replies_only_for_this_dialog() {
        let d = Dialog::parse(&json!({
            "request": 3, "title": "Hasło", "buttons": ["ok"],
            "fields": [{ "name": "nowe", "kind": "password", "max": 4 }]
        }))
        .unwrap();
        assert_eq!(
            d.reply(&json!({ "request": 3, "button": "ok", "values": { "nowe": "12345\n", "obce": "x" } }))
                .unwrap(),
            json!({ "request": 3, "button": "ok", "values": { "nowe": "1234" } })
        );
        // Zamknięcie okna – zawsze „cancel”, także bez takiego przycisku; puste pola.
        assert_eq!(
            d.reply(&json!({ "request": 3, "button": "cancel" }))
                .unwrap()["values"],
            json!({ "nowe": "" })
        );
        let r = d
            .reply(&json!({ "request": 3, "button": "ok", "values": { "nowe": "abcd" } }))
            .unwrap();
        assert_eq!(d.typed_passwords(&r), ["abcd"]);
        let r = d
            .reply(&json!({ "request": 3, "button": "cancel", "values": { "nowe": "abcd" } }))
            .unwrap();
        assert!(d.typed_passwords(&r).is_empty());
        assert!(d.reply(&json!({ "request": 4, "button": "ok" })).is_err());
        assert!(d.reply(&json!({ "request": 3, "button": "yes" })).is_err());
    }
}
