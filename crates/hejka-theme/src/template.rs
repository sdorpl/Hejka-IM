//! Szablony HTML skórek – szkielety okien i fragmenty (kontakt, grupa, wiadomość).
//!
//! Na podstawie AQQ-RS (`crates/aqq-theme/src/template.rs` – podział na wartości tekstowe
//! i części wstawiane przez program, sprawdzanie znaczników; `text.rs` `collapse_between_tags` –
//! pomijanie odstępów między znacznikami; `system.rs` – szablony wbudowane jako rezerwa), MIT.
//! Składnia i budowa są własne: znaczniki `{{nazwa}}` zamiast `CC_*`, zdarzenia jako atrybut
//! `data-hk-action` zamiast skryptu `window.status='CC_…'`, a wynik to sprawdzone drzewo, z którego
//! okno tworzy DOM przez `createElement` / `textContent` – nie napis HTML.
//!
//! Szablon jest obcy: ścisły podzbiór HTML (każdy znacznik zamknięty), tylko elementy i atrybuty
//! z listy, bez skryptów, stylów i odnośników; obrazki tylko z paczki skórki (jako `data:`);
//! znaczniki, miejsca i akcje tylko z kontraktu (`app/ui/skin-contract.json`); limity rozmiaru.

use hejka_core::tr;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use serde::Serialize;

use crate::contract::{self, TemplateSpec};
use crate::zip::clean_path;
use crate::{Error, Files, data_uri, mime};

/// Największy plik szablonu.
pub const MAX_BYTES: usize = 16 * 1024;
/// Najgłębsze zagnieżdżenie elementów.
pub const MAX_DEPTH: usize = 32;
/// Najwięcej węzłów (elementy, teksty, miejsca).
pub const MAX_NODES: usize = 512;
/// Najwięcej znaczników `{{…}}`.
pub const MAX_MARKERS: usize = 64;
/// Największy obrazek szablonu (razem z obrazkami arkusza liczy się do limitu skórki).
pub const MAX_IMAGE: usize = crate::skin::MAX_IMAGE;

/// Elementy dozwolone w szablonach (bez `script`, `style`, `iframe`, `form`, `link`, `a`…).
const ELEMENTS: &[&str] = &[
    "div", "span", "p", "b", "i", "u", "s", "strong", "em", "small", "br", "hr", "img", "ul", "ol",
    "li", "header", "footer", "section", "nav", "aside", "main", "article", "time",
];
/// Elementy bez zawartości i bez znacznika zamykającego.
const VOID: &[&str] = &["br", "hr", "img"];
/// Element miejsca na część programu.
const SLOT: &str = "hk-slot";

/// Kawałek tekstu: dosłowny albo znacznik podstawiany przez program (zawsze jako tekst).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Piece {
    Text(String),
    Marker { m: String },
}

/// Węzeł sprawdzonego szablonu (postać wysyłana do okna).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Node {
    Element {
        /// Nazwa elementu.
        e: String,
        /// Atrybuty: nazwa → kawałki wartości.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        a: Vec<(String, Vec<Piece>)>,
        /// Dzieci.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        c: Vec<Node>,
    },
    Text {
        t: Vec<Piece>,
    },
    /// Miejsce, w które program wstawia swoje elementy.
    Slot {
        s: String,
    },
}

/// Wbudowane szablony programu (`app/ui/templates/`) – wzór dla autorów i rezerwa, gdy skórka szablonu
/// nie ma albo jest uszkodzony. Szkieletów wbudowanych nie ma: układem domyślnym jest HTML okna.
const BUILTIN: &[(&str, &str)] = &[
    (
        "group",
        include_str!("../../../app/ui/templates/group.html"),
    ),
    (
        "contact",
        include_str!("../../../app/ui/templates/contact.html"),
    ),
    (
        "message-in",
        include_str!("../../../app/ui/templates/message-in.html"),
    ),
    (
        "message-out",
        include_str!("../../../app/ui/templates/message-out.html"),
    ),
    (
        "room-message",
        include_str!("../../../app/ui/templates/room-message.html"),
    ),
    (
        "message-info",
        include_str!("../../../app/ui/templates/message-info.html"),
    ),
    (
        "account",
        include_str!("../../../app/ui/templates/account.html"),
    ),
    (
        "tooltip",
        include_str!("../../../app/ui/templates/tooltip.html"),
    ),
    ("room", include_str!("../../../app/ui/templates/room.html")),
    (
        "event",
        include_str!("../../../app/ui/templates/event.html"),
    ),
    (
        "occupant",
        include_str!("../../../app/ui/templates/occupant.html"),
    ),
    (
        "toast",
        include_str!("../../../app/ui/templates/toast.html"),
    ),
];

