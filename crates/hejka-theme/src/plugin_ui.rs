//! Wygląd okien wtyczki (od 0.9.20): kontrakt i domyślny wygląd z paczki wtyczki (sekcja `ui` na najwyższym
//! poziomie opisu – starszy program ją pomija) oraz część skórki dla okien wtyczek (sekcja `plugins`, też na
//! najwyższym poziomie, bo starszy program odrzuca nieznane pola w `skin`). Skórka nie musi znać
//! zainstalowanej wtyczki – z kontraktem łączy je dopiero [`style`].

use hejka_core::tr;
use std::collections::BTreeMap;

use hejka_core::plugin_ui::{self as ui, Contract, VarType, ViewUi};
use serde::{Deserialize, Serialize};

use crate::contract::TemplateSpec;
use crate::plugin_css::{self, Author, Sheet};
use crate::template::{self, Node, Piece};
use crate::{Error, Files, Manifest, data_uri, mime, zip::clean_path};

/// Najwięcej wtyczek w jednej skórce.
pub const MAX_PLUGINS: usize = 16;
/// Największy arkusz domyślny wtyczki i arkusz skórki dla okien wtyczki.
pub const MAX_CSS: usize = 64 * 1024;

fn bad(m: impl std::fmt::Display) -> Error {
    Error::Package(tr!("okna wtyczki: {error}", error = m))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawUi {
    contract: String,
    #[serde(default)]
    css: Option<String>,
    #[serde(default)]
    templates: BTreeMap<String, String>,
}

/// Kontrakt i domyślny wygląd okien wtyczki.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginUi {
    pub plugin: String,
    pub contract: Contract,
    /// Zmienne kontraktu z wartością domyślną (obrazki jako `url("data:…")`).
    defaults: Vec<(String, String)>,
    css: String,
    templates: BTreeMap<String, Node>,
}

impl PluginUi {
    /// Kontrakt do sprawdzania widoków.
    pub fn view_ui(&self) -> ViewUi {
        ViewUi {
            plugin: self.plugin.clone(),
            contract: self.contract.clone(),
        }
    }
}

fn read_text(files: &dyn Files, path: &str, max: usize) -> Result<(String, String), Error> {
    let path =
        clean_path(path).ok_or_else(|| bad(tr!("niedozwolona ścieżka „{path}”", path = path)))?;
    let bytes = files
        .read(&path, max)
        .ok_or_else(|| bad(tr!("brak pliku {path} albo jest za duży", path = path)))?;
    let text =
        String::from_utf8(bytes).map_err(|_| bad(tr!("{path} nie jest w UTF-8", path = path)))?;
    Ok((path, text))
}

fn dir_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(d, _)| d)
}

/// Obrazek zmiennej z paczki jako `url("data:…")`.
fn image_value(files: &dyn Files, path: &str, total: &mut usize) -> Result<String, Error> {
    let path =
        clean_path(path).ok_or_else(|| bad(tr!("niedozwolona ścieżka „{path}”", path = path)))?;
    let mime = mime(&path)
        .filter(|m| m.starts_with("image/"))
        .ok_or_else(|| bad(tr!("{path} nie jest obrazkiem", path = path)))?;
    let data = files
        .read(&path, crate::skin::MAX_IMAGE)
        .ok_or_else(|| bad(tr!("brak obrazka {path} albo jest za duży", path = path)))?;
    *total += data.len();
    if *total > crate::skin::MAX_IMAGES_TOTAL {
        return Err(bad(tr!("za dużo obrazków")));
    }
    Ok(format!("url(\"{}\")", data_uri(mime, &data)))
}

fn sheet(
    files: &dyn Files,
    path: &str,
    plugin: &str,
    author: Author,
    images: &mut usize,
) -> Result<Sheet, Error> {
    let (path, text) = read_text(files, path, MAX_CSS)?;
    let css = crate::skin::process_css(&text, dir_of(&path), files, images)?;
    plugin_css::check(&css, plugin, author).map_err(|e| bad(format!("{path}, {e}")))
}

/// Hook jako opis szablonu (ten sam sprawdzający co szablony skórek).
fn spec(h: &ui::Hook) -> TemplateSpec {
    TemplateSpec {
        window: "plugin-view".into(),
        markers: h.markers.clone(),
        slots: h.slots.clone(),
        actions: h.actions.clone(),
        required: h.required.clone(),
        ..TemplateSpec::default()
    }
}

