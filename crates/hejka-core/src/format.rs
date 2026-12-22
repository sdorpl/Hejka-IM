//! Formatowanie wiadomości sieci wtyczek (API 3, funkcja `formatting`, od programu 0.9.8):
//! zakresy stylów nad zwykłym tekstem – pogrubienie, kursywa, podkreślenie, przekreślenie, kolor.
//!
//! Pozycje liczone w znakach (Unicode) treści, `start` włącznie, `end` wyłącznie. Wtyczka podaje
//! zakresy w akcjach wiadomości (`styles`), program – w zdarzeniach wysyłania. Pole pisania nie
//! ma edytora z formatowaniem: użytkownik pisze znaczniki ([`from_markup`]) – skróty klawiszowe
//! okna je wstawiają – a program zamienia je na zakresy przed wysłaniem do sieci z `formatting`.

use crate::tr;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Najwięcej zakresów stylów jednej wiadomości.
pub const MAX_SPANS: usize = 256;

/// Zakres stylu w treści wiadomości.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub start: u32,
    pub end: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub underline: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub strike: bool,
    /// Kolor `#rrggbb` (małe litery); `None` – kolor wiersza.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

impl Span {
    fn plain(&self) -> bool {
        !(self.bold || self.italic || self.underline || self.strike || self.color.is_some())
    }
}

/// Kolor `#rrggbb` (bez przezroczystości) – zwraca zapis małymi literami.
pub fn valid_color(c: &str) -> Option<String> {
    let hex = c.strip_prefix('#')?;
    (hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| format!("#{}", hex.to_ascii_lowercase()))
}

/// Zakresy z pola `styles` wtyczki dla treści `text` (już oczyszczonej przez program). Brak pola
/// albo `null` – bez stylów. Błąd – zła budowa; zakresy wychodzące poza treść są przycinane
/// (program mógł skrócić treść), puste i bez stylu – pomijane.
pub fn from_json(v: Option<&Value>, text: &str) -> Result<Vec<Span>, String> {
    let list = match v {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(a)) => a,
        Some(_) => return Err(tr!("„styles” – lista zakresów")),
    };
    if list.len() > MAX_SPANS {
        return Err(tr!("„styles” – najwyżej {max} zakresów", max = MAX_SPANS));
    }
    let len = u32::try_from(text.chars().count()).unwrap_or(u32::MAX);
    let mut out = Vec::with_capacity(list.len());
    for item in list {
        let o = item
            .as_object()
            .ok_or_else(|| tr!("zakres stylu – obiekt"))?;
        let num = |k: &str| {
            o.get(k)
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .ok_or(tr!("zakres stylu: „{key}” – liczba znaków", key = k))
        };
        let (start, end) = (num("start")?, num("end")?);
        if start >= end {
            return Err(tr!("zakres stylu: „start” < „end”"));
        }
        let flag = |k: &str| match o.get(k) {
            None | Some(Value::Null) => Ok(false),
            Some(Value::Bool(b)) => Ok(*b),
            Some(_) => Err(tr!("zakres stylu: „{key}” – true albo false", key = k)),
        };
        let color = match o.get("color") {
            None | Some(Value::Null) => None,
            Some(Value::String(c)) => {
                Some(valid_color(c).ok_or_else(|| tr!("zakres stylu: „color” – #rrggbb"))?)
            }
            Some(_) => return Err(tr!("zakres stylu: „color” – #rrggbb")),
        };
        let span = Span {
            start,
            end: end.min(len),
            bold: flag("bold")?,
            italic: flag("italic")?,
            underline: flag("underline")?,
            strike: flag("strike")?,
            color,
        };
        if span.start < span.end && !span.plain() {
            out.push(span);
        }
    }
    Ok(out)
}

/// Zakresy jako wartość pola `styles` zdarzenia dla wtyczki.
pub fn to_json(spans: &[Span]) -> Value {
    serde_json::to_value(spans).unwrap_or(Value::Null)
}

/// Znacznik stylu w polu pisania: `**` pogrubienie, `__` podkreślenie, `~~` przekreślenie,
/// `_` kursywa, `{#rrggbb}` … `{/}` kolor.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    Bold,
    Underline,
    Strike,
    Italic,
    Color,
}

