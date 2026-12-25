//! Katalog dodatków (`addons/` w katalogu danych): lista, instalacja z paczki `.hjk`,
//! usuwanie i wczytywanie skórek, emotikon i dźwięków. Pliki z dysku są tak samo obce jak
//! paczka – przy każdym wczytaniu przechodzą tę samą walidację.
//!
//! Instalacja jest atomowa: pliki trafiają do katalogu tymczasowego (z `fsync`), dodatek
//! jest z niego wczytywany na próbę i dopiero wtedy katalog zastępuje poprzednią wersję
//! przez `rename`. Uszkodzona paczka nie zmienia zainstalowanego dodatku.

use hejka_core::tr;
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::emoticons::{self, Emoticon};
use crate::plugin::{self, Permission, Plugin};
use crate::skin::{self, Style};
use crate::sounds;
use crate::zip::{self, clean_path};
use crate::{
    Error, Files, Kind, MANIFEST, MAX_MANIFEST_BYTES, MAX_PACKAGE_BYTES, Manifest, bundled,
};

/// Przedrostek katalogów roboczych instalacji (pomijane na liście, sprzątane przy starcie).
const WORK_PREFIX: &str = ".work-";

/// Dodatek na liście (zainstalowany albo wbudowany) i w oknie instalatora.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AddonInfo {
    pub kind: Kind,
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub license: String,
    /// Wbudowany – nie da się go usunąć.
    pub builtin: bool,
    /// Uprawnienia, o które prosi wtyczka (inne rodzaje – pusto).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub permissions: Vec<Permission>,
    /// Wtyczka protokołowa: nazwa sieci.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub protocol: Option<String>,
    /// Wtyczka protokołowa: adresy, z którymi może się łączyć (opis dla użytkownika).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub network: Vec<String>,
    /// Wtyczka z uprawnieniem `http`: hosty, z których może pobierać (`https`; host z `plain`
    /// opisany dopiskiem o pobieraniu bez szyfrowania).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub http: Vec<String>,
    /// Powód prośby o położenie użytkownika (`location`, od 0.9.25); `None` – wtyczka o nie nie prosi.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// Wtyczka z własnymi odnośnikami w treści (`plugin.links`, API 3): „wzorzec → adres”.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<String>,
    /// Wtyczka z rozszerzeniami XMPP (`plugin.xmpp.namespaces`, API 3): przestrzenie nazw.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub xmpp: Vec<String>,
    /// Ostrzeżenia, które nie blokują instalacji (np. części skórki spoza kontraktu).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
    /// Uszkodzony dodatek na dysku – komunikat; taki dodatek nie jest używany.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Skórka: rodzaje zrzutów podglądu w paczce (`list`, `chat`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub previews: Vec<String>,
    /// Skórka: polecane zestawy emotikon i dźwięków (`skin.suggests`).
    #[serde(skip_serializing_if = "skin::Suggests::is_empty")]
    pub suggests: skin::Suggests,
    /// Wtyczka: kontrakt okien (sekcja `ui`, od 0.9.20) – strona „Dla twórców skórek”.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ui: Option<hejka_core::plugin_ui::Contract>,
}

impl AddonInfo {
    fn from_manifest(m: &Manifest) -> Self {
        Self {
            kind: m.kind,
            id: m.id.clone(),
            name: m.name.clone(),
            version: m.version.clone(),
            author: m.author.clone(),
            description: m.description.clone(),
            license: m.license.clone(),
            builtin: false,
            permissions: Vec::new(),
            protocol: None,
            network: Vec::new(),
            http: Vec::new(),
            location: None,
            links: Vec::new(),
            xmpp: Vec::new(),
            warnings: Vec::new(),
            error: None,
            previews: Vec::new(),
            suggests: skin::Suggests::default(),
            ui: None,
        }
    }

    /// Opis z wynikiem próbnego wczytania (błąd albo uprawnienia wtyczki); `lib` – zainstalowane wtyczki,
    /// z których kontraktami porównuje się skórkę.
    fn checked(m: &Manifest, files: &dyn Files, lib: Option<&Library>) -> Self {
        let mut info = Self::from_manifest(m);
        if m.kind == Kind::Plugin {
            match plugin::load(m, files) {
                Ok((p, _)) => {
                    info.ui = crate::plugin_ui::load(m, files)
                        .ok()
                        .flatten()
                        .map(|u| u.contract);
                    info.permissions = p.permissions;
                    info.links = p.links.iter().map(|l| l.label()).collect();
                    info.xmpp = p.xmpp.clone();
                    info.location = p.location.clone();
                    // Host z „plain” – opis mówi wprost o pobieraniu bez szyfrowania.
                    info.http = p
                        .http
                        .into_iter()
                        .map(|h| {
                            if p.http_plain.contains(&h) {
                                tr!("{h} (także bez szyfrowania – http)", h = h)
                            } else {
                                h
                            }
                        })
                        .collect();
                    // Własne nagłówki żądań (`plugin.headers`) – instalator pokazuje je przy
                    // hostach HTTP, którym wtyczka może je wysłać.
                    if !p.headers.is_empty() {
                        info.http.push(tr!(
                            "własne nagłówki żądań: {headers}",
                            headers = p.headers.join(", ")
                        ));
                    }
                    if let Some(proto) = p.protocol {
                        info.network = proto.network.iter().map(|t| t.label()).collect();
                        info.network.extend(crate::plugin::lan_label(&proto.lan));
                        info.protocol = Some(proto.name);
                    }
                }
                Err(e) => info.error = Some(e.to_string()),
            }
        } else if m.kind == Kind::Skin {
            match skin::load(m, files) {
                Ok(style) => {
                    info.warnings = skin_warnings(&style);
                    if let Some(lib) = lib {
                        info.warnings.extend(lib.plugin_warnings(&style));
                    }
                    info.previews = style.previews.into_keys().collect();
                    info.suggests = style.suggests;
                }
                Err(e) => info.error = Some(e.to_string()),
            }
        } else {
            info.error = check(m, files).err().map(|e| e.to_string());
        }
        info
    }

