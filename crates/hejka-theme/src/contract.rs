//! Kontrakt skórek: okna, części, stany, zmienne i szablony, których wolno używać w skórce.
//!
//! Jedno źródło – `app/ui/skin-contract.json` – czytają program (walidacja szablonów, ostrzeżenie
//! instalatora), testy i autorzy (rozdział `docs/DODATKI.md`). W obrębie wersji kontraktu tylko
//! dodajemy; zmiana nazwy albo usunięcie części = nowa wersja.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use serde::Deserialize;

/// Kontrakt w postaci danych (wkompilowany w program).
pub const CONTRACT_JSON: &str = include_str!("../../../app/ui/skin-contract.json");

/// Najwyższa wersja kontraktu, którą program obsługuje.
pub const VERSION: u32 = 1;

/// Okno programu.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Window {
    /// Plik okna w `app/ui/`.
    pub file: String,
    /// Dawna klasa `body` (alias do końca wersji 1).
    #[serde(default)]
    pub alias: String,
    #[serde(default)]
    pub description: String,
}

/// Szablon HTML części okna (fragment) albo szkielet okna.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct TemplateSpec {
    /// Okno, w którym szablon działa.
    pub window: String,
    #[serde(default)]
    pub description: String,
    /// Szkielet okna – wszystkie miejsca (`slots`) poza `optional` są obowiązkowe.
    #[serde(default)]
    pub skeleton: bool,
    /// Znaczniki `{{nazwa}}` (wartości tekstowe).
    #[serde(default)]
    pub markers: BTreeMap<String, String>,
    /// Miejsca `<hk-slot name="…">`, w które program wstawia swoje elementy.
    #[serde(default)]
    pub slots: BTreeMap<String, String>,
    /// Akcje `data-hk-action`, które program obsługuje w tym szablonie.
    #[serde(default)]
    pub actions: BTreeMap<String, String>,
    /// Znaczniki albo miejsca, bez których szablon jest odrzucany.
    #[serde(default)]
    pub required: Vec<String>,
    /// Szkielet okna: miejsca nieobowiązkowe (bez nich program wstawia element w swoje miejsce).
    #[serde(default)]
    pub optional: Vec<String>,
    /// Dowolna poprawna nazwa znacznika – szablon skórki dla okien wtyczki, zanim znany jest jej kontrakt.
    #[serde(skip)]
    pub any_marker: bool,
}

/// Rodzaj ikony: stan albo akcja (podział spisu; sposób rysowania zależy od pliku – `icons::Icon::mask`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IconKind {
    State,
    #[default]
    Action,
}

/// Ikona programu (`--hk-icon-<nazwa>`).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct IconSpec {
    #[serde(default)]
    pub kind: IconKind,
    #[serde(default)]
    pub description: String,
}

/// Kontrakt skórek.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Contract {
    pub version: u32,
    #[serde(default)]
    pub windows: BTreeMap<String, Window>,
    /// Okno (`*` – wszystkie) → selektor części → opis.
    #[serde(default)]
    pub parts: BTreeMap<String, BTreeMap<String, String>>,
    /// Stany (klasy i atrybuty) → opis.
    #[serde(default)]
    pub states: BTreeMap<String, String>,
    /// Zmienne `--hk-*` → opis.
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
    #[serde(default)]
    pub templates: BTreeMap<String, TemplateSpec>,
    /// Ikony: nazwa → rodzaj i opis (zmienne `--hk-icon-<nazwa>`, `skin.icons`).
    #[serde(default)]
    pub icons: BTreeMap<String, IconSpec>,
}

impl Contract {
    /// Wszystkie klasy i identyfikatory, których wolno używać w selektorach arkusza
    /// (części wszystkich okien, stany, aliasy okien).
    pub fn selectors(&self) -> BTreeSet<String> {
        let mut out: BTreeSet<String> = self
            .parts
            .values()
            .flat_map(|p| p.keys().cloned())
            .collect();
        out.extend(
            self.states
                .keys()
                .filter(|s| s.starts_with('.') || s.starts_with('#'))
                .cloned(),
        );
        for w in self.windows.values() {
            for alias in w.alias.split_whitespace() {
                out.insert(format!(".{alias}"));
            }
        }
        out
    }
}

/// Kontrakt programu (pusty, gdyby plik był uszkodzony – pilnuje tego test).
pub fn contract() -> &'static Contract {
    static C: OnceLock<Contract> = OnceLock::new();
    C.get_or_init(|| serde_json::from_str(CONTRACT_JSON).unwrap_or_default())
}