/// Treść z pola pisania ze znacznikami → zwykły tekst i zakresy stylów. Znacznik otwiera tuż
/// przed tekstem (nie po literze), zamyka tuż po nim (nie przed literą); znacznik bez pary zostaje
/// w tekście (np. `snake_case`, `2 ** 3`). Bez znaczników – tekst bez zmian.
pub fn from_markup(text: &str) -> (String, Vec<Span>) {
    let chars: Vec<char> = text.chars().collect();
    let word = |i: Option<usize>| {
        i.and_then(|i| chars.get(i))
            .is_some_and(|c| c.is_alphanumeric())
    };
    let space = |i: Option<usize>| {
        i.and_then(|i| chars.get(i))
            .is_none_or(|c| c.is_whitespace())
    };
    // Znaczniki: (pozycja w `chars`, długość, rodzaj, kolor otwierający, może otworzyć, zamknąć).
    let mut tokens: Vec<(usize, usize, Mark, Option<String>, bool, bool)> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let two = |a: char| chars[i] == a && chars.get(i + 1) == Some(&a);
        let tok = if two('*') {
            Some((2, Mark::Bold, None))
        } else if two('_') {
            Some((2, Mark::Underline, None))
        } else if two('~') {
            Some((2, Mark::Strike, None))
        } else if chars[i] == '_' {
            Some((1, Mark::Italic, None))
        } else if chars[i..].starts_with(&['{', '/', '}']) {
            Some((3, Mark::Color, None))
        } else if chars[i] == '{' && chars.get(i + 8) == Some(&'}') {
            let c: String = chars[i + 1..i + 8].iter().collect();
            valid_color(&c).map(|c| (9, Mark::Color, Some(c)))
        } else {
            None
        };
        match tok {
            Some((n, m, c)) => {
                let (before, after) = (i.checked_sub(1), Some(i + n));
                let (open, close) = if m == Mark::Color {
                    (c.is_some(), c.is_none())
                } else {
                    (
                        !word(before) && !space(after),
                        !word(after) && !space(before),
                    )
                };
                tokens.push((i, n, m, c, open, close));
                i += n;
            }
            None => i += 1,
        }
    }
    // Pary: każdy rodzaj osobno, zamknięcie łączy się z ostatnim otwarciem tego rodzaju.
    let mut used = vec![false; tokens.len()];
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    let mut open: [Option<usize>; 5] = [None; 5];
    for (k, t) in tokens.iter().enumerate() {
        let slot = t.2 as usize;
        if t.5
            && let Some(o) = open[slot].take()
        {
            pairs.push((o, k));
            used[o] = true;
            used[k] = true;
        } else if t.4 {
            open[slot] = Some(k);
        }
    }
    if pairs.is_empty() {
        return (text.to_owned(), Vec::new());
    }
    // Tekst bez użytych znaczników i mapa pozycji `chars` → pozycja w tekście.
    let mut skip = vec![false; chars.len()];
    for (k, t) in tokens.iter().enumerate() {
        if used[k] {
            skip[t.0..t.0 + t.1].iter_mut().for_each(|s| *s = true);
        }
    }
    let mut plain = String::with_capacity(text.len());
    let mut pos = vec![0u32; chars.len() + 1];
    let mut n = 0u32;
    for (ci, ch) in chars.iter().enumerate() {
        pos[ci] = n;
        if !skip[ci] {
            plain.push(*ch);
            n += 1;
        }
    }
    pos[chars.len()] = n;
    let mut spans: Vec<Span> = pairs
        .into_iter()
        .filter_map(|(o, c)| {
            let (op, ol, m, color, ..) = &tokens[o];
            let (start, end) = (pos[op + ol], pos[tokens[c].0]);
            (start < end).then(|| Span {
                start,
                end,
                bold: *m == Mark::Bold,
                italic: *m == Mark::Italic,
                underline: *m == Mark::Underline,
                strike: *m == Mark::Strike,
                color: color.clone(),
            })
        })
        .collect();
    spans.sort_by_key(|s| (s.start, s.end));
    (plain, spans)
}

/// Zakresy jako znaczniki pola pisania (poprawka własnej wiadomości) – odwrotność [`from_markup`]
/// dla zakresów zagnieżdżonych albo rozłącznych.
pub fn to_markup(text: &str, spans: &[Span]) -> String {
    let marks = |s: &Span| -> (String, String) {
        let mut o = String::new();
        let mut c = String::new();
        if let Some(col) = &s.color {
            o.push_str(&format!("{{{col}}}"));
            c.push_str("{/}");
        }
        for (on, m) in [
            (s.bold, "**"),
            (s.italic, "_"),
            (s.underline, "__"),
            (s.strike, "~~"),
        ] {
            if on {
                o.push_str(m);
                c.insert_str(0, m);
            }
        }
        (o, c)
    };
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() + 8 * spans.len());
    for i in 0..=chars.len() {
        let i32 = i as u32;
        // Zamknięcia: najpierw zakresy otwarte później (wewnętrzne).
        for s in spans.iter().rev().filter(|s| s.end == i32) {
            out.push_str(&marks(s).1);
        }
        for s in spans.iter().filter(|s| s.start == i32) {
            out.push_str(&marks(s).0);
        }
        if let Some(ch) = chars.get(i) {
            out.push(*ch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn markup_to_spans_and_back() {
        let (plain, spans) = from_markup("**Ala** ma _kota_ i {#FF0000}psa{/}, snake_case");
        assert_eq!(plain, "Ala ma kota i psa, snake_case");
        assert_eq!(spans.len(), 3);
        assert!(spans[0].bold && spans[0].start == 0 && spans[0].end == 3);
        assert!(spans[1].italic && spans[1].start == 7 && spans[1].end == 11);
        assert_eq!(spans[2].color.as_deref(), Some("#ff0000"));
        assert_eq!((spans[2].start, spans[2].end), (14, 17));
        assert_eq!(from_markup("2 ** 3 i a_b").1, Vec::new());
        assert_eq!(
            to_markup(&plain, &spans),
            "**Ala** ma _kota_ i {#ff0000}psa{/}, snake_case"
        );
    }

    #[test]
    fn styles_from_plugin_are_checked() {
        let ok = from_json(
            Some(&json!([{ "start": 0, "end": 99, "bold": true }, { "start": 1, "end": 2 }])),
            "abc",
        )
        .unwrap();
        assert_eq!(ok.len(), 1);
        assert_eq!(ok[0].end, 3);
        for bad in [
            json!({}),
            json!([{ "start": 2, "end": 1, "bold": true }]),
            json!([{ "start": 0, "end": 1, "color": "red" }]),
            json!([{ "start": 0, "end": 1, "bold": "tak" }]),
            json!([{ "start": -1, "end": 1 }]),
        ] {
            assert!(from_json(Some(&bad), "abc").is_err(), "{bad}");
        }
        let many: Vec<Value> = (0..=MAX_SPANS)
            .map(|_| json!({ "start": 0, "end": 1, "bold": true }))
            .collect();
        assert!(from_json(Some(&Value::Array(many)), "abc").is_err());
    }
}