    fn builtin(kind: Kind) -> Self {
        Self {
            kind,
            id: "standard".into(),
            name: tr!("Standardowy"),
            version: env!("CARGO_PKG_VERSION").into(),
            author: "Hejka IM".into(),
            description: match kind {
                Kind::Skin => tr!(
                    "Wygląd domyślny programu: kompozycja Standard „2.6-modern” \
                     (granatowe tło, złote akcenty, karty z gradientem; na ekranach dotykowych \
                     dymki i większe pola)."
                ),
                Kind::Emoticons => tr!("Emotki ze znaków Unicode."),
                Kind::Sounds => tr!("Krótkie tony syntezowane przez program."),
                Kind::Plugin => String::new(),
            },
            license: "GPL-3.0-or-later".into(),
            builtin: true,
            permissions: Vec::new(),
            protocol: None,
            network: Vec::new(),
            http: Vec::new(),
            location: None,
            links: Vec::new(),
            xmpp: Vec::new(),
            warnings: Vec::new(),
            error: None,
            previews: Vec::new(),
            suggests: skin::Suggests::default(),
            ui: None,
        }
    }
}

/// Ostrzeżenia instalatora dla skórki.
fn skin_warnings(style: &Style) -> Vec<String> {
    let n = style.outside_contract.len();
    if n == 0 {
        return Vec::new();
    }
    let list: Vec<&str> = style
        .outside_contract
        .iter()
        .take(8)
        .map(String::as_str)
        .collect();
    vec![tr!(
        "Skórka używa części spoza kontraktu skórek ({count}: {list}) – mogą przestać działać po aktualizacji programu.",
        count = n,
        list = list.join(", ") + if n > list.len() { ", …" } else { "" }
    )]
}

/// Wczytana i sprawdzona paczka `.hjk`.
#[derive(Debug, Clone)]
pub struct Package {
    pub manifest: Manifest,
    files: BTreeMap<String, Vec<u8>>,
}

impl Files for Package {
    fn read(&self, path: &str, max: usize) -> Option<Vec<u8>> {
        let path = clean_path(path)?;
        self.files.get(&path).filter(|d| d.len() <= max).cloned()
    }

    fn starts_with(&self, path: &str, max: usize, head: &[u8]) -> bool {
        clean_path(path)
            .and_then(|p| self.files.get(&p))
            .is_some_and(|d| d.len() <= max && d.starts_with(head))
    }

    fn list(&self, dir: &str) -> Vec<String> {
        crate::list_names(self.files.keys().map(String::as_str), dir)
    }
}

impl Package {
    /// Paczka z bajtów pliku `.hjk`. Opis może leżeć w korzeniu archiwum albo w jedynym
    /// katalogu najwyższego poziomu (spakowany katalog dodatku).
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > MAX_PACKAGE_BYTES {
            return Err(Error::Package(tr!(
                "paczka jest za duża (najwięcej {max} MiB)",
                max = MAX_PACKAGE_BYTES / 1024 / 1024
            )));
        }
        let entries = zip::read(bytes)?;
        let mut files: BTreeMap<String, Vec<u8>> =
            entries.into_iter().map(|e| (e.path, e.data)).collect();
        if !files.contains_key(MANIFEST) {
            let top: Vec<&str> = files
                .keys()
                .map(|p| p.split('/').next().unwrap_or(""))
                .collect();
            let first = top.first().copied().unwrap_or("").to_owned();
            let prefix = format!("{first}/");
            if !first.is_empty()
                && files.keys().all(|p| p.starts_with(&prefix))
                && files.contains_key(&format!("{prefix}{MANIFEST}"))
            {
                files = files
                    .into_iter()
                    .map(|(p, d)| (p[prefix.len()..].to_owned(), d))
                    .collect();
            }
        }
        let manifest = files
            .get(MANIFEST)
            .ok_or_else(|| Error::Package(tr!("w paczce nie ma pliku {file}", file = MANIFEST)))
            .and_then(|b| Manifest::parse(b))?;
        let pkg = Self { manifest, files };
        check(&pkg.manifest, &pkg)?;
        crate::lang::check(&pkg.manifest, &pkg, check)?;
        Ok(pkg)
    }

    pub fn info(&self) -> AddonInfo {
        AddonInfo::checked(&self.localized(), self, None)
    }

    /// Opis w bieżącym języku programu.
    fn localized(&self) -> Manifest {
        crate::lang::localized(self.manifest.clone(), self)
    }

    /// Liczba plików i ich łączny rozmiar.
    pub fn size(&self) -> (usize, usize) {
        (self.files.len(), self.files.values().map(Vec::len).sum())
    }
}

/// Wczytuje dodatek na próbę – sprawdza część opisu zależną od rodzaju i wszystkie pliki.
fn check(m: &Manifest, files: &dyn Files) -> Result<(), Error> {
    match m.kind {
        Kind::Skin => skin::load(m, files).map(|_| ()),
        Kind::Emoticons => emoticons::load(m, files).map(|_| ()),
        Kind::Sounds => sounds::load(m, files).map(|_| ()),
        Kind::Plugin => plugin::load(m, files).map(|_| ()),
    }
}