/// Szablony wbudowane po sprawdzeniu (błędny – pomijany; pilnuje tego test).
pub fn builtin() -> &'static BTreeMap<String, Node> {
    static B: OnceLock<BTreeMap<String, Node>> = OnceLock::new();
    B.get_or_init(|| {
        BUILTIN
            .iter()
            .filter_map(|(name, src)| {
                let spec = contract::contract().templates.get(*name)?;
                let mut images = 0;
                parse(name, src, spec, &NoFiles, "", &mut images)
                    .ok()
                    .map(|n| ((*name).to_owned(), n))
            })
            .collect()
    })
}

struct NoFiles;
impl Files for NoFiles {
    fn read(&self, _: &str, _: usize) -> Option<Vec<u8>> {
        None
    }
}

/// Sprawdza szablon `name` i zwraca jego drzewo. `dir` – katalog pliku w paczce (dla `src`),
/// `images` – suma bajtów obrazków skórki (limit wspólny z arkuszem).
pub(crate) fn parse(
    name: &str,
    src: &str,
    spec: &TemplateSpec,
    files: &dyn Files,
    dir: &str,
    images: &mut usize,
) -> Result<Node, Error> {
    if src.len() > MAX_BYTES {
        return Err(Error::Package(tr!(
            "szablon {name} jest za duży (najwięcej {max} KiB)",
            name = name,
            max = MAX_BYTES / 1024
        )));
    }
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let mut p = Parser {
        name,
        src,
        pos: 0,
        spec,
        files,
        dir,
        images,
        nodes: 0,
        markers: 0,
        used: BTreeSet::new(),
        slots: BTreeSet::new(),
    };
    let roots = p.nodes(None, 0)?;
    let mut elements = roots.into_iter();
    let root = match (elements.next(), elements.next()) {
        (Some(n @ Node::Element { .. }), None) => n,
        _ => {
            return Err(Error::Package(tr!(
                "szablon {name}: musi mieć dokładnie jeden element główny (bez tekstu i miejsc obok)",
                name = name
            )));
        }
    };
    let required: Vec<&String> = if spec.skeleton {
        spec.slots
            .keys()
            .filter(|k| !spec.optional.contains(k))
            .collect()
    } else {
        spec.required.iter().collect()
    };
    for r in required {
        if !p.used.contains(r) && !p.slots.contains(r) {
            let what = if spec.slots.contains_key(r) {
                tr!("miejsca {slot}", slot = format!("<hk-slot name=\"{r}\">"))
            } else {
                tr!("znacznika {marker}", marker = format!("{{{{{r}}}}}"))
            };
            return Err(Error::Package(tr!(
                "szablon {name}: brak wymaganego {what}",
                name = name,
                what = what
            )));
        }
    }
    Ok(root)
}

struct Parser<'a> {
    name: &'a str,
    src: &'a str,
    pos: usize,
    spec: &'a TemplateSpec,
    files: &'a dyn Files,
    dir: &'a str,
    images: &'a mut usize,
    nodes: usize,
    markers: usize,
    used: BTreeSet<String>,
    slots: BTreeSet<String>,
}