/// Opis szablonu skórki, zanim znany jest kontrakt wtyczki: dowolne znaczniki, miejsca i akcje programu.
fn any_spec() -> TemplateSpec {
    let all = |l: &[&str]| l.iter().map(|s| ((*s).to_owned(), String::new())).collect();
    TemplateSpec {
        any_marker: true,
        slots: all(ui::SLOTS),
        actions: all(ui::ACTIONS),
        ..TemplateSpec::default()
    }
}

/// Sekcja `ui` opisu wtyczki; `None` – wtyczka bez kontraktu okien. Każdy błąd odrzuca paczkę.
pub(crate) fn load(m: &Manifest, files: &dyn Files) -> Result<Option<PluginUi>, Error> {
    let Some(raw) = m.section("ui") else {
        return Ok(None);
    };
    let raw: RawUi = serde_json::from_value(raw.clone())
        .map_err(|e| bad(tr!("część „ui”: {error}", error = e)))?;
    let (_, text) = read_text(files, &raw.contract, ui::MAX_BYTES)?;
    let contract = Contract::parse(text.as_bytes()).map_err(Error::Package)?;
    let mut images = 0;
    let mut defaults = Vec::new();
    for (name, v) in &contract.variables {
        let value = if v.kind == VarType::Image && v.default != "none" && !v.default.contains('(') {
            image_value(files, &v.default, &mut images)?
        } else {
            v.default.clone()
        };
        defaults.push((name.clone(), value));
    }
    let css = match &raw.css {
        None => String::new(),
        Some(path) => {
            let s = sheet(files, path, &m.id, Author::Plugin, &mut images)?;
            if let Some(p) = unknown(&s, &contract).first() {
                return Err(bad(tr!(
                    "arkusz używa {parts}, których nie ma w kontrakcie",
                    parts = p
                )));
            }
            s.css
        }
    };
    let mut templates = BTreeMap::new();
    for (hook, path) in &raw.templates {
        let h = contract.hooks.get(hook).ok_or_else(|| {
            bad(tr!(
                "szablon hooka „{hook}”, którego nie ma w kontrakcie",
                hook = hook
            ))
        })?;
        let (path, text) = read_text(files, path, template::MAX_BYTES)?;
        let tree = template::parse(&path, &text, &spec(h), files, dir_of(&path), &mut images)?;
        templates.insert(hook.clone(), tree);
    }
    Ok(Some(PluginUi {
        plugin: m.id.clone(),
        contract,
        defaults,
        css,
        templates,
    }))
}

/// Części i stany arkusza, których nie ma w kontrakcie (napisy do komunikatu).
fn unknown(s: &Sheet, c: &Contract) -> Vec<String> {
    let parts = s.parts.iter().filter(|p| !c.parts.contains_key(*p));
    let states = s.states.iter().filter(|p| !c.states.contains_key(*p));
    parts
        .map(|p| tr!("części „{part}”", part = p))
        .chain(states.map(|p| tr!("stanu „{state}”", state = p)))
        .collect()
}

// ------------------------------------------------------------------ skórka

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSkinPlugin {
    #[serde(default)]
    contract: Option<u32>,
    #[serde(default)]
    sheet: Option<String>,
    #[serde(default)]
    templates: BTreeMap<String, String>,
    #[serde(default)]
    variables: BTreeMap<String, String>,
}

/// Część skórki dla okien jednej wtyczki, sprawdzona bez jej kontraktu.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SkinPlugin {
    /// Wersja kontraktu, według której skórka powstała.
    pub contract: u32,
    pub(crate) variables: Vec<(String, String)>,
    pub(crate) sheet: Sheet,
    pub(crate) templates: BTreeMap<String, Node>,
}

