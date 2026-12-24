//! Formatowanie wiadomości sieci wtyczek (API 3, funkcja `formatting`, od programu 0.9.8):
//! zakresy stylów nad zwykłym tekstem – pogrubienie, kursywa, podkreślenie, przekreślenie, kolor;
//! od 0.9.24 także kod, spoiler, odnośnik z napisem i akapity (cytat, nagłówek, blok kodu).
//!
//! Pozycje liczone w znakach (Unicode) treści, `start` włącznie, `end` wyłącznie. Wtyczka podaje
//! zakresy w akcjach wiadomości (`styles`), program – w zdarzeniach wysyłania. Pole pisania nie
//! ma edytora z formatowaniem: użytkownik pisze znaczniki ([`from_markup`]) – skróty klawiszowe
//! okna je wstawiają – a program zamienia je na zakresy przed wysłaniem do sieci z `formatting`.

mod styling;
pub use styling::from_styling;

use crate::tr;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Najwięcej zakresów stylów jednej wiadomości.
pub const MAX_SPANS: usize = 256;
/// Pola zakresów dodane w 0.9.24 (`room` – od 0.9.27) – zdarzenie `start` podaje je wtyczce (`host.styles`); starszy
/// program takie zakresy po cichu pomija.
pub const MORE_STYLES: [&str; 5] = ["code", "spoiler", "link", "block", "room"];
/// Najdłuższy adres odnośnika z napisem (`link`).
pub const MAX_LINK: usize = 2048;

/// Rodzaj całego fragmentu (`block`, od 0.9.24): osobny akapit w oknie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Block {
    /// Blok kodu – pismo o stałej szerokości, bez emotikonów i odnośników.
    Code,
    Quote,
    H1,
    H2,
    H3,
    /// Drobny dopisek.
    Small,
}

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
    /// Kod w wierszu (od 0.9.24) – jak [`Block::Code`], bez osobnego akapitu.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub code: bool,
    /// Treść zakryta do kliknięcia (od 0.9.24).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub spoiler: bool,
    /// Adres http(s) odnośnika, którego napisem jest zakres (od 0.9.24).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// Konferencja tej samej sieci, do której prowadzi zakres (od 0.9.27) – jej identyfikator jak
    /// w `room-joined`; opcjonalnie wiadomość w niej i czas tej wiadomości.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<i64>,
    /// Osobny akapit (od 0.9.24).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block: Option<Block>,
    /// Znak formatujący, który zostaje w treści ([`from_styling`], XMPP) – okno go przygasza. Wtyczki
    /// nie podają go ani nie dostają.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mark: bool,
}

impl Span {
    fn plain(&self) -> bool {
        !(self.bold
            || self.italic
            || self.underline
            || self.strike
            || self.color.is_some()
            || self.code
            || self.spoiler
            || self.link.is_some()
            || self.room.is_some()
            || self.block.is_some()
            || self.mark)
    }
}

/// Adres odnośnika z napisem: http(s) z hostem, bez odstępów i znaków sterujących.
pub fn valid_link(url: &str) -> bool {
    let host = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"));
    host.is_some_and(|h| !h.is_empty() && !h.starts_with('/'))
        && url.len() <= MAX_LINK
        && !url
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"'))
}