impl<'a> Parser<'a> {
    fn err(&self, msg: impl std::fmt::Display) -> Error {
        let line = self.src[..self.pos.min(self.src.len())]
            .matches('\n')
            .count()
            + 1;
        Error::Package(tr!(
            "szablon {name}, wiersz {line}: {error}",
            name = self.name,
            line = line,
            error = msg
        ))
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn count_node(&mut self) -> Result<(), Error> {
        self.nodes += 1;
        if self.nodes > MAX_NODES {
            return Err(self.err(tr!("za dużo węzłów (najwięcej {max})", max = MAX_NODES)));
        }
        Ok(())
    }

    /// Węzły do znacznika zamykającego `until` (albo do końca pliku, gdy `None`).
    fn nodes(&mut self, until: Option<&str>, depth: usize) -> Result<Vec<Node>, Error> {
        if depth > MAX_DEPTH {
            return Err(self.err(tr!(
                "za głębokie zagnieżdżenie (najwięcej {max})",
                max = MAX_DEPTH
            )));
        }
        let mut out = Vec::new();
        loop {
            let rest = self.rest();
            if rest.is_empty() {
                return match until {
                    None => Ok(out),
                    Some(tag) => Err(self.err(tr!("niezamknięty element <{tag}>", tag = tag))),
                };
            }
            if rest.starts_with("<!--") {
                let end = rest
                    .find("-->")
                    .ok_or_else(|| self.err(tr!("niezamknięty komentarz")))?;
                self.pos += end + 3;
                continue;
            }
            if let Some(after) = rest.strip_prefix("</") {
                let len = after
                    .find('>')
                    .ok_or_else(|| self.err(tr!("niezamknięty znacznik")))?;
                let tag = after[..len].trim().to_ascii_lowercase();
                return match until {
                    Some(t) if t == tag => {
                        self.pos += 2 + len + 1;
                        Ok(out)
                    }
                    Some(t) => Err(self.err(format!("</{tag}> zamyka <{t}>"))),
                    None => Err(self.err(format!("</{tag}> bez otwarcia"))),
                };
            }
            if rest.starts_with('<') {
                if let Some(n) = self.element(depth)? {
                    out.push(n);
                }
                continue;
            }
            let len = rest.find('<').unwrap_or(rest.len());
            let raw = &rest[..len];
            let text_at = self.pos;
            self.pos += len;
            // Odstępy między znacznikami pomijamy (jak AQQ-RS `collapse_between_tags`).
            if raw.trim().is_empty() {
                continue;
            }
            let pieces = self.pieces(raw, text_at)?;
            self.count_node()?;
            out.push(Node::Text { t: pieces });
        }
    }

    fn element(&mut self, depth: usize) -> Result<Option<Node>, Error> {
        let start = self.pos;
        let rest = &self.src[start + 1..];
        let len = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
            .unwrap_or(rest.len());
        let tag = rest[..len].to_ascii_lowercase();
        if tag.is_empty() || !tag.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return Err(self.err(tr!("niedozwolony znak „<” – w tekście wpisz &lt;")));
        }
        if tag != SLOT && !ELEMENTS.contains(&tag.as_str()) {
            return Err(self.err(tr!("niedozwolony element <{tag}>", tag = tag)));
        }
        self.pos = start + 1 + len;
        let (attrs, self_closing) = self.attributes()?;
        self.count_node()?;
        if tag == SLOT {
            let name = match attrs.as_slice() {
                [(n, v)] if n == "name" => v.clone(),
                _ => return Err(self.err(tr!("<hk-slot> ma tylko atrybut name"))),
            };
            if !self.spec.slots.contains_key(&name) {
                return Err(self.err(tr!("nieznane miejsce „{name}”", name = name)));
            }
            if !self.slots.insert(name.clone()) {
                return Err(self.err(tr!("miejsce „{name}” drugi raz", name = name)));
            }
            if !self_closing {
                let inner = self.nodes(Some(SLOT), depth + 1)?;
                if !inner.is_empty() {
                    return Err(self.err(tr!("<hk-slot> musi być pusty")));
                }
            }
            return Ok(Some(Node::Slot { s: name }));
        }
        let mut a = Vec::with_capacity(attrs.len());
        for (name, value) in attrs {
            let checked = self.attribute(&tag, &name, &value)?;
            a.push((name, checked));
        }
        let c = if VOID.contains(&tag.as_str()) || self_closing {
            if self_closing && !VOID.contains(&tag.as_str()) {
                return Err(self.err(tr!("<{tag}/> – zapisz <{tag}></{tag}>", tag = tag)));
            }
            Vec::new()
        } else {
            self.nodes(Some(&tag), depth + 1)?
        };
        if tag == "img" && !a.iter().any(|(n, _)| n == "src") {
            return Err(self.err("<img> bez src"));
        }
        Ok(Some(Node::Element { e: tag, a, c }))
    }