/// Pliki dodatku w katalogu na dysku; dowiązania symboliczne i pliki ponad limit pomijane.
struct DirFiles(PathBuf);

impl Files for DirFiles {
    fn read(&self, path: &str, max: usize) -> Option<Vec<u8>> {
        let path = self.0.join(clean_path(path)?);
        let meta = fs::symlink_metadata(&path).ok()?;
        if !meta.is_file() || meta.len() > max as u64 {
            return None;
        }
        let data = fs::read(&path).ok()?;
        (data.len() <= max).then_some(data)
    }

    fn starts_with(&self, path: &str, max: usize, head: &[u8]) -> bool {
        let Some(path) = clean_path(path).map(|p| self.0.join(p)) else {
            return false;
        };
        if !fs::symlink_metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= max as u64) {
            return false;
        }
        let mut start = vec![0; head.len()];
        fs::File::open(&path).is_ok_and(|mut f| f.read_exact(&mut start).is_ok()) && start == head
    }

    fn list(&self, dir: &str) -> Vec<String> {
        let Some(root) = clean_path(dir).map(|p| self.0.join(p)) else {
            return Vec::new();
        };
        // `file_type` nie idzie za dowiązaniem – zostają zwykłe pliki i katalogi.
        let entries = |dir: &Path| -> Vec<(String, fs::FileType)> {
            fs::read_dir(dir)
                .into_iter()
                .flatten()
                .flatten()
                .take(crate::zip::MAX_ENTRIES)
                .filter_map(|e| Some((e.file_name().into_string().ok()?, e.file_type().ok()?)))
                .collect()
        };
        if !fs::symlink_metadata(&root).is_ok_and(|m| m.is_dir()) {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (name, kind) in entries(&root) {
            if kind.is_file() {
                out.push(name);
            } else if kind.is_dir() {
                out.extend(
                    entries(&root.join(&name))
                        .into_iter()
                        .filter(|(_, k)| k.is_file())
                        .map(|(f, _)| format!("{name}/{f}")),
                );
            }
        }
        out.sort();
        out.truncate(crate::zip::MAX_ENTRIES);
        out
    }
}

/// Dodatek w katalogu roboczym autora (narzędzia SDK) – sprawdzany jak zainstalowany.
fn open_dir(dir: &Path, kind: Kind) -> Result<(Manifest, DirFiles), Error> {
    let files = DirFiles(dir.to_path_buf());
    let bytes = files.read(MANIFEST, MAX_MANIFEST_BYTES).ok_or_else(|| {
        Error::Package(tr!(
            "brak pliku {file} w {path}",
            file = MANIFEST,
            path = dir.display()
        ))
    })?;
    let m = Manifest::parse(&bytes)?;
    if m.kind != kind {
        return Err(Error::Package(tr!(
            "{path}: inny rodzaj dodatku",
            path = dir.display()
        )));
    }
    Ok((m, files))
}

/// Kontrakt okien i wygląd domyślny wtyczki z katalogu roboczego autora.
pub fn plugin_ui_from_dir(dir: &Path) -> Result<Option<crate::plugin_ui::PluginUi>, Error> {
    let (m, files) = open_dir(dir, Kind::Plugin)?;
    crate::plugin_ui::load(&m, &files)
}

/// Skórka z katalogu roboczego autora.
pub fn skin_from_dir(dir: &Path) -> Result<Style, Error> {
    let (m, files) = open_dir(dir, Kind::Skin)?;
    skin::load(&m, &files)
}

/// Katalog dodatków.
#[derive(Debug, Clone)]
pub struct Library {
    root: PathBuf,
}

fn io(e: std::io::Error, path: &Path) -> Error {
    Error::Io(format!("{}: {e}", path.display()))
}

impl Library {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn kind_dir(&self, kind: Kind) -> PathBuf {
        self.root.join(kind.dir())
    }

    /// Usuwa pozostałości przerwanych instalacji.
    pub fn cleanup(&self) {
        for kind in Kind::ALL {
            let Ok(dir) = fs::read_dir(self.kind_dir(kind)) else {
                continue;
            };
            for e in dir.flatten() {
                if e.file_name().to_string_lossy().starts_with(WORK_PREFIX) {
                    let _ = fs::remove_dir_all(e.path());
                }
            }
        }
    }

