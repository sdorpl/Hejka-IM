//! Arkusz okien wtyczki (od 0.9.20): `ui/default.css` z paczki wtyczki albo arkusz skórki dla jej okien
//! (`plugins.<wtyczka>.sheet`). Arkusz jest obcy – po sprawdzeniu adresów (`skin::process_css`) czyta go
//! tokenizer `cssparser`, a program dokłada każdemu selektorowi zasięg `[data-hk-plugin="<wtyczka>"]`:
//! arkusz nie sięga poza okna tej wtyczki. Kształt autora: części `[data-hk-part="<wtyczka>.<nazwa>"]`, stany
//! `[data-hk-state~="…"]`, widok `[data-hk-view="…"]` i klasy szablonów `px-…` / `sk-…`.
//!
//! Animacje: czas do [`MAX_TIME`] s, bez końca (`infinite`) tylko w selektorze z `[data-hk-busy]`; nazwy
//! `@keyframes` w przestrzeni wtyczki (`<wtyczka>-…`), bo są wspólne dla całego okna.

use hejka_core::tr;
use std::collections::BTreeSet;

use cssparser::{ParseError, Parser, ParserInput, Token};

/// Najdłuższa pojedyncza animacja (s) i najwięcej jej powtórzeń.
pub const MAX_TIME: f32 = 10.0;
pub const MAX_COUNT: f32 = 20.0;
/// Najgłębsze zagnieżdżenie `@media` / `@supports` i nawiasów.
const MAX_DEPTH: usize = 16;

/// Czyj arkusz: wtyczki (wszystko spoza kontraktu – błąd, nie może wygrać ze skórką) albo skórki.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Author {
    Plugin,
    Skin,
}

/// Sprawdzony arkusz z zasięgiem okien wtyczki.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sheet {
    pub css: String,
    /// Części i stany użyte w selektorach (krótkie nazwy).
    pub parts: BTreeSet<String>,
    pub states: BTreeSet<String>,
    /// Selektory i nazwy spoza postaci kontraktu – skórka dostaje o nich ostrzeżenie.
    pub outside: BTreeSet<String>,
}

type E<'i> = ParseError<'i, String>;

/// Sprawdza arkusz `css` (bez komentarzy, adresy już zamienione na `data:`) okien wtyczki `plugin`.
pub fn check(css: &str, plugin: &str, author: Author) -> Result<Sheet, String> {
    let mut input = ParserInput::new(css);
    let mut p = Parser::new(&mut input);
    let mut c = Checker {
        plugin,
        author,
        sheet: Sheet::default(),
    };
    let mut out = String::with_capacity(css.len() + css.len() / 4);
    c.rules(&mut p, &mut out, 0).map_err(|e| {
        let line = e.location.line + 1;
        match e.kind {
            cssparser::ParseErrorKind::Custom(m) => {
                tr!("wiersz {line}: {error}", line = line, error = m)
            }
            cssparser::ParseErrorKind::Basic(_) => {
                tr!("wiersz {line}: niepoprawny arkusz", line = line)
            }
        }
    })?;
    c.sheet.css = out;
    Ok(c.sheet)
}

/// Zasięg selektora. Skórka ma wagę identyfikatora (`:is(…, #hk)`), więc zawsze wygrywa z arkuszem
/// wtyczki, w którym identyfikatory i `!important` są zabronione.
fn scope(plugin: &str, author: Author) -> String {
    match author {
        Author::Plugin => format!("[data-hk-plugin=\"{plugin}\"]"),
        Author::Skin => format!(":is([data-hk-plugin=\"{plugin}\"],#hk)"),
    }
}

/// Reguła ze zmiennymi `--px-<wtyczka>-…` na oknie wtyczki.
pub fn variables(plugin: &str, author: Author, values: &[(String, String)]) -> String {
    if values.is_empty() {
        return String::new();
    }
    let mut out = scope(plugin, author);
    out.push('{');
    for (name, value) in values {
        out.push_str(&hejka_core::plugin_ui::var_name(plugin, name));
        out.push(':');
        out.push_str(value);
        out.push(';');
    }
    out.push_str("}\n");
    out
}

struct Checker<'a> {
    plugin: &'a str,
    author: Author,
    sheet: Sheet,
}

/// Co jest w selektorze.
#[derive(Default)]
struct Found {
    /// Część, widok albo klasa szablonu – bez nich selektor trafia w elementy spoza kontraktu.
    target: bool,
    busy: bool,
}