    /// Atrybuty do `>` albo `/>`; wartość zawsze w cudzysłowie.
    fn attributes(&mut self) -> Result<(Vec<(String, String)>, bool), Error> {
        let mut out: Vec<(String, String)> = Vec::new();
        loop {
            let rest = self.rest();
            let trimmed = rest.trim_start();
            self.pos += rest.len() - trimmed.len();
            if trimmed.starts_with("/>") {
                self.pos += 2;
                return Ok((out, true));
            }
            if trimmed.starts_with('>') {
                self.pos += 1;
                return Ok((out, false));
            }
            if trimmed.is_empty() {
                return Err(self.err(tr!("niezamknięty znacznik")));
            }
            let len = trimmed
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ':'))
                .unwrap_or(trimmed.len());
            let name = trimmed[..len].to_ascii_lowercase();
            if name.is_empty() {
                return Err(self.err(tr!("niepoprawny atrybut")));
            }
            self.pos += len;
            let rest = self.rest();
            let Some(after) = rest.trim_start().strip_prefix('=') else {
                return Err(self.err(tr!(
                    "atrybut {name} bez wartości – zapisz {name}=\"…\"",
                    name = name
                )));
            };
            let after = after.trim_start();
            let quote = after
                .chars()
                .next()
                .filter(|q| *q == '"' || *q == '\'')
                .ok_or_else(|| {
                    self.err(tr!("wartość atrybutu {name} bez cudzysłowu", name = name))
                })?;
            let body = &after[1..];
            let end = body.find(quote).ok_or_else(|| {
                self.err(tr!("niezamknięta wartość atrybutu {name}", name = name))
            })?;
            let value = body[..end].to_owned();
            self.pos = self.src.len() - body.len() + end + 1;
            if out.iter().any(|(n, _)| *n == name) {
                return Err(self.err(tr!("atrybut {name} drugi raz", name = name)));
            }
            out.push((name, value));
        }
    }

    /// Sprawdza atrybut i zamienia jego wartość na kawałki.
    fn attribute(&mut self, tag: &str, name: &str, value: &str) -> Result<Vec<Piece>, Error> {
        let at = self.pos;
        let plain = |p: &Self, v: &str| -> Result<Vec<Piece>, Error> {
            let text = decode(v).map_err(|e| p.err(e))?;
            Ok(vec![Piece::Text(text)])
        };
        match name {
            "class" => {
                let pieces = self.pieces(value, at)?;
                for piece in &pieces {
                    if let Piece::Text(t) = piece
                        && !t
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ' ')
                    {
                        return Err(self.err(tr!("niedozwolona nazwa klasy „{name}”", name = t)));
                    }
                }
                Ok(pieces)
            }
            "id" => {
                if !value.starts_with("sk-")
                    || !value[3..]
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                    || value.len() > 64
                {
                    return Err(self.err(tr!(
                        "id „{value}” – identyfikatory skórki zaczynają się od sk-",
                        value = value
                    )));
                }
                plain(self, value)
            }
            "title" | "alt" | "aria-label" => self.pieces(value, at),
            "aria-hidden" => match value {
                "true" | "false" => plain(self, value),
                _ => Err(self.err(tr!("aria-hidden przyjmuje true albo false"))),
            },
            "data-hk-action" => {
                if !self.spec.actions.contains_key(value) {
                    return Err(self.err(tr!("nieznana akcja „{action}”", action = value)));
                }
                plain(self, value)
            }
            "src" if tag == "img" => self.image(value).map(|uri| vec![Piece::Text(uri)]),
            _ if name.starts_with("data-")
                && !name.starts_with("data-hk-")
                && name.len() > 5
                && name[5..]
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') =>
            {
                self.pieces(value, at)
            }
            _ => Err(self.err(tr!(
                "niedozwolony atrybut {name} w <{tag}>",
                name = name,
                tag = tag
            ))),
        }
    }

    /// Obrazek z paczki skórki jako adres `data:`.
    fn image(&mut self, value: &str) -> Result<String, Error> {
        let rel = if self.dir.is_empty() {
            value.to_owned()
        } else {
            format!("{}/{value}", self.dir)
        };
        let path = clean_path(&rel)
            .filter(|_| !value.contains(':') && !value.contains("{{"))
            .ok_or_else(|| {
                self.err(tr!(
                    "src „{value}” – dozwolone tylko obrazki z paczki skórki",
                    value = value
                ))
            })?;
        let mime = mime(&path)
            .filter(|m| m.starts_with("image/"))
            .ok_or_else(|| self.err(tr!("{path} nie jest obrazkiem", path = path)))?;
        let data = self
            .files
            .read(&path, MAX_IMAGE)
            .ok_or_else(|| self.err(tr!("brak obrazka {path} albo jest za duży", path = path)))?;
        *self.images += data.len();
        if *self.images > crate::skin::MAX_IMAGES_TOTAL {
            return Err(self.err(tr!("za dużo obrazków w skórce")));
        }
        Ok(data_uri(mime, &data))
    }

    /// Tekst ze znacznikami `{{nazwa}}` (encje HTML rozwinięte).
    fn pieces(&mut self, raw: &str, at: usize) -> Result<Vec<Piece>, Error> {
        let saved = self.pos;
        self.pos = at;
        let result = self.pieces_inner(raw);
        self.pos = saved;
        result
    }

    fn pieces_inner(&mut self, raw: &str) -> Result<Vec<Piece>, Error> {
        let mut out = Vec::new();
        let mut rest = raw;
        while let Some(open) = rest.find("{{") {
            if open > 0 {
                out.push(Piece::Text(decode(&rest[..open]).map_err(|e| self.err(e))?));
            }
            let after = &rest[open + 2..];
            let close = after
                .find("}}")
                .ok_or_else(|| self.err(tr!("niezamknięty znacznik {{")))?;
            let name = after[..close].trim();
            let known = self.spec.markers.contains_key(name)
                || (self.spec.any_marker && hejka_core::plugin_ui::is_name(name));
            if !known {
                return Err(self.err(tr!(
                    "nieznany znacznik {marker}",
                    marker = format!("{{{{{name}}}}}")
                )));
            }
            self.markers += 1;
            if self.markers > MAX_MARKERS {
                return Err(self.err(tr!(
                    "za dużo znaczników (najwięcej {max})",
                    max = MAX_MARKERS
                )));
            }
            self.used.insert(name.to_owned());
            out.push(Piece::Marker { m: name.to_owned() });
            rest = &after[close + 2..];
        }
        if !rest.is_empty() {
            out.push(Piece::Text(decode(rest).map_err(|e| self.err(e))?));
        }
        Ok(out)
    }
}