/// Sekcja `plugins` opisu skórki; brak – pusto.
pub(crate) fn load_skin(
    m: &Manifest,
    files: &dyn Files,
    images: &mut usize,
) -> Result<BTreeMap<String, SkinPlugin>, Error> {
    let Some(raw) = m.section("plugins") else {
        return Ok(BTreeMap::new());
    };
    let raw: BTreeMap<String, RawSkinPlugin> = serde_json::from_value(raw.clone())
        .map_err(|e| bad(tr!("część „plugins”: {error}", error = e)))?;
    if raw.len() > MAX_PLUGINS {
        return Err(bad(tr!(
            "najwyżej {max} wtyczek w skórce",
            max = MAX_PLUGINS
        )));
    }
    let mut out = BTreeMap::new();
    for (id, r) in raw {
        if !crate::is_valid_id(&id) {
            return Err(bad(tr!(
                "zły identyfikator wtyczki „{id}”",
                id = crate::clean_text(&id, 64, false)
            )));
        }
        let contract = r.contract.unwrap_or(1);
        if contract == 0 {
            return Err(bad(tr!("{id}: „contract” – od 1", id = id)));
        }
        if r.variables.len() > ui::MAX_VARIABLES || r.templates.len() > ui::MAX_HOOKS {
            return Err(bad(tr!("{id}: za dużo zmiennych albo szablonów", id = id)));
        }
        let mut variables = Vec::new();
        for (name, value) in &r.variables {
            // Rodzaj zmiennej zna dopiero kontrakt – tu tylko bezpieczna postać; `url(plik)` to obrazek.
            let value = value.trim();
            let checked = match value.strip_prefix("url(").and_then(|v| v.strip_suffix(')')) {
                Some(path) => Some(image_value(
                    files,
                    path.trim().trim_matches(['"', '\'']),
                    images,
                )?),
                None => ui::check_value(VarType::Font, value),
            };
            match checked.filter(|_| ui::is_name(name)) {
                Some(v) => variables.push((name.clone(), v)),
                None => {
                    return Err(bad(tr!(
                        "{id}: zła zmienna „{name}”",
                        id = id,
                        name = crate::clean_text(name, 40, false)
                    )));
                }
            }
        }
        let sheet = match &r.sheet {
            Some(path) => sheet(files, path, &id, Author::Skin, images)?,
            None => Sheet::default(),
        };
        let mut templates = BTreeMap::new();
        for (hook, path) in &r.templates {
            if !ui::is_name(hook) {
                return Err(bad(tr!(
                    "{id}: zła nazwa hooka „{name}”",
                    id = id,
                    name = crate::clean_text(hook, 40, false)
                )));
            }
            let (path, text) = read_text(files, path, template::MAX_BYTES)?;
            let tree = template::parse(&path, &text, &any_spec(), files, dir_of(&path), images)?;
            templates.insert(hook.clone(), tree);
        }
        out.insert(
            id,
            SkinPlugin {
                contract,
                variables,
                sheet,
                templates,
            },
        );
    }
    Ok(out)
}

/// Czy drzewo szablonu pasuje do hooka: tylko jego znaczniki, miejsca i akcje, wszystkie wymagane.
fn fits(tree: &Node, h: &ui::Hook) -> Result<(), String> {
    fn pieces(l: &[Piece], h: &ui::Hook, used: &mut Vec<String>) -> Result<(), String> {
        for p in l {
            if let Piece::Marker { m } = p {
                if !h.markers.contains_key(m) {
                    return Err(tr!(
                        "nieznany znacznik {marker}",
                        marker = format!("{{{{{m}}}}}")
                    ));
                }
                used.push(m.clone());
            }
        }
        Ok(())
    }
    fn walk(n: &Node, h: &ui::Hook, used: &mut Vec<String>) -> Result<(), String> {
        match n {
            Node::Text { t } => pieces(t, h, used),
            Node::Slot { s } if h.slots.contains_key(s) => {
                used.push(s.clone());
                Ok(())
            }
            Node::Slot { s } => Err(tr!("nieznane miejsce „{slot}”", slot = s)),
            Node::Element { a, c, .. } => {
                for (name, v) in a {
                    pieces(v, h, used)?;
                    if name == "data-hk-action"
                        && !matches!(v.as_slice(), [Piece::Text(t)] if h.actions.contains_key(t))
                    {
                        return Err(tr!("nieznana akcja"));
                    }
                }
                c.iter().try_for_each(|x| walk(x, h, used))
            }
        }
    }
    let mut used = Vec::new();
    walk(tree, h, &mut used)?;
    match h.required.iter().find(|r| !used.contains(r)) {
        Some(r) => Err(tr!("brak wymaganego „{what}”", what = r)),
        None => Ok(()),
    }
}

/// Wygląd okien wtyczki dla programu: osobno arkusz wtyczki (przed skórką) i skórki (po niej).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PluginStyle {
    pub css: String,
    pub skin_css: String,
    /// Szablony hooków: ze skórki, a bez nich – domyślne wtyczki.
    pub templates: BTreeMap<String, Node>,
    pub default_templates: BTreeMap<String, Node>,
}