const PSEUDO: &[&str] = &[
    "hover",
    "focus",
    "focus-visible",
    "focus-within",
    "active",
    "disabled",
    "enabled",
    "checked",
    "empty",
    "first-child",
    "last-child",
    "only-child",
    "first-of-type",
    "last-of-type",
    "only-of-type",
    "before",
    "after",
    "placeholder",
    "marker",
];
const PSEUDO_FN: &[&str] = &["not", "is", "where", "has"];
const NTH: &[&str] = &[
    "nth-child",
    "nth-last-child",
    "nth-of-type",
    "nth-last-of-type",
];
/// Funkcje wartości, które wczytują adres albo kod.
const FORBIDDEN_FN: &[&str] = &[
    "image-set",
    "-webkit-image-set",
    "image",
    "src",
    "expression",
    "element",
    "paint",
];

impl Checker<'_> {
    fn rules<'i>(
        &mut self,
        p: &mut Parser<'i, '_>,
        out: &mut String,
        depth: usize,
    ) -> Result<(), E<'i>> {
        if depth > MAX_DEPTH {
            return Err(p.new_custom_error(tr!("za głębokie zagnieżdżenie")));
        }
        loop {
            let start = p.position();
            let first = match p.next_including_whitespace() {
                Err(_) => return Ok(()),
                Ok(Token::WhiteSpace(_)) => continue,
                Ok(t) => t.clone(),
            };
            let at = match &first {
                Token::AtKeyword(name) => Some(name.to_ascii_lowercase()),
                _ => None,
            };
            // Warunek albo selektor do `{`; zagnieżdżone nawiasy przechodzą w całości.
            let mut token = first;
            let mut end = start;
            while token != Token::CurlyBracketBlock {
                match &token {
                    Token::ParenthesisBlock | Token::SquareBracketBlock | Token::Function(_) => {
                        let open = token.clone();
                        nested(p, &open, |q| tokens(q, depth + 1, &mut |_, _| Ok(())))?;
                    }
                    Token::Semicolon
                    | Token::CloseCurlyBracket
                    | Token::BadString(_)
                    | Token::BadUrl(_) => {
                        let what = at.as_deref().map_or(tr!("reguła bez „{”"), |a| {
                            tr!("niedozwolone @{name}", name = a)
                        });
                        return Err(p.new_custom_error(what));
                    }
                    _ => {}
                }
                end = p.position();
                token = match p.next_including_whitespace() {
                    Ok(t) => t.clone(),
                    Err(_) => return Err(p.new_custom_error(tr!("reguła bez „{”"))),
                };
            }
            let prelude = p.slice(start..end).trim();
            match at.as_deref() {
                None => {
                    let here = p.current_source_location();
                    let (selectors, busy) = self
                        .selectors(prelude)
                        .map_err(|m| here.new_custom_error(m))?;
                    let body = nested_slice(p, |q| self.declarations(q, busy))?;
                    out.push_str(&selectors);
                    out.push('{');
                    out.push_str(body);
                    out.push_str("}\n");
                }
                Some("media" | "supports") => {
                    let mut inner = String::new();
                    nested(p, &Token::CurlyBracketBlock, |q| {
                        self.rules(q, &mut inner, depth + 1)
                    })?;
                    out.push_str(prelude);
                    out.push('{');
                    out.push_str(&inner);
                    out.push_str("}\n");
                }
                Some("keyframes") => {
                    let name = prelude["@keyframes".len()..].trim();
                    let own = name
                        .strip_prefix(self.plugin)
                        .and_then(|n| n.strip_prefix('-'));
                    if !own.is_some_and(hejka_core::plugin_ui::is_name) {
                        return Err(p.new_custom_error(tr!(
                            "@keyframes – nazwa zaczyna się od „{plugin}-”",
                            plugin = self.plugin
                        )));
                    }
                    let body = nested_slice(p, |q| self.frames(q))?;
                    out.push_str(prelude);
                    out.push('{');
                    out.push_str(body);
                    out.push_str("}\n");
                }
                Some(other) => {
                    return Err(p.new_custom_error(tr!("niedozwolone @{name}", name = other)));
                }
            }
        }
    }

    /// Kroki `@keyframes`: `from`, `to` albo procenty.
    fn frames<'i>(&mut self, p: &mut Parser<'i, '_>) -> Result<(), E<'i>> {
        loop {
            match p.next().cloned() {
                Err(_) => return Ok(()),
                Ok(Token::Ident(i))
                    if i.eq_ignore_ascii_case("from") || i.eq_ignore_ascii_case("to") => {}
                Ok(Token::Percentage { .. } | Token::Comma) => {}
                Ok(Token::CurlyBracketBlock) => {
                    nested(p, &Token::CurlyBracketBlock, |q| {
                        self.declarations(q, false)
                    })?;
                }
                Ok(_) => {
                    return Err(
                        p.new_custom_error(tr!("@keyframes – kroki from, to albo procenty"))
                    );
                }
            }
        }
    }

    fn declarations<'i>(&mut self, p: &mut Parser<'i, '_>, busy: bool) -> Result<(), E<'i>> {
        loop {
            let name = match p.next().cloned() {
                Err(_) => return Ok(()),
                Ok(Token::Semicolon) => continue,
                Ok(Token::Ident(n)) => n.to_ascii_lowercase(),
                Ok(_) => {
                    return Err(p.new_custom_error(tr!("oczekiwano deklaracji „nazwa: wartość”")));
                }
            };
            if p.expect_colon().is_err() {
                return Err(p.new_custom_error(tr!(
                    "„{name}” bez wartości (zagnieżdżone reguły są niedozwolone)",
                    name = name
                )));
            }
            let plugin = self.author == Author::Plugin;
            if name.starts_with("--") && !name.starts_with(&format!("--px-{}-", self.plugin)) {
                if plugin {
                    return Err(p.new_custom_error(tr!(
                        "zmienna „{name}” spoza kontraktu wtyczki",
                        name = name
                    )));
                }
                self.sheet.outside.insert(name.clone());
            }
            // Okno wtyczki przycina swoją treść (`services.css`) – wtyczka tego nie obejdzie.
            if plugin && matches!(name.as_str(), "contain" | "content-visibility" | "all") {
                return Err(
                    p.new_custom_error(tr!("niedozwolona właściwość „{name}”", name = name))
                );
            }
            let placed = plugin && name == "position";
            let bare = name.trim_start_matches("-webkit-");
            let timed = bare.starts_with("animation") || bare.starts_with("transition");
            let counted = matches!(bare, "animation" | "animation-iteration-count");
            p.parse_until_before(cssparser::Delimiter::Semicolon, |q| {
                tokens(q, 0, &mut |t, level| match t {
                    Token::Delim('!') if plugin => Err(tr!("„!important” jest niedozwolone")),
                    Token::Ident(i)
                        if placed
                            && !["static", "relative", "absolute"]
                                .iter()
                                .any(|v| i.eq_ignore_ascii_case(v)) =>
                    {
                        Err(tr!(
                            "„position: {value}” – tylko static, relative i absolute",
                            value = i
                        ))
                    }
                    Token::Function(_) if placed => {
                        Err(tr!("„position” – wartość wprost, bez funkcji"))
                    }
                    Token::Dimension { value, unit, .. } if timed => {
                        let s = if unit.eq_ignore_ascii_case("ms") {
                            value / 1000.0
                        } else {
                            *value
                        };
                        if s.abs() > MAX_TIME {
                            return Err(tr!(
                                "„{name}”: najwyżej {max} s",
                                name = name,
                                max = MAX_TIME
                            ));
                        }
                        Ok(())
                    }
                    Token::Function(f) if timed && f.eq_ignore_ascii_case("var") => Err(tr!(
                        "„{name}”: bez var() – czas animacji musi być podany wprost",
                        name = name
                    )),
                    Token::Ident(i) if timed && i.eq_ignore_ascii_case("infinite") && !busy => {
                        Err(tr!("„infinite” – tylko w selektorze z [data-hk-busy]"))
                    }
                    Token::Number { value, .. } if counted && level == 0 && *value > MAX_COUNT => {
                        Err(tr!(
                            "„{name}”: najwyżej {max} powtórzeń",
                            name = name,
                            max = MAX_COUNT
                        ))
                    }
                    _ => Ok(()),
                })
            })?;
        }
    }

    /// Lista selektorów z zasięgiem; `true` – każdy dotyczy oczekiwania (`[data-hk-busy]`).
    fn selectors(&mut self, prelude: &str) -> Result<(String, bool), String> {
        let mut input = ParserInput::new(prelude);
        let mut p = Parser::new(&mut input);
        let scope = scope(self.plugin, self.author);
        let mut out = Vec::new();
        let mut busy = true;
        loop {
            let start = p.position();
            let found = p
                .parse_until_before(cssparser::Delimiter::Comma, |q| self.selector(q))
                .map_err(message)?;
            let text = p.slice_from(start).trim();
            if text.is_empty() || text.starts_with(['>', '+', '~']) {
                return Err(tr!("pusty albo niepełny selektor"));
            }
            if !found.target {
                self.outside(short(text))?;
            }
            busy &= found.busy;
            // Selektor całego widoku trafia w ten sam element co zasięg.
            let glue = if text.starts_with("[data-hk-view") {
                ""
            } else {
                " "
            };
            out.push(format!("{scope}{glue}{text}"));
            if p.next().is_err() {
                return Ok((out.join(","), busy));
            }
        }
    }

    fn outside(&mut self, name: String) -> Result<(), String> {
        if self.author == Author::Plugin {
            return Err(tr!(
                "selektor „{name}” spoza części wtyczki (data-hk-part, data-hk-view, klasy px-…)",
                name = name
            ));
        }
        self.sheet.outside.insert(name);
        Ok(())
    }

    fn selector<'i>(&mut self, p: &mut Parser<'i, '_>) -> Result<Found, E<'i>> {
        let mut found = Found::default();
        loop {
            let token = match p.next_including_whitespace() {
                Err(_) => return Ok(found),
                Ok(t) => t.clone(),
            };
            let result = match &token {
                Token::WhiteSpace(_) | Token::Ident(_) | Token::Delim('>' | '+' | '~' | '*') => {
                    Ok(())
                }
                Token::Delim('.') => match p.next_including_whitespace().cloned() {
                    Ok(Token::Ident(c)) if c.starts_with("px-") || c.starts_with("sk-") => {
                        found.target = true;
                        Ok(())
                    }
                    Ok(Token::Ident(c)) => self.outside(format!(".{c}")),
                    _ => Err(tr!("klasa bez nazwy")),
                },
                Token::IDHash(i) => self.outside(format!("#{i}")),
                Token::SquareBracketBlock => {
                    nested(p, &token, |q| self.attribute(q, &mut found))?;
                    Ok(())
                }
                Token::Colon => {
                    let mut t = p.next_including_whitespace().cloned();
                    if t == Ok(Token::Colon) {
                        t = p.next_including_whitespace().cloned();
                    }
                    match t {
                        Ok(Token::Ident(n))
                            if PSEUDO.contains(&n.to_ascii_lowercase().as_str()) =>
                        {
                            Ok(())
                        }
                        Ok(Token::Function(ref n))
                            if NTH.contains(&n.to_ascii_lowercase().as_str()) =>
                        {
                            let open = Token::Function(n.clone());
                            nested(p, &open, |q| tokens(q, 0, &mut |_, _| Ok(())))?;
                            Ok(())
                        }
                        Ok(Token::Function(ref n))
                            if PSEUDO_FN.contains(&n.to_ascii_lowercase().as_str()) =>
                        {
                            let open = Token::Function(n.clone());
                            // Wewnątrz `:not(…)`, `:is(…)`: te same zasady; cel musi być poza nimi.
                            nested(p, &open, |q| {
                                loop {
                                    q.parse_until_before(cssparser::Delimiter::Comma, |r| {
                                        self.selector(r)
                                    })?;
                                    if q.next().is_err() {
                                        return Ok(());
                                    }
                                }
                            })?;
                            Ok(())
                        }
                        _ => Err(tr!("niedozwolona pseudoklasa")),
                    }
                }
                _ => Err(tr!("niedozwolony znak w selektorze")),
            };
            result.map_err(|m: String| p.new_custom_error(m))?;
        }
    }

    fn attribute<'i>(&mut self, p: &mut Parser<'i, '_>, found: &mut Found) -> Result<(), E<'i>> {
        let name = p
            .expect_ident()
            .map(|n| n.to_ascii_lowercase())
            .unwrap_or_default();
        let op = p.next().cloned().ok();
        let value = match op {
            None => None,
            Some(_) => p.expect_ident_or_string().ok().map(|v| v.to_string()),
        };
        let exact = matches!(op, Some(Token::Delim('=')));
        let value = value.unwrap_or_default();
        let result = match name.as_str() {
            "data-hk-part" => {
                found.target = true;
                let own = value
                    .strip_prefix(self.plugin)
                    .and_then(|v| v.strip_prefix('.'));
                match own.filter(|n| exact && hejka_core::plugin_ui::is_name(n)) {
                    Some(n) => {
                        self.sheet.parts.insert(n.to_owned());
                        Ok(())
                    }
                    None => self.outside(format!("[data-hk-part=\"{}\"]", short(&value))),
                }
            }
            "data-hk-state" => {
                let ok = (exact || op == Some(Token::IncludeMatch))
                    && hejka_core::plugin_ui::is_name(&value);
                if ok {
                    self.sheet.states.insert(value);
                    Ok(())
                } else {
                    self.outside(format!("[data-hk-state=\"{}\"]", short(&value)))
                }
            }
            "data-hk-view" => {
                found.target = true;
                Ok(())
            }
            "data-hk-busy" => {
                found.target = true;
                found.busy = true;
                Ok(())
            }
            n if n.starts_with("data-hk-") => self.outside(format!("[{n}]")),
            n if n.starts_with("data-") || n.starts_with("aria-") => Ok(()),
            "type" | "disabled" | "open" | "role" => Ok(()),
            n => self.outside(format!("[{}]", short(n))),
        };
        result.map_err(|m| p.new_custom_error(m))
    }
}