/// Rozwija encje HTML; nieznana encja i `>`/`"` poza miejscem – błąd autora, nie cicha zmiana.
fn decode(s: &str) -> Result<String, String> {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        let end = after
            .find(';')
            .filter(|e| *e <= 10)
            .ok_or_else(|| tr!("znak „&” – w tekście wpisz &amp;"))?;
        let ent = &after[..end];
        let ch = match ent {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            "nbsp" => '\u{a0}',
            _ => {
                let code = if let Some(hex) = ent.strip_prefix("#x").or(ent.strip_prefix("#X")) {
                    u32::from_str_radix(hex, 16).ok()
                } else if let Some(dec) = ent.strip_prefix('#') {
                    dec.parse().ok()
                } else {
                    None
                };
                code.and_then(char::from_u32)
                    .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
                    .ok_or_else(|| tr!("nieznana encja &{entity};", entity = ent))?
            }
        };
        out.push(ch);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    if out
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t' && c != '\r')
    {
        return Err(tr!("znak sterujący w szablonie"));
    }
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
    }

    fn spec(name: &str) -> &'static TemplateSpec {
        &contract::contract().templates[name]
    }

    fn check(name: &str, src: &str) -> Result<Node, Error> {
        let files = Mem(HashMap::from([("img/kropka.png", b"\x89PNG".to_vec())]));
        let mut images = 0;
        parse(name, src, spec(name), &files, "", &mut images)
    }

    fn err(name: &str, src: &str) -> String {
        check(name, src).unwrap_err().to_string()
    }

    #[test]
    fn builtin_templates_are_valid() {
        for (name, src) in BUILTIN {
            let mut images = 0;
            parse(name, src, spec(name), &NoFiles, "", &mut images)
                .unwrap_or_else(|e| panic!("{name}: {e}"));
        }
        assert_eq!(builtin().len(), BUILTIN.len());
        // Każdy fragment kontraktu ma szablon wbudowany albo rezerwę opisaną w kontrakcie.
        for (name, t) in &contract::contract().templates {
            assert!(
                t.skeleton || builtin().contains_key(name) || t.description.contains("brak –"),
                "{name}: bez szablonu wbudowanego i bez rezerwy"
            );
        }
    }

    #[test]
    fn tree_with_markers_slots_and_actions() {
        let n = check(
            "group",
            "<div class=\"sk-row {{switch}}\">\n  <span data-hk-action=\"toggle-group\">{{switch}}</span>\n  \
             <b title=\"Grupa {{name}}\">{{name}} &amp; {{count}}</b>\n</div>",
        )
        .unwrap();
        let json = serde_json::to_string(&n).unwrap();
        assert_eq!(
            json,
            r#"{"e":"div","a":[["class",["sk-row ",{"m":"switch"}]]],"c":[{"e":"span","a":[["data-hk-action",["toggle-group"]]],"c":[{"t":[{"m":"switch"}]}]},{"e":"b","a":[["title",["Grupa ",{"m":"name"}]]],"c":[{"t":[{"m":"name"}," & ",{"m":"count"}]}]}]}"#
        );
        let n = check(
            "message-in",
            "<div><img src=\"img/kropka.png\" alt=\"\"><hk-slot name=\"text\"></hk-slot><br></div>",
        )
        .unwrap();
        let json = serde_json::to_string(&n).unwrap();
        assert!(json.contains(r#"{"s":"text"}"#), "{json}");
        assert!(json.contains("data:image/png;base64,"), "{json}");
    }

    #[test]
    fn forbidden_elements_and_attributes() {
        for (src, want) in [
            (
                "<div><script>alert(1)</script></div>",
                "niedozwolony element <script>",
            ),
            ("<div><style>b{}</style></div>", "<style>"),
            ("<div><iframe src=\"x\"></iframe></div>", "<iframe>"),
            ("<div><a href=\"x\">x</a></div>", "<a>"),
            ("<div><form></form></div>", "<form>"),
            ("<div><link rel=\"x\"></div>", "<link>"),
            (
                "<div onclick=\"x()\">{{name}}</div>",
                "niedozwolony atrybut onclick",
            ),
            (
                "<div style=\"color:red\">{{name}}</div>",
                "niedozwolony atrybut style",
            ),
            (
                "<div href=\"x\">{{name}}</div>",
                "niedozwolony atrybut href",
            ),
            ("<div id=\"list\">{{name}}</div>", "sk-"),
            (
                "<div data-hk-window=\"x\">{{name}}</div>",
                "niedozwolony atrybut",
            ),
            ("<div class=\"a;b\">{{name}}</div>", "nazwa klasy"),
            (
                "<div><img src=\"https://x/y.png\"></div>",
                "tylko obrazki z paczki",
            ),
            (
                "<div><img src=\"../x.png\"></div>",
                "tylko obrazki z paczki",
            ),
            (
                "<div><img src=\"{{name}}\"></div>",
                "tylko obrazki z paczki",
            ),
            ("<div hidden>{{name}}</div>", "bez wartości"),
            ("<div class=x>{{name}}</div>", "bez cudzysłowu"),
        ] {
            let e = err("group", src);
            assert!(e.contains(want), "{src}: {e}");
        }
    }

    #[test]
    fn markers_slots_actions_from_the_contract_only() {
        assert!(err("group", "<div>{{text}}</div>").contains("nieznany znacznik {{text}}"));
        assert!(err("group", "<div>{{name}</div>").contains("niezamknięty znacznik"));
        assert!(err("group", "<div data-hk-action=\"delete\">{{name}}</div>").contains("akcja"));
        assert!(
            err(
                "contact",
                "<div>{{name}}<hk-slot name=\"text\"></hk-slot></div>"
            )
            .contains("nieznane miejsce")
        );
        assert!(
            err(
                "message-in",
                "<div><hk-slot name=\"text\">x</hk-slot></div>"
            )
            .contains("musi być pusty")
        );
        assert!(
            err(
                "message-in",
                "<div><hk-slot name=\"text\"/><hk-slot name=\"text\"/></div>"
            )
            .contains("drugi raz")
        );
    }

    #[test]
    fn required_markers_and_skeleton_slots() {
        assert!(
            err("group", "<div>{{count}}</div>").contains("brak wymaganego znacznika {{name}}")
        );
        assert!(err("message-in", "<div>{{name}}</div>").contains("<hk-slot name=\"text\">"));
        let all: String = spec("chat-body")
            .slots
            .keys()
            .map(|s| format!("<hk-slot name=\"{s}\"></hk-slot>"))
            .collect();
        assert!(
            check(
                "chat-body",
                &format!("<main class=\"sk-okno\">{all}</main>")
            )
            .is_ok()
        );
        let missing = all.replace("<hk-slot name=\"toolbar\"></hk-slot>", "");
        assert!(
            err("chat-body", &format!("<main>{missing}</main>"))
                .contains("<hk-slot name=\"toolbar\">")
        );
        // Szkielet okna głównego bez nieobowiązkowego miejsca `events` (skórki sprzed etapu 11) – dobry;
        // bez obowiązkowego `rooms` – odrzucony.
        let slots = |skip: &str| -> String {
            spec("list-body")
                .slots
                .keys()
                .filter(|s| s.as_str() != skip)
                .map(|s| format!("<hk-slot name=\"{s}\"></hk-slot>"))
                .collect()
        };
        assert!(check("list-body", &format!("<div>{}</div>", slots("events"))).is_ok());
        assert!(
            err("list-body", &format!("<div>{}</div>", slots("rooms")))
                .contains("<hk-slot name=\"rooms\">")
        );
    }

    #[test]
    fn structure_and_limits() {
        assert!(err("group", "<div>{{name}}</div><div></div>").contains("jeden element główny"));
        assert!(err("group", "{{name}}").contains("jeden element główny"));
        assert!(err("group", "<div>{{name}}").contains("niezamknięty element <div>"));
        assert!(err("group", "<div>{{name}}</span></div>").contains("</span> zamyka <div>"));
        assert!(err("group", "<div>{{name}} & x</div>").contains("&amp;"));
        assert!(err("group", "<div>{{name}} &bogus;</div>").contains("nieznana encja"));
        assert!(err("group", "<div>{{name}} < x</div>").contains("&lt;"));
        assert!(err("group", "<span/>").contains("<span></span>"));
        let deep = format!("{}{{{{name}}}}{}", "<i>".repeat(40), "</i>".repeat(40));
        assert!(err("group", &deep).contains("zagnieżdżenie"));
        let many = format!("<div>{{{{name}}}}{}</div>", "<b>x</b>".repeat(300));
        assert!(err("group", &many).contains("węzłów"));
        let markers = format!("<div>{}</div>", "{{name}}".repeat(70));
        assert!(err("group", &markers).contains("znaczników"));
        let big = format!("<div>{{{{name}}}}{}</div>", "x".repeat(MAX_BYTES));
        assert!(err("group", &big).contains("za duży"));
        // Wiersz błędu.
        assert!(err("group", "<div>\n{{name}}\n<script></script></div>").contains("wiersz 3"));
        // Komentarze i odstępy pomijane, BOM też.
        assert!(check("group", "\u{feff}<!-- grupa -->\n<div> {{name}} </div>\n").is_ok());
    }
}