/// Łączy domyślny wygląd okien wtyczki z częścią bieżącej skórki. Zwraca też uwagi: czego ze skórki nie
/// użyto i dlaczego (ostrzeżenia w „Dodatkach”).
pub fn style(plugin: &PluginUi, skin: Option<&SkinPlugin>) -> (PluginStyle, Vec<String>) {
    let id = &plugin.plugin;
    let mut css = plugin_css::variables(id, Author::Plugin, &plugin.defaults);
    css.push_str(&plugin.css);
    let mut out = PluginStyle {
        css,
        default_templates: plugin.templates.clone(),
        ..PluginStyle::default()
    };
    let mut notes = Vec::new();
    let Some(s) = skin else {
        return (out, notes);
    };
    let c = &plugin.contract;
    if c.version > s.contract {
        notes.push(tr!("kontrakt okien wtyczki ma wersję {version}, a skórka zna {known} – część okien może mieć wygląd domyślny", version = c.version, known = s.contract));
    } else if c.version < s.contract {
        notes.push(tr!("skórka powstała dla nowszej wersji wtyczki (kontrakt okien {version}, zainstalowana ma {installed})", version = s.contract, installed = c.version));
    }
    let mut variables = Vec::new();
    for (name, value) in &s.variables {
        let ok = c.variables.get(name).is_some_and(|v| {
            if v.kind == VarType::Image {
                value.starts_with("url(") || value == "none"
            } else {
                ui::check_value(v.kind, value).is_some()
            }
        });
        if ok {
            variables.push((name.clone(), value.clone()));
        } else {
            notes.push(tr!(
                "zmienna „{name}” – nieznana albo innego rodzaju",
                name = name
            ));
        }
    }
    let mut unknown = unknown(&s.sheet, c);
    unknown.extend(s.sheet.outside.iter().map(|o| format!("„{o}”")));
    if !unknown.is_empty() {
        notes.push(tr!(
            "arkusz używa elementów spoza kontraktu okien: {parts}",
            parts = unknown[..unknown.len().min(8)].join(", ")
                + if unknown.len() > 8 { ", …" } else { "" }
        ));
    }
    out.skin_css = plugin_css::variables(id, Author::Skin, &variables);
    out.skin_css.push_str(&s.sheet.css);
    for (hook, tree) in &s.templates {
        match c.hooks.get(hook).map(|h| fits(tree, h)) {
            Some(Ok(())) => {
                out.templates.insert(hook.clone(), tree.clone());
            }
            Some(Err(e)) => notes.push(tr!("szablon „{hook}”: {error}", hook = hook, error = e)),
            None => notes.push(tr!(
                "szablon „{hook}”: wtyczka nie ma takiego hooka",
                hook = hook
            )),
        }
    }
    (out, notes)
}