/// Klasy (`.nazwa`) i identyfikatory (`#nazwa`) użyte w selektorach arkusza – bez deklaracji,
/// reguł `@` (sam warunek; reguły wewnątrz `@media` są liczone) i atrybutów `[…]`.
pub fn css_selectors(css: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut prelude = String::new();
    let mut in_comment = false;
    let bytes = css.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if in_comment {
            if bytes[i..].starts_with(b"*/") {
                in_comment = false;
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        if bytes[i..].starts_with(b"/*") {
            in_comment = true;
            i += 2;
            continue;
        }
        let c = bytes[i];
        match c {
            b'{' => {
                let p = prelude.trim();
                if !p.starts_with('@') {
                    collect_names(p, &mut out);
                }
                prelude.clear();
            }
            b'}' | b';' => prelude.clear(),
            _ => {
                // Pełny znak UTF-8 (nazwy w selektorach są ASCII, reszta i tak jest pomijana).
                let ch = css[i..].chars().next().unwrap_or(' ');
                prelude.push(ch);
                i += ch.len_utf8();
                continue;
            }
        }
        i += 1;
    }
    out
}

fn collect_names(prelude: &str, out: &mut BTreeSet<String>) {
    let mut depth = 0usize;
    let mut chars = prelude.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        match c {
            '[' => depth += 1,
            ']' => depth = depth.saturating_sub(1),
            '.' | '#' if depth == 0 => {
                let rest = &prelude[at + 1..];
                let len = rest
                    .find(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '-' || ch == '_'))
                    .unwrap_or(rest.len());
                let name = &rest[..len];
                if name
                    .chars()
                    .next()
                    .is_some_and(|f| f.is_ascii_alphabetic() || f == '_' || f == '-')
                {
                    out.insert(format!("{c}{name}"));
                }
                for _ in 0..name.chars().count() {
                    chars.next();
                }
            }
            _ => {}
        }
    }
}