/// Identyfikator konferencji albo wiadomości sieci wtyczki w zakresie `room`.
fn valid_target(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// Zakresy prowadzące do konferencji (`room`) przeliczone na treść z [`with_links`] – archiwum
/// trzyma je obok tekstu, żeby wzmianka konferencji działała także w dawnych wierszach.
pub fn room_links(text: &str, spans: &[Span]) -> Vec<Span> {
    let at = |p: u32| {
        let head: String = text.chars().take(p as usize).collect();
        // Adresy dopisane przed `p`: odnośniki kończące się wcześniej (na końcu – także w `p`).
        let before: Vec<Span> = spans
            .iter()
            .filter(|s| s.link.is_some() && s.end <= p)
            .cloned()
            .collect();
        with_links(&head, &before).chars().count()
    };
    spans
        .iter()
        .filter(|s| s.room.is_some())
        .filter_map(|s| {
            let start = u32::try_from(at(s.start)).ok()?;
            Some(Span {
                start,
                end: start + (s.end - s.start),
                room: s.room.clone(),
                message: s.message.clone(),
                time: s.time,
                ..Span::default()
            })
        })
        .collect()
}

/// Treść z adresami odnośników obok napisów („napis (adres)”) – dla miejsc bez stylów (archiwum).
pub fn with_links(text: &str, spans: &[Span]) -> String {
    let mut links: Vec<(usize, &str)> = spans
        .iter()
        .filter_map(|s| s.link.as_deref().map(|l| (s, l)))
        .filter(|(s, l)| {
            let label: String = text
                .chars()
                .skip(s.start as usize)
                .take((s.end - s.start) as usize)
                .collect();
            label.trim() != *l
        })
        .map(|(s, l)| (s.end as usize, l))
        .collect();
    if links.is_empty() {
        return text.to_owned();
    }
    links.sort_by_key(|l| l.0);
    let mut out =
        String::with_capacity(text.len() + links.iter().map(|l| l.1.len() + 3).sum::<usize>());
    let mut links = links.into_iter().peekable();
    let end = text.chars().count();
    for (i, ch) in text.chars().map(Some).chain([None]).enumerate() {
        while let Some((_, l)) = links.next_if(|l| l.0.min(end) == i) {
            out.push_str(&format!(" ({l})"));
        }
        out.extend(ch);
    }
    out
}

/// Treść dla miejsc bez stylów, które widać bez kliknięcia (powiadomienia, cytaty, lista ostatnich):
/// spoilery zakryte, znaczniki obrazków, nagrań i emoji zamienione na napisy
/// ([`crate::recent::image_marks_as_text`]).
pub fn hidden(text: &str, spans: &[Span]) -> String {
    if !spans.iter().any(|s| s.spoiler) {
        return crate::recent::image_marks_as_text(text);
    }
    let covered: String = text
        .chars()
        .enumerate()
        .map(|(i, c)| {
            let i = u32::try_from(i).unwrap_or(u32::MAX);
            let cover = spans.iter().any(|s| s.spoiler && s.start <= i && i < s.end);
            if cover && !c.is_whitespace() {
                '▒'
            } else {
                c
            }
        })
        .collect();
    crate::recent::image_marks_as_text(&covered)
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
        let link = match o.get("link") {
            None | Some(Value::Null) => None,
            Some(Value::String(l)) if valid_link(l) => Some(l.clone()),
            Some(_) => return Err(tr!("zakres stylu: „link” – adres http(s)")),
        };
        let id = |k: &str| match o.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(r)) if valid_target(r) => Ok(Some(r.clone())),
            Some(_) => Err(tr!("zakres stylu: „{key}” – zły identyfikator", key = k)),
        };
        let (room, message) = (id("room")?, id("message")?);
        let time = match o.get("time") {
            None | Some(Value::Null) => None,
            Some(t) => Some(
                t.as_i64()
                    .filter(|t| *t >= 0)
                    .ok_or_else(|| tr!("zakres stylu: „time” – sekundy od 1970 r."))?,
            ),
        };
        if room.is_none() && (message.is_some() || time.is_some()) {
            return Err(tr!("zakres stylu: „message” i „time” tylko z „room”"));
        }
        let block =
            match o.get("block") {
                None | Some(Value::Null) => None,
                Some(b) => Some(serde_json::from_value(b.clone()).map_err(|_| {
                    tr!("zakres stylu: „block” – code, quote, h1, h2, h3 albo small")
                })?),
            };
        let span = Span {
            start,
            end: end.min(len),
            bold: flag("bold")?,
            italic: flag("italic")?,
            underline: flag("underline")?,
            strike: flag("strike")?,
            color,
            code: flag("code")?,
            spoiler: flag("spoiler")?,
            link,
            room,
            message,
            time,
            block,
            mark: false,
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
                ..Span::default()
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
    fn spoilers_hidden_in_previews() {
        let s = |start, end| Span {
            start,
            end,
            spoiler: true,
            ..Span::default()
        };
        assert_eq!(hidden("żaba to on i ona", &[s(8, 12)]), "żaba to ▒▒ ▒ ona");
        assert_eq!(hidden("abc", &[]), "abc");
        let mark = "{media:16700108f5df2fcc2b77e748b2f7fe03aa11bb22.jpg}";
        assert_eq!(hidden(mark, &[]), "[obrazek]");
        assert_eq!(hidden("{media:kot.jpg}", &[]), "{media:kot.jpg}");
    }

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
    fn room_targets() {
        let v = serde_json::json!([
            { "start": 0, "end": 3, "link": "https://a.pl" },
            { "start": 4, "end": 9, "room": "k-1", "message": "m.7", "time": 5 }
        ]);
        let s = from_json(Some(&v), "tam #ogól").unwrap();
        assert_eq!(s[1].room.as_deref(), Some("k-1"));
        assert_eq!((s[1].message.as_deref(), s[1].time), (Some("m.7"), Some(5)));
        // Archiwum: pozycja za dopisanym adresem, sam cel.
        let text = with_links("tam #ogól", &s);
        assert_eq!(text, "tam (https://a.pl) #ogól");
        let r = room_links("tam #ogól", &s);
        let shown: String = text
            .chars()
            .skip(r[0].start as usize)
            .take((r[0].end - r[0].start) as usize)
            .collect();
        assert_eq!((r.len(), shown.as_str()), (1, "#ogól"));
        for bad in [
            serde_json::json!({ "room": "" }),
            serde_json::json!({ "room": "a b" }),
            serde_json::json!({ "room": "x@y" }),
            serde_json::json!({ "room": 7 }),
            serde_json::json!({ "room": "x".repeat(65) }),
            serde_json::json!({ "message": "m1" }),
            serde_json::json!({ "room": "k", "message": "a/b" }),
            serde_json::json!({ "room": "k", "time": -1 }),
        ] {
            let mut one = bad.clone();
            one["start"] = 0.into();
            one["end"] = 1.into();
            assert!(
                from_json(Some(&serde_json::json!([one])), "abc").is_err(),
                "{bad}"
            );
        }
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

    #[test]
    fn code_links_blocks_from_plugin() {
        let v = json!([
            { "start": 0, "end": 5, "link": "https://example.org/a_b" },
            { "start": 6, "end": 9, "code": true, "spoiler": true },
            { "start": 0, "end": 9, "block": "quote" },
            { "start": 0, "end": 3, "nieznane": true }
        ]);
        let s = from_json(Some(&v), "strona kod").unwrap();
        assert_eq!(s.len(), 3);
        assert_eq!(s[0].link.as_deref(), Some("https://example.org/a_b"));
        assert!(s[1].code && s[1].spoiler);
        assert_eq!(s[2].block, Some(Block::Quote));
        assert_eq!(
            to_json(&s)[2],
            json!({ "start": 0, "end": 9, "block": "quote" })
        );
        assert_eq!(from_json(Some(&to_json(&s)), "strona kod").unwrap(), s);
        for bad in [
            json!([{ "start": 0, "end": 3, "link": "javascript:alert(1)" }]),
            json!([{ "start": 0, "end": 3, "link": "https://a b" }]),
            json!([{ "start": 0, "end": 3, "link": "https://" }]),
            json!([{ "start": 0, "end": 3, "link": format!("https://a/{}", "x".repeat(MAX_LINK)) }]),
            json!([{ "start": 0, "end": 3, "block": "h9" }]),
            json!([{ "start": 0, "end": 3, "code": "tak" }]),
        ] {
            assert!(from_json(Some(&bad), "abc").is_err(), "{bad}");
        }
    }

    #[test]
    fn links_spelled_out_for_plain_text() {
        let link = |start, end, l: &str| Span {
            start,
            end,
            link: Some(l.into()),
            ..Span::default()
        };
        assert_eq!(
            with_links("żółta strona, dalej", &[link(0, 12, "https://a.pl")]),
            "żółta strona (https://a.pl), dalej"
        );
        // Napis równy adresowi i brak odnośników – bez zmian; odnośnik na końcu.
        assert_eq!(
            with_links("https://a.pl", &[link(0, 12, "https://a.pl")]),
            "https://a.pl"
        );
        assert_eq!(
            with_links("tu", &[link(0, 2, "https://a.pl")]),
            "tu (https://a.pl)"
        );
    }
}