/// Szablony skórki, których nie wolno zainstalować: kontrakt w tej samej wersji co wtyczka, a szablon
/// hooka do niego nie pasuje.
pub(crate) fn template_error(plugin: &PluginUi, skin: &SkinPlugin) -> Option<String> {
    if plugin.contract.version != skin.contract {
        return None;
    }
    skin.templates.iter().find_map(|(hook, tree)| {
        let e = fits(tree, plugin.contract.hooks.get(hook)?).err()?;
        Some(tr!(
            "szablon „{hook}” okien wtyczki „{plugin}”: {error}",
            hook = hook,
            plugin = plugin.plugin,
            error = e
        ))
    })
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

    const CONTRACT: &str = r##"{"version":2,"variables":{
        "row-bg":{"type":"color","default":"var(--hk-card)"},"gap":{"type":"length","default":"4px"},
        "logo":{"type":"image","default":"ui/logo.png"}},
        "parts":{"row":"Wiersz"},"states":{"active":""},
        "hooks":{"row":{"markers":{"label":"","badge":""},"slots":{"toggle":""},"actions":{"select":""},
        "required":["label"]}}}"##;

    fn files() -> Mem {
        let b = |s: &str| s.as_bytes().to_vec();
        Mem(HashMap::from([
            ("ui-contract.json", b(CONTRACT)),
            ("ui/logo.png", b"\x89PNG".to_vec()),
            (
                "ui/default.css",
                b("[data-hk-part=\"role.row\"] { padding: var(--px-role-gap) }"),
            ),
            (
                "ui/zla.css",
                b("[data-hk-part=\"role.inna\"] { padding: 0 }"),
            ),
            (
                "row.html",
                b("<div class=\"px-row\">{{label}}<hk-slot name=\"toggle\"></hk-slot></div>"),
            ),
            ("bez.html", b("<div>{{badge}}</div>")),
            ("obcy.html", b("<div>{{label}} {{inny}}</div>")),
            ("skrypt.html", b("<div><script>x</script></div>")),
            (
                "s.css",
                b(
                    "[data-hk-part=\"role.row\"][data-hk-state=\"active\"] { color: #ff0000 } .button { margin: 0 } [data-hk-part=\"role.stara\"] { margin: 0 }",
                ),
            ),
            ("http.css", b(".px-a { background: url(https://x/y.png) }")),
        ]))
    }

    fn plugin(ui: &str) -> Result<Option<PluginUi>, Error> {
        let json = format!(r#"{{"format":1,"kind":"plugin","id":"role","name":"R","ui":{ui}}}"#);
        load(&Manifest::parse(json.as_bytes()).unwrap(), &files())
    }

    fn skin(plugins: &str) -> Result<BTreeMap<String, SkinPlugin>, Error> {
        let json =
            format!(r#"{{"format":1,"kind":"skin","id":"s","name":"S","plugins":{plugins}}}"#);
        load_skin(&Manifest::parse(json.as_bytes()).unwrap(), &files(), &mut 0)
    }

    #[test]
    fn api3_ui_plugin_defaults() {
        let p = plugin(r#"{"contract":"ui-contract.json","css":"ui/default.css","templates":{"row":"row.html"}}"#)
            .unwrap()
            .unwrap();
        let (s, notes) = style(&p, None);
        assert!(notes.is_empty() && s.skin_css.is_empty() && s.templates.is_empty());
        assert!(s.css.starts_with(
            "[data-hk-plugin=\"role\"]{--px-role-gap:4px;--px-role-logo:url(\"data:image/png;"
        ));
        assert!(
            s.css
                .contains("[data-hk-plugin=\"role\"] [data-hk-part=\"role.row\"]{")
        );
        assert!(s.default_templates.contains_key("row"));
        for bad in [
            r#"{}"#,
            r#"{"contract":"brak.json"}"#,
            r#"{"contract":"../x.json"}"#,
            r#"{"contract":"ui-contract.json","css":"ui/zla.css"}"#,
            r#"{"contract":"ui-contract.json","templates":{"row":"bez.html"}}"#,
            r#"{"contract":"ui-contract.json","templates":{"inny":"row.html"}}"#,
            r#"{"contract":"ui-contract.json","script":"x.js"}"#,
        ] {
            assert!(plugin(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn api3_ui_skin_for_plugin() {
        let p = plugin(r#"{"contract":"ui-contract.json"}"#)
            .unwrap()
            .unwrap();
        let s = skin(
            r##"{"role":{"contract":2,"sheet":"s.css","templates":{"row":"row.html"},"variables":{"row-bg":"#102030","logo":"url(ui/logo.png)","gap":"szeroko","nowa":"1px"}},"brak":{"variables":{"a":"1px"}}}"##,
        )
        .unwrap();
        let (out, notes) = style(&p, s.get("role"));
        assert!(out.skin_css.contains("--px-role-row-bg:#102030;"));
        assert!(
            out.skin_css
                .contains("--px-role-logo:url(\"data:image/png;")
        );
        assert!(!out.skin_css.contains("szeroko") && !out.skin_css.contains("nowa"));
        assert!(out.templates.contains_key("row"));
        assert_eq!(notes.len(), 3, "{notes:?}");
        assert!(notes[2].contains("stara") && notes[2].contains(".button"));
        assert_eq!(template_error(&p, &s["role"]), None);
        // Szablon bez wymaganego znacznika i z nieznanym: odmowa przy tej samej wersji kontraktu, pominięcie w oknie.
        for file in ["bez.html", "obcy.html"] {
            let s = skin(&format!(
                r#"{{"role":{{"contract":2,"templates":{{"row":"{file}"}}}}}}"#
            ))
            .unwrap();
            assert!(template_error(&p, &s["role"]).is_some());
            let (out, notes) = style(&p, s.get("role"));
            assert!(out.templates.is_empty() && notes.len() == 1);
        }
        // Starszy kontrakt skórki: ostrzeżenie, bez odmowy.
        let s =
            skin(r#"{"role":{"contract":1,"templates":{"row":"bez.html","dawny":"row.html"}}}"#)
                .unwrap();
        assert_eq!(template_error(&p, &s["role"]), None);
        assert_eq!(style(&p, s.get("role")).1.len(), 3);
        for bad in [
            r#"{"../x":{}}"#,
            r#"{"role":{"contract":0}}"#,
            r#"{"role":{"sheet":"http.css"}}"#,
            r#"{"role":{"templates":{"row":"skrypt.html"}}}"#,
            r#"{"role":{"variables":{"a":"red;color:blue"}}}"#,
            r#"{"role":{"variables":{"--hk-bg":"red"}}}"#,
            r#"{"role":{"variables":{"a":"url(https://x/y.png)"}}}"#,
            r#"{"role":{"js":"x"}}"#,
        ] {
            assert!(skin(bad).is_err(), "{bad}");
        }
    }
}