/// Części arkusza spoza kontraktu (instalator ostrzega: mogą przestać działać po aktualizacji).
/// Pomija klasy i identyfikatory przestrzeni skórki (`sk-…`) – te należą do szablonów skórki.
pub fn outside_contract(css: &str) -> Vec<String> {
    let known = contract().selectors();
    // Wzorce „-N” (np. `.nick-N`) obejmują nazwy z liczbą na końcu.
    let numbered: Vec<&str> = known.iter().filter_map(|k| k.strip_suffix("-N")).collect();
    let is_numbered = |s: &str| {
        s.rsplit_once('-').is_some_and(|(head, n)| {
            numbered.contains(&head) && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())
        })
    };
    css_selectors(css)
        .into_iter()
        .filter(|s| !known.contains(s) && !s[1..].starts_with("sk-") && !is_numbered(s))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contract_parses_and_lists_every_window() {
        let c: Contract = serde_json::from_str(CONTRACT_JSON).expect("skin-contract.json");
        assert_eq!(c.version, VERSION);
        assert!(c.windows.contains_key("list") && c.windows.contains_key("chat"));
        for name in c.parts.keys() {
            assert!(name == "*" || c.windows.contains_key(name), "{name}");
        }
        for (name, t) in &c.templates {
            assert!(
                c.windows.contains_key(&t.window),
                "{name}: okno {}",
                t.window
            );
            for r in &t.required {
                assert!(
                    t.markers.contains_key(r) || t.slots.contains_key(r),
                    "{name}: wymagany {r} nie jest znacznikiem ani miejscem"
                );
            }
        }
        for v in c.variables.keys() {
            assert!(crate::skin::is_valid_variable(v), "{v}");
        }
    }

    #[test]
    fn every_window_file_exists_and_program_variables_are_listed() {
        let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/ui");
        let c = contract();
        for (name, w) in &c.windows {
            let html = std::fs::read_to_string(ui.join(&w.file))
                .unwrap_or_else(|e| panic!("{name}: {}: {e}", w.file));
            assert!(
                html.contains(&format!("<html lang=\"pl\" data-hk-window=\"{name}\">")),
                "{}: brak data-hk-window=\"{name}\"",
                w.file
            );
            if !w.alias.is_empty() {
                assert!(
                    html.contains(&w.alias),
                    "{}: brak aliasu {}",
                    w.file,
                    w.alias
                );
            }
        }
        // Każda zmienna z arkuszy programu jest w kontrakcie.
        for f in std::fs::read_dir(&ui).unwrap().flatten() {
            let p = f.path();
            if p.extension().is_some_and(|e| e == "css") {
                let text = std::fs::read_to_string(&p).unwrap();
                for (at, _) in text.match_indices("var(--hk-") {
                    let rest = &text[at + 4..];
                    let end = rest
                        .find(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '-'))
                        .unwrap();
                    assert!(
                        c.variables.contains_key(&rest[..end]),
                        "{}: {}",
                        p.display(),
                        &rest[..end]
                    );
                }
            }
        }
    }

    /// Części kontraktu istnieją w oknach: każda klasa i identyfikator części okna występuje w jego pliku
    /// HTML, skryptach, które ten plik wczytuje, albo w szablonach wbudowanych (`*` – w dowolnym pliku
    /// okien). Zmiana nazwy części w oknie bez zmiany kontraktu = błąd testu. Sprawdzenie w źródłach,
    /// nie w DOM, bo wiele części powstaje dopiero z danymi (kontakty, menu, dymki).
    #[test]
    fn contract_parts_exist_in_window_sources() {
        let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/ui");
        let read = |p: &std::path::Path| std::fs::read_to_string(p).unwrap_or_default();
        let mut templates = String::new();
        for f in std::fs::read_dir(ui.join("templates")).unwrap().flatten() {
            templates.push_str(&read(&f.path()));
        }
        let mut all = templates.clone();
        for f in std::fs::read_dir(&ui).unwrap().flatten() {
            let p = f.path();
            if p.extension().is_some_and(|e| e == "html" || e == "js") {
                all.push_str(&read(&p));
            }
        }
        let c = contract();
        let window_sources = |name: &str| -> String {
            let w = &c.windows[name];
            let html = read(&ui.join(&w.file));
            let mut s = html.clone();
            s.push_str(&templates);
            for (at, _) in html.match_indices("<script src=\"") {
                let rest = &html[at + 13..];
                if let Some(end) = rest.find('"') {
                    s.push_str(&read(&ui.join(&rest[..end])));
                }
            }
            s
        };
        let is_name = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
        let mut checked = 0;
        for (window, parts) in &c.parts {
            let src = if window == "*" {
                all.clone()
            } else {
                window_sources(window)
            };
            for sel in parts.keys() {
                let mut names = BTreeSet::new();
                collect_names(sel, &mut names);
                for n in names {
                    let n = &n[1..];
                    // `.nick-N` – nazwy składane w skrypcie („nick-” + liczba).
                    let found = if let Some(head) = n.strip_suffix("-N") {
                        src.contains(&format!("{head}-"))
                    } else {
                        src.match_indices(n).any(|(at, _)| {
                            let before = at.checked_sub(1).map(|i| src.as_bytes()[i]);
                            let after = src.as_bytes().get(at + n.len()).copied();
                            !before.is_some_and(is_name) && !after.is_some_and(is_name)
                        })
                    };
                    assert!(found, "okno {window}: brak części {sel} w źródłach okna");
                    checked += 1;
                }
            }
        }
        assert!(checked > 50, "za mało sprawdzonych części: {checked}");
    }

    /// Pojemniki programu, z których szkielet skórki wyjmuje elementy (np. `#top`, `#bottom`), mają tylko
    /// miejsca szkieletu: inny element zostaje w pojemniku, pojemnik nie znika i w oknie zostaje puste pole
    /// (tak było z `#voice-preview` – wolne 120 px pod paskiem stanu rozmowy we wszystkich skórkach ze
    /// szkieletem). Nowy element w takim pojemniku = nowe miejsce w kontrakcie i w `defineSkeleton`.
    #[test]
    fn skeleton_containers_hold_only_slots() {
        const VOID: &[&str] = &[
            "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source",
            "track", "wbr",
        ];
        let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/ui");
        let c = contract();
        let mut checked = 0;
        for (name, t) in c.templates.iter().filter(|(_, t)| t.skeleton) {
            let html = std::fs::read_to_string(ui.join(&c.windows[&t.window].file)).unwrap();
            // Identyfikatory miejsc z opisów kontraktu: „… (#id…”.
            let slots: BTreeSet<&str> = t
                .slots
                .values()
                .filter_map(|d| {
                    let rest = &d[d.find("(#")? + 2..];
                    Some(&rest[..rest.find([')', ';'])?])
                })
                .collect();
            assert_eq!(
                slots.len(),
                t.slots.len(),
                "{name}: miejsce bez (#id) w opisie"
            );
            // Elementy pliku okna: (id, id rodzica; "" – <body> albo wyżej, "?" – rodzic bez id).
            let mut stack: Vec<(String, String)> = Vec::new();
            let mut elements: Vec<(String, String)> = Vec::new();
            let mut rest = html.as_str();
            while let Some(at) = rest.find('<') {
                rest = &rest[at..];
                if let Some(r) = rest.strip_prefix("<!--") {
                    rest = &r[r.find("-->").unwrap() + 3..];
                    continue;
                }
                // Koniec znacznika poza cudzysłowami.
                let mut quote = None;
                let end = rest
                    .char_indices()
                    .find(|&(_, ch)| match (quote, ch) {
                        (None, '"' | '\'') => {
                            quote = Some(ch);
                            false
                        }
                        (Some(q), _) if q == ch => {
                            quote = None;
                            false
                        }
                        (None, '>') => true,
                        _ => false,
                    })
                    .unwrap()
                    .0;
                let tag = &rest[1..end];
                rest = &rest[end + 1..];
                if tag.starts_with('!') {
                    continue;
                }
                let tag_name: String = tag
                    .trim_start_matches('/')
                    .chars()
                    .take_while(char::is_ascii_alphanumeric)
                    .collect();
                if tag.starts_with('/') {
                    let (open, _) = stack.pop().unwrap();
                    assert_eq!(open, tag_name, "{}: niedomknięty znacznik", t.window);
                    continue;
                }
                let id = tag
                    .split_once(" id=\"")
                    .map(|(_, r)| r[..r.find('"').unwrap()].to_string())
                    .unwrap_or_default();
                let parent = match stack.last() {
                    Some((_, p)) => p.clone(),
                    None => String::new(),
                };
                if tag_name == "script" {
                    rest = &rest[rest.find("</script>").unwrap() + 9..];
                    continue;
                }
                elements.push((id.clone(), parent));
                if !VOID.contains(&tag_name.as_str()) && !tag.ends_with('/') {
                    let own = match tag_name.as_str() {
                        "html" | "head" | "body" => String::new(),
                        _ if id.is_empty() => "?".to_string(),
                        _ => id,
                    };
                    stack.push((tag_name, own));
                }
            }
            let containers: BTreeSet<&str> = elements
                .iter()
                .filter(|(id, p)| slots.contains(id.as_str()) && !p.is_empty())
                .map(|(_, p)| p.as_str())
                .collect();
            for box_id in containers {
                for (id, _) in elements.iter().filter(|(_, p)| p == box_id) {
                    assert!(
                        slots.contains(id.as_str()),
                        "{name}: element {:?} w #{box_id} nie jest miejscem szkieletu – zostanie w pojemniku \
                         i pojemnik nie zniknie",
                        if id.is_empty() { "bez id" } else { id.as_str() }
                    );
                    checked += 1;
                }
            }
        }
        assert!(checked > 5, "za mało sprawdzonych elementów: {checked}");
    }

    #[test]
    fn authors_guide_lists_the_whole_contract() {
        let doc = include_str!("../../../docs/DODATKI.md");
        let c = contract();
        let names = c
            .windows
            .keys()
            .map(|w| format!("`{w}`"))
            .chain(
                c.parts
                    .values()
                    .flat_map(|p| p.keys().map(|k| format!("`{k}`"))),
            )
            .chain(c.states.keys().map(|k| format!("`{k}`")))
            .chain(c.variables.keys().map(|k| format!("`{k}`")))
            .chain(c.templates.keys().map(|k| format!("`{k}`")))
            .chain(c.icons.keys().map(|k| format!("`{k}`")));
        for n in names {
            assert!(doc.contains(&n), "docs/DODATKI.md nie wymienia {n}");
        }
    }

    #[test]
    fn selectors_skip_declarations_comments_and_attributes() {
        let css = "/* .nie */ .a, #b > .c:hover { color: #fff; background: url(x.png) }\n\
                   @media (pointer: coarse) { .d[data-x=\".e\"] { margin: 0.5em } }\n\
                   .f::before { content: \".g\" }";
        let got: Vec<String> = css_selectors(css).into_iter().collect();
        assert_eq!(got, ["#b", ".a", ".c", ".d", ".f"]);
    }

    #[test]
    fn builtin_skin_uses_only_the_contract() {
        let css = include_str!("../../../docs/przyklady/standard-2-6-modern/skin.css");
        assert_eq!(outside_contract(css), Vec::<String>::new());
        let css = include_str!("../../../docs/przyklady/nocny-granat/skin.css");
        assert_eq!(outside_contract(css), Vec::<String>::new());
    }

    #[test]
    fn foreign_parts_are_reported_but_skin_namespace_is_not() {
        assert_eq!(
            outside_contract(".contact, .moja-klasa, .sk-linia, .nick-7, .nick-x { }"),
            [".moja-klasa", ".nick-x"]
        );
    }
}