fn short(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(60).collect()
}

fn message(e: E<'_>) -> String {
    match e.kind {
        cssparser::ParseErrorKind::Custom(m) => m,
        cssparser::ParseErrorKind::Basic(_) => tr!("niepoprawny selektor"),
    }
}

/// Blok otwarty przez `open`, który naprawdę się kończy – na końcu pliku `cssparser` domyka go sam, a my
/// przepisujemy tekst źródła, więc niedomknięty połknąłby następne reguły.
fn nested<'i, T>(
    p: &mut Parser<'i, '_>,
    open: &Token<'i>,
    parse: impl for<'t> FnOnce(&mut Parser<'i, 't>) -> Result<T, E<'i>>,
) -> Result<T, E<'i>> {
    let start = p.position();
    let out = p.parse_nested_block(parse)?;
    let close = match open {
        Token::CurlyBracketBlock => '}',
        Token::SquareBracketBlock => ']',
        _ => ')',
    };
    if !p.slice_from(start).ends_with(close) {
        return Err(p.new_custom_error(tr!("brak „{char}”", char = close)));
    }
    Ok(out)
}

/// Jak [`nested`] dla `{…}`; zwraca tekst wnętrza.
fn nested_slice<'i>(
    p: &mut Parser<'i, '_>,
    parse: impl for<'t> FnOnce(&mut Parser<'i, 't>) -> Result<(), E<'i>>,
) -> Result<&'i str, E<'i>> {
    let start = p.position();
    nested(p, &Token::CurlyBracketBlock, parse)?;
    let text = p.slice_from(start);
    Ok(&text[..text.len() - 1])
}