    /// Opis zainstalowanego dodatku (sprawdzony, także jego pliki).
    fn load_manifest(&self, kind: Kind, id: &str) -> Result<(Manifest, DirFiles), Error> {
        if !crate::is_valid_id(id) {
            return Err(Error::NotFound);
        }
        let dir = self.kind_dir(kind).join(id);
        if !fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
            return Err(Error::NotFound);
        }
        let files = DirFiles(dir);
        let bytes = files
            .read(MANIFEST, MAX_MANIFEST_BYTES)
            .ok_or_else(|| Error::Package(tr!("brak pliku {file}", file = MANIFEST)))?;
        let m = Manifest::parse(&bytes)?;
        if m.kind != kind || m.id != id {
            return Err(Error::Package(tr!(
                "rodzaj albo identyfikator w opisie nie zgadza się z katalogiem"
            )));
        }
        Ok((crate::lang::localized(m, &files), files))
    }

    /// Dodatki danego rodzaju: najpierw wbudowany, potem zainstalowane według nazwy.
    pub fn list(&self, kind: Kind) -> Vec<AddonInfo> {
        let mut out = Vec::new();
        if let Ok(dir) = fs::read_dir(self.kind_dir(kind)) {
            for e in dir.flatten().take(1000) {
                let name = e.file_name().to_string_lossy().into_owned();
                if !crate::is_valid_id(&name) || (kind.has_builtin() && name == "standard") {
                    continue;
                }
                // Kopia skórki wbudowanej – na liście tylko w tej samej albo nowszej wersji (inaczej wbudowana).
                if kind == Kind::Skin
                    && bundled::contains(&name)
                    && self.installed_override(&name).is_none()
                {
                    continue;
                }
                let info = match self.load_manifest(kind, &name) {
                    Ok((m, files)) => AddonInfo::checked(&m, &files, Some(self)),
                    Err(Error::NotFound) => continue,
                    Err(e) => AddonInfo {
                        kind,
                        id: name.clone(),
                        name,
                        version: String::new(),
                        author: String::new(),
                        description: String::new(),
                        license: String::new(),
                        builtin: false,
                        permissions: Vec::new(),
                        protocol: None,
                        network: Vec::new(),
                        http: Vec::new(),
                        location: None,
                        links: Vec::new(),
                        xmpp: Vec::new(),
                        warnings: Vec::new(),
                        error: Some(e.to_string()),
                        previews: Vec::new(),
                        suggests: skin::Suggests::default(),
                        ui: None,
                    },
                };
                out.push(info);
            }
        }
        if kind == Kind::Skin {
            for id in bundled::ids() {
                if self.installed_override(id).is_some() {
                    continue;
                }
                let mut info = match bundled::skin(id) {
                    Some(Ok((m, files))) => AddonInfo::checked(&m, &files, Some(self)),
                    Some(Err(e)) => {
                        let mut info = AddonInfo::builtin(kind);
                        info.id = id.to_owned();
                        info.name = id.to_owned();
                        info.description = String::new();
                        info.error = Some(e.to_string());
                        info
                    }
                    None => continue,
                };
                info.builtin = true;
                out.push(info);
            }
        }
        out.sort_by_key(|a| a.name.to_lowercase());
        if kind.has_builtin() {
            let mut info = AddonInfo::builtin(kind);
            if kind == Kind::Skin {
                info.previews = skin::builtin()
                    .map(|s| s.previews.into_keys().collect())
                    .unwrap_or_default();
            }
            out.insert(0, info);
        }
        out
    }

    /// Czy dodatek jest zainstalowany (albo wbudowany).
    pub fn exists(&self, kind: Kind, id: &str) -> bool {
        (kind.has_builtin() && id == "standard")
            || (kind == Kind::Skin && bundled::contains(id))
            || self.load_manifest(kind, id).is_ok()
    }

    /// Zainstalowana kopia skórki wbudowanej `id` w tej samej albo nowszej wersji (wtedy jej używamy).
    fn installed_override(&self, id: &str) -> Option<(Manifest, DirFiles)> {
        let (m, files) = self.load_manifest(Kind::Skin, id).ok()?;
        let builtin = bundled::version(id)?;
        (!bundled::is_newer(&builtin, &m.version)).then_some((m, files))
    }

    /// Opis i pliki skórki do użycia: nowsza zainstalowana kopia, wbudowana albo zainstalowana.
    fn skin_source(&self, id: &str) -> Result<(Manifest, Box<dyn Files>), Error> {
        if bundled::contains(id) {
            if let Some((m, files)) = self.installed_override(id) {
                return Ok((m, Box::new(files)));
            }
            if let Some(found) = bundled::skin(id) {
                let (m, files) = found?;
                return Ok((m, Box::new(files)));
            }
        }
        let (m, files) = self.load_manifest(Kind::Skin, id)?;
        Ok((m, Box::new(files)))
    }

    /// Instaluje paczkę (zastępuje poprzednią wersję dodatku o tym samym identyfikatorze).
    pub fn install(&self, pkg: &Package) -> Result<AddonInfo, Error> {
        let m = &pkg.manifest;
        if m.id == "standard" {
            return Err(Error::Package(tr!(
                "identyfikator „standard” jest zarezerwowany dla dodatków wbudowanych"
            )));
        }
        if m.kind == Kind::Skin
            && let Some(builtin) = bundled::version(&m.id)
            && bundled::is_newer(&builtin, &m.version)
        {
            return Err(Error::Package(tr!(
                "skórka „{name}” jest wbudowana w program w nowszej wersji {builtin}",
                name = m.name,
                builtin = builtin
            )));
        }
        if m.kind == Kind::Skin {
            for (id, part) in &skin::load(m, pkg)?.plugins {
                if let Ok(Some(ui)) = self.plugin_ui(id)
                    && let Some(e) = crate::plugin_ui::template_error(&ui, part)
                {
                    return Err(Error::Package(e));
                }
            }
        }
        let kind_dir = self.kind_dir(m.kind);
        fs::create_dir_all(&kind_dir).map_err(|e| io(e, &kind_dir))?;
        let stamp = format!(
            "{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        let work = kind_dir.join(format!("{WORK_PREFIX}{}-{stamp}", m.id));
        let result = self.install_into(pkg, &work, &kind_dir, &stamp);
        if result.is_err() {
            let _ = fs::remove_dir_all(&work);
        }
        result
    }

    fn install_into(
        &self,
        pkg: &Package,
        work: &Path,
        kind_dir: &Path,
        stamp: &str,
    ) -> Result<AddonInfo, Error> {
        let m = &pkg.manifest;
        fs::create_dir_all(work).map_err(|e| io(e, work))?;
        for (rel, data) in &pkg.files {
            let path = work.join(rel);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|e| io(e, parent))?;
            }
            let mut f = fs::File::create(&path).map_err(|e| io(e, &path))?;
            f.write_all(data).map_err(|e| io(e, &path))?;
            f.sync_all().map_err(|e| io(e, &path))?;
        }
        // Próba wczytania z dysku – tak, jak dodatek będzie używany.
        check(m, &DirFiles(work.to_path_buf()))?;
        let target = kind_dir.join(&m.id);
        let old = kind_dir.join(format!("{WORK_PREFIX}old-{}-{stamp}", m.id));
        let had_old = target.exists();
        if had_old {
            fs::rename(&target, &old).map_err(|e| io(e, &target))?;
        }
        if let Err(e) = fs::rename(work, &target) {
            if had_old {
                let _ = fs::rename(&old, &target);
            }
            return Err(io(e, &target));
        }
        if had_old {
            let _ = fs::remove_dir_all(&old);
        }
        if let Ok(d) = fs::File::open(kind_dir) {
            let _ = d.sync_all();
        }
        Ok(AddonInfo::checked(m, &DirFiles(target), Some(self)))
    }

    /// Usuwa zainstalowany dodatek.
    pub fn remove(&self, kind: Kind, id: &str) -> Result<(), Error> {
        if id == "standard" {
            return Err(Error::Package(tr!("dodatku wbudowanego nie można usunąć")));
        }
        if !crate::is_valid_id(id) {
            return Err(Error::NotFound);
        }
        let dir = self.kind_dir(kind).join(id);
        if !fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
            if kind == Kind::Skin && bundled::contains(id) {
                return Err(Error::Package(tr!("skórki wbudowanej nie można usunąć")));
            }
            return Err(Error::NotFound);
        }
        // Najpierw zmiana nazwy (atomowo znika z listy), potem usunięcie plików.
        let gone = self.kind_dir(kind).join(format!("{WORK_PREFIX}rm-{id}"));
        let _ = fs::remove_dir_all(&gone);
        fs::rename(&dir, &gone).map_err(|e| io(e, &dir))?;
        let _ = fs::remove_dir_all(&gone);
        Ok(())
    }

    /// Skórka do nałożenia.
    pub fn skin(&self, id: &str) -> Result<Style, Error> {
        if id == skin::BUILTIN {
            return skin::builtin();
        }
        let (m, files) = self.skin_source(id)?;
        skin::load_installed(&m, files.as_ref())
    }

    /// Zrzut podglądu skórki (`kind` – `list` albo `chat`) jako adres `data:`; `None` – skórka
    /// go nie ma. Plik sprawdzany przy każdym odczycie (sygnatura obrazka, limit rozmiaru).
    pub fn skin_preview(&self, id: &str, kind: &str) -> Result<Option<String>, Error> {
        if id == skin::BUILTIN {
            return skin::builtin_preview(kind);
        }
        let (m, files) = self.skin_source(id)?;
        let style = skin::load_installed(&m, files.as_ref())?;
        style
            .previews
            .get(kind)
            .map(|path| skin::preview(files.as_ref(), path))
            .transpose()
    }

    /// Ekran powitalny skórki (`None` – skórka go nie ma; wbudowana – nie ma).
    pub fn skin_splash(&self, id: &str) -> Result<Option<crate::splash::SplashView>, Error> {
        if id == skin::BUILTIN {
            return Ok(None);
        }
        let (m, files) = self.skin_source(id)?;
        let style = skin::load_installed(&m, files.as_ref())?;
        style
            .splash
            .map(|s| crate::splash::view(&s, files.as_ref()))
            .transpose()
    }

    /// Zestaw emotikon.
    pub fn emoticons(&self, id: &str) -> Result<Vec<Emoticon>, Error> {
        if id == emoticons::BUILTIN {
            return Ok(emoticons::builtin());
        }
        let (m, files) = self.load_manifest(Kind::Emoticons, id)?;
        emoticons::load(&m, &files)
    }

    /// Wtyczka: opis, część wtyczki i skrypt (sprawdzone przy każdym wczytaniu).
    pub fn plugin(&self, id: &str) -> Result<(Manifest, Plugin, String), Error> {
        let (m, files) = self.load_manifest(Kind::Plugin, id)?;
        let (p, source) = plugin::load(&m, &files)?;
        Ok((m, p, source))
    }

    /// Opisy sieci sprawnych wtyczek protokołowych (identyfikator, opis), w kolejności [`Library::list`]; każda
    /// wtyczka wczytana raz. Drugi wynik – `false`, gdy którejś wtyczki nie dało się wczytać (wynik nie nadaje
    /// się do zapamiętania: błąd odczytu mógł być chwilowy).
    pub fn protocols(&self) -> (Vec<(String, plugin::Protocol)>, bool) {
        let mut found = Vec::new();
        let mut complete = true;
        let ids = fs::read_dir(self.kind_dir(Kind::Plugin))
            .into_iter()
            .flat_map(|dir| dir.flatten().take(1000))
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|id| crate::is_valid_id(id));
        for id in ids {
            match self.plugin(&id) {
                Ok((m, p, _)) => {
                    if let Some(proto) = p.protocol {
                        found.push((m.name.to_lowercase(), id, proto));
                    }
                }
                Err(Error::NotFound) => {}
                Err(_) => complete = false,
            }
        }
        found.sort_by(|a, b| a.0.cmp(&b.0));
        let list = found.into_iter().map(|(_, id, p)| (id, p)).collect();
        (list, complete)
    }

    /// Katalog bieżącego języka programu z paczki wtyczki (sekcja `languages`, od 0.9.29).
    pub fn plugin_texts(&self, id: &str) -> Option<serde_json::Value> {
        let (m, files) = self.load_manifest(Kind::Plugin, id).ok()?;
        crate::lang::texts(&m, &files)
    }

    /// Wtyczka protokołowa: ikony stanów sieci, stan → (typ MIME, bajty); sprawdzone jak przy
    /// instalacji.
    pub fn plugin_icons(
        &self,
        id: &str,
    ) -> Result<std::collections::BTreeMap<String, (&'static str, Vec<u8>)>, Error> {
        let (m, files) = self.load_manifest(Kind::Plugin, id)?;
        plugin::load_icons(&m, &files)
    }

    /// Ikony wtyczki z `plugin.icons` (API 3): nazwa → (typ MIME, bajty).
    pub fn plugin_own_icons(
        &self,
        id: &str,
    ) -> Result<std::collections::BTreeMap<String, (&'static str, Vec<u8>)>, Error> {
        let (m, files) = self.load_manifest(Kind::Plugin, id)?;
        plugin::load_own_icons(&m, &files)
    }

    /// Kontrakt okien i wygląd domyślny wtyczki (sekcja `ui`, od 0.9.20); `None` – wtyczka go nie ma.
    pub fn plugin_ui(&self, id: &str) -> Result<Option<crate::plugin_ui::PluginUi>, Error> {
        let (m, files) = self.load_manifest(Kind::Plugin, id)?;
        crate::plugin_ui::load(&m, &files)
    }

    /// Opis paczki z uwagami o oknach zainstalowanych wtyczek (instalator).
    pub fn package_info(&self, pkg: &Package) -> AddonInfo {
        AddonInfo::checked(&pkg.localized(), pkg, Some(self))
    }

    /// Czego skórka nie zmieni w oknach zainstalowanych wtyczek; wtyczka, której nie ma, jest pomijana.
    fn plugin_warnings(&self, style: &Style) -> Vec<String> {
        let mut out = Vec::new();
        for (id, part) in &style.plugins {
            if let Ok(Some(ui)) = self.plugin_ui(id) {
                let (_, notes) = crate::plugin_ui::style(&ui, Some(part));
                out.extend(
                    notes
                        .iter()
                        .map(|n| tr!("Okna wtyczki „{plugin}”: {notes}.", plugin = id, notes = n)),
                );
            }
        }
        out
    }

    /// Wtyczka WASM: opis, część wtyczki i bajty modułu.
    pub fn plugin_module(&self, id: &str) -> Result<(Manifest, Plugin, Vec<u8>), Error> {
        let (m, files) = self.load_manifest(Kind::Plugin, id)?;
        let (p, module) = plugin::load_module(&m, &files)?;
        Ok((m, p, module))
    }

    /// Dźwięki skórki (`skin.sound_set`, zdarzenie → `data:`); skórka bez nich i wbudowana – pusto.
    pub fn skin_sounds(&self, id: &str) -> Result<BTreeMap<String, String>, Error> {
        if id == skin::BUILTIN {
            return Ok(BTreeMap::new());
        }
        let (m, files) = self.skin_source(id)?;
        let style = skin::load_installed(&m, files.as_ref())?;
        match style.sound_set {
            Some(dir) => sounds::load_dir(files.as_ref(), &dir),
            None => Ok(BTreeMap::new()),
        }
    }

    /// Zestaw dźwięków (zdarzenie → `data:`); wbudowany – pusty (tony syntezowane w oknie).
    pub fn sounds(&self, id: &str) -> Result<BTreeMap<String, String>, Error> {
        if id == sounds::BUILTIN {
            return Ok(BTreeMap::new());
        }
        let (m, files) = self.load_manifest(Kind::Sounds, id)?;
        sounds::load(&m, &files)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "hejka-theme-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    const SKIN: &[u8] =
        br##"{"format":1,"kind":"skin","id":"granat","name":"Granat","version":"1.0",
        "skin":{"variables":{"--hk-bg":"#102030"},"stylesheet":"css/skin.css"}}"##;

    fn skin_zip(css: &[u8]) -> Vec<u8> {
        zip::write(
            &[
                ("granat/addon.json", SKIN),
                ("granat/css/skin.css", css),
                ("granat/css/tlo.png", b"PNG"),
            ],
            true,
        )
    }

    #[test]
    fn install_list_load_remove() {
        let lib = Library::new(temp("cycle"));
        let pkg = Package::read(&skin_zip(b"body{background:url(tlo.png)}")).unwrap();
        assert_eq!(pkg.info().name, "Granat");
        let builtin = 1 + bundled::ids().count();
        lib.install(&pkg).unwrap();
        let list = lib.list(Kind::Skin);
        assert_eq!(list.len(), builtin + 1);
        assert!(list[0].builtin && list[0].id == "standard");
        let granat = list.iter().find(|a| a.id == "granat").unwrap();
        assert!(!granat.builtin && granat.error.is_none());
        let style = lib.skin("granat").unwrap();
        assert!(style.css.contains("data:image/png"));
        // Ponowna instalacja zastępuje poprzednią.
        lib.install(&pkg).unwrap();
        assert_eq!(lib.list(Kind::Skin).len(), builtin + 1);
        lib.remove(Kind::Skin, "granat").unwrap();
        assert_eq!(lib.list(Kind::Skin).len(), builtin);
        assert_eq!(lib.remove(Kind::Skin, "granat"), Err(Error::NotFound));
        assert!(lib.remove(Kind::Skin, "standard").is_err());
        let _ = fs::remove_dir_all(lib.root());
    }

    fn copy_of_bundled(id: &str, version: &str, css: &[u8]) -> Package {
        let manifest = format!(
            r##"{{"format":1,"kind":"skin","id":"{id}","name":"Kopia","version":"{version}",
            "skin":{{"variables":{{"--hk-bg":"#102030"}},"stylesheet":"skin.css"}}}}"##
        );
        Package::read(&zip::write(
            &[("addon.json", manifest.as_bytes()), ("skin.css", css)],
            false,
        ))
        .unwrap()
    }

    #[test]
    fn skin_sounds_come_from_the_skin_folder() {
        let lib = Library::new(temp("skin-sounds"));
        let s = lib.skin_sounds("srebrna-7").unwrap();
        for event in ["message_first", "message_in", "attention", "contact_online"] {
            assert!(s[event].starts_with("data:audio/wav;base64,"), "{event}");
        }
        assert!(!s.contains_key("message_out"));
        assert!(lib.skin_sounds("linie").unwrap().is_empty());
        assert!(lib.skin_sounds(skin::BUILTIN).unwrap().is_empty());
        assert!(lib.skin_sounds("nie-ma-takiej").is_err());
    }

    #[test]
    fn bundled_skins_are_listed_and_replaced_only_by_same_or_newer() {
        let lib = Library::new(temp("bundled"));
        let id = "linie";
        assert!(bundled::contains(id));
        let version = bundled::version(id).unwrap();
        let entry = |lib: &Library| {
            lib.list(Kind::Skin)
                .into_iter()
                .find(|a| a.id == id)
                .unwrap()
        };
        // Wbudowana: na liście, działa, nie da się jej usunąć.
        let info = entry(&lib);
        assert!(info.builtin && info.error.is_none() && info.version == version);
        assert!(lib.exists(Kind::Skin, id));
        assert!(lib.skin(id).unwrap().css.contains("sk-linia"));
        assert!(lib.skin_preview(id, "list").unwrap().is_some());
        assert!(lib.remove(Kind::Skin, id).is_err());
        // Starsza kopia – odmowa instalacji.
        assert!(
            lib.install(&copy_of_bundled(id, "0.1", b".kopia{}"))
                .is_err()
        );
        // Ta sama wersja – kopia zastępuje wbudowaną; usunięcie przywraca wbudowaną.
        lib.install(&copy_of_bundled(id, &version, b".kopia{}"))
            .unwrap();
        let info = entry(&lib);
        assert!(!info.builtin && info.name == "Kopia");
        assert!(lib.skin(id).unwrap().css.contains(".kopia"));
        assert_eq!(
            lib.list(Kind::Skin).iter().filter(|a| a.id == id).count(),
            1
        );
        lib.remove(Kind::Skin, id).unwrap();
        assert!(entry(&lib).builtin && lib.exists(Kind::Skin, id));
        assert!(lib.skin(id).unwrap().css.contains("sk-linia"));
        // Starsza kopia na dysku (np. sprzed wbudowania) – pomijana.
        let dir = lib.root().join(Kind::Skin.dir()).join(id);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join(MANIFEST),
            br##"{"format":1,"kind":"skin","id":"linie","name":"Stara","version":"0.1","skin":{"variables":{"--hk-bg":"#000000"}}}"##,
        )
        .unwrap();
        assert!(entry(&lib).builtin);
        assert!(lib.skin(id).unwrap().css.contains("sk-linia"));
        let _ = fs::remove_dir_all(lib.root());
    }

    #[test]
    fn bad_package_keeps_installed_version() {
        let lib = Library::new(temp("keep"));
        lib.install(&Package::read(&skin_zip(b"a{}")).unwrap())
            .unwrap();
        assert!(Package::read(&skin_zip(b"@import 'x';")).is_err());
        assert!(lib.skin("granat").is_ok());
        let _ = fs::remove_dir_all(lib.root());
    }

    #[test]
    fn package_errors() {
        assert!(Package::read(&zip::write(&[("x.txt", b"x")], false)).is_err());
        let reserved = br#"{"format":1,"kind":"emoticons","id":"standard","name":"S","emoticons":[{"codes":[":)"],"text":"x"}]}"#;
        let pkg = Package::read(&zip::write(&[("addon.json", reserved)], false)).unwrap();
        assert!(Library::new(temp("reserved")).install(&pkg).is_err());
    }

    #[test]
    fn plugin_install_and_list() {
        let lib = Library::new(temp("plugin"));
        assert!(lib.list(Kind::Plugin).is_empty());
        assert!(!lib.exists(Kind::Plugin, "standard"));
        let manifest = br#"{"format":1,"kind":"plugin","id":"licznik","name":"Licznik",
            "plugin":{"api":1,"script":"plugin.js","permissions":["notify"]}}"#;
        let pkg = Package::read(&zip::write(
            &[
                ("addon.json", manifest),
                ("plugin.js", b"hejka.on('start', () => {});"),
            ],
            false,
        ))
        .unwrap();
        assert_eq!(pkg.info().permissions, vec![Permission::Notify]);
        lib.install(&pkg).unwrap();
        let list = lib.list(Kind::Plugin);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].permissions, vec![Permission::Notify]);
        let (_, p, src) = lib.plugin("licznik").unwrap();
        assert_eq!(p.api, plugin::MIN_API);
        assert!(src.contains("hejka.on"));
        // Skrypt podmieniony na dysku na niepoprawny – wtyczka uszkodzona, nie uruchamiana.
        fs::write(lib.root().join("plugins/licznik/plugin.js"), b"\xff\xfe").unwrap();
        assert!(lib.list(Kind::Plugin)[0].error.is_some());
        assert!(lib.plugin("licznik").is_err());
        // Bez skryptu paczka nie jest przyjmowana.
        assert!(Package::read(&zip::write(&[("addon.json", manifest)], false)).is_err());
        let _ = fs::remove_dir_all(lib.root());
    }

    /// Nagłówek modułu czytany bez całego pliku: te same odmowy co przy pełnym odczycie.
    #[test]
    fn module_header_is_checked_on_disk() {
        let lib = Library::new(temp("module"));
        let manifest = br#"{"format":1,"kind":"plugin","id":"siec","name":"Siec",
            "plugin":{"api":1,"module":"m.wasm","permissions":["network"],
            "protocol":{"name":"Siec","domain":"siec","login":{"label":"Numer"},
            "network":[{"host":"siec.example","port":443}]}}}"#;
        let pack = |module: &[u8]| {
            Package::read(&zip::write(
                &[("addon.json", manifest), ("m.wasm", module)],
                false,
            ))
        };
        assert!(pack(b"(module)").is_err());
        assert!(pack(b"\0as").is_err());
        lib.install(&pack(b"\0asm\x01\0\0\0").unwrap()).unwrap();
        let ids = |lib: &Library| {
            let (list, complete) = lib.protocols();
            (
                list.into_iter().map(|(id, _)| id).collect::<Vec<_>>(),
                complete,
            )
        };
        assert_eq!(ids(&lib), (vec!["siec".to_owned()], true));

        let path = lib.root().join("plugins/siec/m.wasm");
        let rejected = |lib: &Library| {
            assert!(lib.plugin("siec").is_err());
            assert!(lib.plugin_module("siec").is_err());
            assert!(lib.list(Kind::Plugin)[0].error.is_some());
            assert_eq!(ids(lib), (vec![], false));
        };
        for bad in [b"(module)".as_slice(), b"\0as", b""] {
            fs::write(&path, bad).unwrap();
            rejected(&lib);
        }
        // Dobry nagłówek, rozmiar dokładnie na granicy i o bajt ponad nią (plik rzadki – bez zapisu całości).
        fs::write(&path, b"\0asm\x01\0\0\0").unwrap();
        let file = fs::OpenOptions::new().write(true).open(&path).unwrap();
        file.set_len(plugin::MAX_MODULE as u64).unwrap();
        assert!(lib.plugin("siec").is_ok());
        file.set_len(plugin::MAX_MODULE as u64 + 1).unwrap();
        rejected(&lib);
        // Dowiązanie do dobrego modułu to nie zwykły plik.
        #[cfg(unix)]
        {
            let real = lib.root().join("prawdziwy.wasm");
            fs::write(&real, b"\0asm\x01\0\0\0").unwrap();
            fs::remove_file(&path).unwrap();
            std::os::unix::fs::symlink(&real, &path).unwrap();
            rejected(&lib);
        }
        let _ = fs::remove_dir_all(lib.root());
    }

    #[test]
    fn broken_addon_on_disk_is_reported() {
        let lib = Library::new(temp("broken"));
        let dir = lib.root().join("skins/zepsuta");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("addon.json"), b"{").unwrap();
        fs::create_dir_all(lib.root().join("skins/.work-x")).unwrap();
        let list = lib.list(Kind::Skin);
        assert_eq!(list.len(), 2 + bundled::ids().count());
        assert!(
            list.iter()
                .find(|a| a.id == "zepsuta")
                .unwrap()
                .error
                .is_some()
        );
        assert!(lib.skin("zepsuta").is_err());
        assert!(lib.skin("../etc").is_err());
        lib.cleanup();
        assert!(!lib.root().join("skins/.work-x").exists());
        let _ = fs::remove_dir_all(lib.root());
    }

    /// Skórka z częścią dla okien wtyczki: bez wtyczki – bez uwag, z nią – uwagi albo odmowa.
    #[test]
    fn api3_ui_skin_and_installed_plugin() {
        let root = temp("okna-wtyczki");
        let lib = Library::new(&root);
        let pack = |files: &[(&str, &str)]| {
            let list: Vec<(&str, &[u8])> = files.iter().map(|(p, d)| (*p, d.as_bytes())).collect();
            Package::read(&zip::write(&list, true)).unwrap()
        };
        let skin = |template: &str| {
            pack(&[
                (
                    MANIFEST,
                    r#"{"format":1,"kind":"skin","id":"s","name":"S","skin":{"variables":{"--hk-bg":"red"}},
                    "plugins":{"p":{"sheet":"p.css","templates":{"row":"row.html"}}}}"#,
                ),
                ("p.css", "[data-hk-part=\"p.brak\"] { margin: 0 }"),
                ("row.html", template),
            ])
        };
        assert!(
            lib.install(&skin("<div>{{inny}}</div>"))
                .unwrap()
                .warnings
                .is_empty()
        );
        let plugin = pack(&[
            (
                MANIFEST,
                r#"{"format":1,"kind":"plugin","id":"p","name":"P","plugin":{"api":3,"script":"p.js"},
                "ui":{"contract":"c.json"}}"#,
            ),
            ("p.js", "1"),
            (
                "c.json",
                r#"{"version":1,"hooks":{"row":{"markers":{"label":""},"required":["label"]}}}"#,
            ),
        ]);
        assert_eq!(lib.install(&plugin).unwrap().ui.unwrap().version, 1);
        assert_eq!(lib.plugin_ui("p").unwrap().unwrap().contract.hooks.len(), 1);
        let bad = skin("<div>{{inny}}</div>");
        assert!(lib.install(&bad).is_err());
        assert_eq!(lib.package_info(&bad).warnings.len(), 2);
        let ok = lib.install(&skin("<div>{{label}}</div>")).unwrap();
        assert_eq!(ok.warnings.len(), 1, "{:?}", ok.warnings);
        assert_eq!(lib.skin("s").unwrap().plugins.len(), 1);
        let _ = fs::remove_dir_all(root);
    }
}