/// Wszystkie tokeny wartości albo warunku; `see(token, poziom nawiasów)`.
fn tokens<'i>(
    p: &mut Parser<'i, '_>,
    level: usize,
    see: &mut dyn FnMut(&Token<'i>, usize) -> Result<(), String>,
) -> Result<(), E<'i>> {
    if level > MAX_DEPTH {
        return Err(p.new_custom_error(tr!("za głębokie zagnieżdżenie")));
    }
    loop {
        let start = p.position();
        let t = match p.next_including_whitespace() {
            Err(_) => return Ok(()),
            Ok(t) => t.clone(),
        };
        see(&t, level).map_err(|m| p.new_custom_error(m))?;
        match &t {
            Token::CurlyBracketBlock => {
                return Err(p.new_custom_error(tr!("niedozwolony blok w wartości")));
            }
            Token::BadString(_)
            | Token::BadUrl(_)
            | Token::CloseParenthesis
            | Token::CloseSquareBracket
            | Token::CloseCurlyBracket => {
                return Err(p.new_custom_error(tr!("niedomknięty napis albo nawias")));
            }
            Token::QuotedString(_) => {
                let raw = p.slice_from(start);
                if raw.len() < 2 || raw.as_bytes()[0] != raw.as_bytes()[raw.len() - 1] {
                    return Err(p.new_custom_error(tr!("niedomknięty napis")));
                }
            }
            Token::UnquotedUrl(u) if !u.to_ascii_lowercase().starts_with("data:image/") => {
                return Err(p.new_custom_error(tr!("adres spoza paczki")));
            }
            Token::Function(f) => {
                let name = f.to_ascii_lowercase();
                if FORBIDDEN_FN.contains(&name.as_str()) {
                    return Err(
                        p.new_custom_error(tr!("niedozwolona funkcja {name}()", name = name))
                    );
                }
                let url = name == "url";
                nested(p, &t, |q| {
                    tokens(q, level + 1, &mut |t, l| match t {
                        Token::QuotedString(u)
                            if url && !u.to_ascii_lowercase().starts_with("data:image/") =>
                        {
                            Err(tr!("adres spoza paczki"))
                        }
                        _ => see(t, l),
                    })
                })?;
            }
            Token::ParenthesisBlock | Token::SquareBracketBlock => {
                nested(p, &t, |q| tokens(q, level + 1, see))?;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW: &str = "[data-hk-part=\"gg.row\"]";

    #[test]
    fn api3_ui_css_is_scoped() {
        let css = format!(
            "{ROW}:hover > .px-name, {ROW}[data-hk-state~=\"active\"] {{ color: var(--px-gg-c); }}\n\
             @media (max-width: 500px) {{ [data-hk-view=\"losuj\"] {{ padding: 0 }} }}\n\
             @keyframes gg-spin {{ from {{ opacity: 0 }} 50%, to {{ opacity: 1 }} }}\n\
             [data-hk-busy] .px-reel {{ animation: gg-spin 2s infinite; background: url(\"data:image/png;base64,AA==\") }}"
        );
        let s = check(&css, "gg", Author::Plugin).unwrap();
        assert!(s.css.starts_with(
            "[data-hk-plugin=\"gg\"] [data-hk-part=\"gg.row\"]:hover > .px-name,[data-hk-plugin=\"gg\"] [data-hk-part"
        ));
        assert!(
            s.css
                .contains("[data-hk-plugin=\"gg\"][data-hk-view=\"losuj\"]{")
        );
        assert_eq!((s.parts.len(), s.states.len()), (1, 1));
        assert!(s.outside.is_empty());
        // Skórka: waga identyfikatora, więc wygrywa z arkuszem wtyczki.
        let s = check(&css, "gg", Author::Skin).unwrap();
        assert!(
            s.css
                .starts_with(":is([data-hk-plugin=\"gg\"],#hk) [data-hk-part")
        );
    }

    #[test]
    fn api3_ui_css_rejects() {
        for bad in [
            // Spoza kontraktu, poza zasięgiem, mocniejsze od skórki.
            ".button { color: red }".to_owned(),
            "div { color: red }".into(),
            "#view { color: red }".into(),
            "[data-hk-part=\"discord.row\"] { color: red }".into(),
            "[data-hk-window] .px-a { color: red }".into(),
            ":root .px-a { color: red }".into(),
            ":not(.view-item) { color: red }".into(),
            format!("{ROW} {{ color: red !important }}"),
            format!("{ROW} {{ contain: none }}"),
            format!("{ROW} {{ --hk-bg: red }}"),
            // Adresy, reguły @, zagnieżdżenie.
            "@import 'x.css';".into(),
            "@font-face { src: url(x) }".into(),
            "@layer a { .px-a { color: red } }".into(),
            format!("{ROW} {{ background: url(https://x/y.png) }}"),
            format!("{ROW} {{ background: image-set('https://x/y.png' 1x) }}"),
            format!("{ROW} {{ .px-a {{ color: red }} }}"),
            format!("{ROW} {{ position: fixed }}"),
            format!("{ROW} {{ position: var(--px-gg-p) }}"),
            // Animacje.
            format!("{ROW} {{ animation: gg-a 11s }}"),
            format!("{ROW} {{ transition: color 10001ms }}"),
            format!("{ROW} {{ animation: gg-a 1s infinite }}"),
            format!("{ROW}, [data-hk-busy] {{ animation: gg-a 1s infinite }}"),
            format!("{ROW} {{ animation-duration: var(--px-gg-t) }}"),
            format!("{ROW} {{ animation-iteration-count: 9999 }}"),
            "@keyframes spin { from { opacity: 0 } }".into(),
            // Niedomknięte – połknęłyby następne reguły.
            format!("{ROW} {{ color: red"),
            format!("{ROW} {{ content: \"abc }}"),
            format!("{ROW} {{ width: calc(1px }}"),
            ROW.to_string(),
            format!("{ROW} {{ color: red }} }}"),
            " , .px-a { color: red }".into(),
        ] {
            assert!(check(&bad, "gg", Author::Plugin).is_err(), "{bad}");
        }
        // Skórka: selektor spoza kontraktu to ostrzeżenie, nadal w zasięgu okna wtyczki.
        let s = check(".button { color: red !important }", "gg", Author::Skin).unwrap();
        assert!(s.outside.contains(".button"));
        assert!(
            s.css
                .starts_with(":is([data-hk-plugin=\"gg\"],#hk) .button{")
        );
    }
}
