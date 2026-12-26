//! Obrazki i pliki z zewnątrz: rozpoznanie rodzaju obrazka po zawartości, limity awatarów,
//! pamięć awatarów w katalogu danych i bezpieczne nazwy plików odbieranych z sieci.
//!
//! Wszystko, co tu wchodzi, jest obce (awatar z wizytówki albo PEP, nazwa pliku z oferty, adres
//! z wiadomości) – rodzaj ustalamy po sygnaturze, nie po deklaracji nadawcy, a nazwa pliku nigdy
//! nie wychodzi poza wskazany katalog.

use crate::{tr, tr_mark};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::store::{self, StoreError};

/// Największy awatar cudzy (po zdekodowaniu Base64) – zapas ponad limit własnego (100 KB we wzorze).
pub const MAX_AVATAR: usize = 256 * 1024;
/// Największa liczba zapamiętanych przypisań „adres → awatar”.
pub const MAX_AVATAR_INDEX: usize = 10_000;
/// Najdłuższa nazwa pliku (znaki), jaką zapisujemy na dysku.
pub const MAX_FILE_NAME: usize = 120;

/// Rodzaj obrazka rozpoznany po sygnaturze.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageKind {
    Png,
    Jpeg,
    Gif,
    Webp,
}

impl ImageKind {
    pub fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Gif => "image/gif",
            Self::Webp => "image/webp",
        }
    }

    pub fn ext(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Gif => "gif",
            Self::Webp => "webp",
        }
    }
}

/// Rodzaj obrazka po pierwszych bajtach; inne formaty (SVG, BMP, ICO…) – `None`.
pub fn sniff(data: &[u8]) -> Option<ImageKind> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(ImageKind::Png)
    } else if data.starts_with(&[0xff, 0xd8, 0xff]) {
        Some(ImageKind::Jpeg)
    } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        Some(ImageKind::Gif)
    } else if data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        Some(ImageKind::Webp)
    } else {
        None
    }
}

/// Największy obrazek w wiadomości sieci wtyczki (API 3 wtyczek protokołowych).
pub const MAX_CHAT_IMAGE: usize = 1024 * 1024;
/// Katalog obrazków z wiadomości sieci wtyczek w katalogu danych programu.
pub const CHAT_IMAGES_DIR: &str = "obrazki";

/// Nazwa pliku obrazka z wiadomości: `<SHA-1 treści>.<rozszerzenie>` (nadaje ją rdzeń, nie nadawca).
pub fn is_chat_image_name(name: &str) -> bool {
    name.split_once('.')
        .is_some_and(|(hash, ext)| is_hash(hash) && matches!(ext, "png" | "jpg" | "gif" | "webp"))
}

/// Znacznik obrazka, który sieć wtyczki jeszcze dociąga (od programu 0.9.11): `{image-wait:<nazwa
/// od wtyczki>}` – okno rozmowy pokazuje w jego miejscu zastępnik ładowania, a gdy wtyczka dośle
/// obrazek (akcja `message-images`), znacznik zamienia się na `{image:<plik>}` albo na
/// [`IMAGE_UNAVAILABLE`].
pub const IMAGE_WAIT_MARK: &str = "{image-wait:";
/// Napis w miejscu obrazka, który nie przyszedł.
pub const IMAGE_UNAVAILABLE: &str = tr_mark!("[obrazek niedostępny]");
/// Najdłuższa nazwa obrazka od wtyczki (znaczniki w treści).
pub const MAX_PLUGIN_IMAGE_NAME: usize = 64;

/// Nazwa obrazka od wtyczki: litery i cyfry ASCII, `.`, `_`, `-`, do [`MAX_PLUGIN_IMAGE_NAME`].
pub fn is_plugin_image_name(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= MAX_PLUGIN_IMAGE_NAME
        && n.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// Treść z doładowanymi obrazkami: każdy znacznik `{image-wait:<nazwa>}` z `filled` zamieniony na
/// `{image:<plik>}` (plik – nazwa rdzenia, [`is_chat_image_name`]) albo – bez pliku albo z plikiem
/// spoza rdzenia – na [`IMAGE_UNAVAILABLE`]. Pozostałe znaczniki zostają (obrazek jeszcze w drodze).
pub fn fill_waiting(body: &str, filled: &[(String, Option<String>)]) -> String {
    let mut out = body.to_owned();
    for (name, file) in filled {
        if !is_plugin_image_name(name) {
            continue;
        }
        let mark = format!("{IMAGE_WAIT_MARK}{name}}}");
        let with = match file {
            Some(f) if is_chat_image_name(f) => format!("{{image:{f}}}"),
            _ => crate::i18n::tr(IMAGE_UNAVAILABLE),
        };
        out = out.replace(&mark, &with);
    }
    out
}

/// Nazwy obrazków czekających w treści (znaczniki `{image-wait:<nazwa>}` z poprawną nazwą).
pub fn waiting_names(body: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(at) = rest.find(IMAGE_WAIT_MARK) {
        let after = &rest[at + IMAGE_WAIT_MARK.len()..];
        match after.split_once('}') {
            Some((name, tail)) if is_plugin_image_name(name) => {
                out.push(name);
                rest = tail;
            }
            _ => rest = after,
        }
    }
    out
}

/// Największy odebrany plik (obrazek ponad [`MAX_CHAT_IMAGE`] albo nagranie) pokazywany w oknie rozmowy.
pub const MAX_CHAT_MEDIA: usize = 16 * 1024 * 1024;
/// Największy film pokazywany w oknie rozmowy (odebrany plik i odnośnik, od 0.9.34).
pub const MAX_CHAT_VIDEO: usize = 32 * 1024 * 1024;
/// Katalog kopii odebranych obrazków i nagrań pokazywanych w rozmowie (w katalogu danych programu).
pub const CHAT_MEDIA_DIR: &str = "media";

/// Rodzaj nagrania dźwiękowego rozpoznany po sygnaturze (i rozszerzeniu, gdy sygnatura jest wspólna
/// z innymi formatami – kontener MP4, ramka MPEG).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioKind {
    M4a,
    Mp3,
    Ogg,
    Wav,
    Aac,
    Webm,
}

impl AudioKind {
    pub fn mime(self) -> &'static str {
        match self {
            Self::M4a => "audio/mp4",
            Self::Mp3 => "audio/mpeg",
            Self::Ogg => "audio/ogg",
            Self::Wav => "audio/wav",
            Self::Aac => "audio/aac",
            Self::Webm => "audio/webm",
        }
    }

    pub fn ext(self) -> &'static str {
        match self {
            Self::M4a => "m4a",
            Self::Mp3 => "mp3",
            Self::Ogg => "ogg",
            Self::Wav => "wav",
            Self::Aac => "aac",
            Self::Webm => "webm",
        }
    }

    fn from_ext(ext: &str) -> Option<Self> {
        Some(match ext {
            "m4a" => Self::M4a,
            "mp3" => Self::Mp3,
            "ogg" => Self::Ogg,
            "wav" => Self::Wav,
            "aac" => Self::Aac,
            "webm" => Self::Webm,
            _ => return None,
        })
    }
}

/// Nagranie po pierwszych bajtach; `name` – nazwa z oferty (rozstrzyga tylko przy kontenerze MP4).
pub fn sniff_audio(data: &[u8], name: &str) -> Option<AudioKind> {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    if data.starts_with(b"OggS") {
        Some(AudioKind::Ogg)
    } else if data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WAVE" {
        Some(AudioKind::Wav)
    } else if data.len() >= 12 && &data[4..8] == b"ftyp" {
        // MP4 bywa też filmem – nagranie tylko z marką audio albo z rozszerzeniem nagrania.
        let brand = &data[8..12];
        (brand.starts_with(b"M4A")
            || brand.starts_with(b"M4B")
            || matches!(ext.as_str(), "m4a" | "aac"))
        .then_some(AudioKind::M4a)
    } else if data.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
        // WebM (EBML) bywa filmem – nagranie tylko z rozszerzeniem nagrania i bez ścieżki obrazu.
        (matches!(ext.as_str(), "webm" | "weba") && !webm_codec(data, VIDEO_CODECS))
            .then_some(AudioKind::Webm)
    } else if data.starts_with(b"ID3") {
        Some(AudioKind::Mp3)
    } else if data.len() >= 2 && data[0] == 0xff && data[1] & 0xf6 == 0xf0 {
        Some(AudioKind::Aac)
    } else if data.len() >= 2 && data[0] == 0xff && data[1] & 0xe0 == 0xe0 && ext == "mp3" {
        Some(AudioKind::Mp3)
    } else {
        None
    }
}

/// Rodzaj filmu do pokazania w rozmowie (od 0.9.34).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoKind {
    Mp4,
    Mov,
    Webm,
}

impl VideoKind {
    pub fn mime(self) -> &'static str {
        match self {
            // QuickTime to ten sam kontener; widoki nie znają `video/quicktime`, a treść odtwarzają.
            Self::Mp4 | Self::Mov => "video/mp4",
            Self::Webm => "video/webm",
        }
    }

    /// Rozszerzenie kopii. `webm` ma już nagranie ([`AudioKind::Webm`]), a WebM to odmiana Matroski.
    pub fn ext(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Mov => "mov",
            Self::Webm => "mkv",
        }
    }
}

/// Film rozpoznany po treści.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Video {
    pub kind: VideoKind,
    /// Bez ścieżki dźwięku – sieci zapisują tak animacje (GIF-y).
    pub silent: bool,
}

const VIDEO_CODECS: &[&[u8]] = &[b"V_VP8", b"V_VP9", b"V_AV1"];
const AUDIO_CODECS: &[&[u8]] = &[b"A_OPUS", b"A_VORBIS"];
/// Opis ścieżek WebM leży na początku pliku.
const WEBM_HEAD: usize = 64 * 1024;

fn contains(data: &[u8], what: &[u8]) -> bool {
    data.windows(what.len()).any(|w| w == what)
}

fn webm_codec(data: &[u8], codecs: &[&[u8]]) -> bool {
    let head = &data[..data.len().min(WEBM_HEAD)];
    codecs.iter().any(|c| contains(head, c))
}

/// Treść pudełka `moov` pliku MP4 (bywa na końcu, za obrazem).
fn mp4_moov(data: &[u8]) -> Option<&[u8]> {
    let mut rest = data;
    while rest.len() >= 8 {
        let short = u32::from_be_bytes(rest[..4].try_into().ok()?) as usize;
        let (head, size) = match short {
            0 => (8, rest.len()),
            1 => {
                let long = u64::from_be_bytes(rest.get(8..16)?.try_into().ok()?);
                (16, usize::try_from(long).ok()?)
            }
            n => (8, n),
        };
        if size < head || size > rest.len() {
            return None;
        }
        if &rest[4..8] == b"moov" {
            return Some(&rest[head..size]);
        }
        rest = &rest[size..];
    }
    None
}

/// `moov` ma ścieżkę rodzaju `kind` (`vide`, `soun`) – pudełko `hdlr`: wersja, pole zerowe, rodzaj.
fn mp4_track(moov: &[u8], kind: &[u8; 4]) -> bool {
    moov.windows(16)
        .any(|w| &w[..4] == b"hdlr" && &w[12..] == kind)
}

/// Film po treści: MP4 i QuickTime ze ścieżką obrazu, WebM z obrazem VP8, VP9 albo AV1.
pub fn sniff_video(data: &[u8]) -> Option<Video> {
    if data.len() >= 12 && &data[4..8] == b"ftyp" {
        let brand = &data[8..12];
        let still = [b"heic", b"heix", b"mif1", b"msf1", b"avif", b"avis"];
        if still.iter().any(|b| *b == brand) || brand.starts_with(b"M4A") || brand == b"M4B " {
            return None;
        }
        let moov = mp4_moov(data)?;
        return mp4_track(moov, b"vide").then(|| Video {
            kind: if brand == b"qt  " {
                VideoKind::Mov
            } else {
                VideoKind::Mp4
            },
            silent: !mp4_track(moov, b"soun"),
        });
    }
    let webm = data.starts_with(&[0x1a, 0x45, 0xdf, 0xa3])
        && contains(&data[..data.len().min(64)], b"webm")
        && webm_codec(data, VIDEO_CODECS);
    webm.then(|| Video {
        kind: VideoKind::Webm,
        silent: !webm_codec(data, AUDIO_CODECS),
    })
}

/// Rodzaj kopii w [`CHAT_MEDIA_DIR`] po nazwie `<SHA-1 treści>.<rozszerzenie>` (nadaje ją rdzeń).
pub enum ChatMedia {
    Image(ImageKind),
    Audio(AudioKind),
    Video(VideoKind),
}

/// Odebrany plik do pokazania w rozmowie: obrazek albo nagranie w limicie [`MAX_CHAT_MEDIA`],
/// film – [`MAX_CHAT_VIDEO`].
pub fn sniff_chat_media(data: &[u8], name: &str) -> Option<ChatMedia> {
    if data.is_empty() || data.len() > MAX_CHAT_VIDEO {
        return None;
    }
    if let Some(v) = sniff_video(data) {
        return Some(ChatMedia::Video(v.kind));
    }
    if data.len() > MAX_CHAT_MEDIA {
        return None;
    }
    sniff(data)
        .map(ChatMedia::Image)
        .or_else(|| sniff_audio(data, name).map(ChatMedia::Audio))
}

/// Propozycja pliku (tylko nazwa i rozmiar, przed odbiorem) wygląda na obrazek albo nagranie
/// w limicie [`MAX_CHAT_MEDIA`] – do przyjęcia bez pytania (film – zawsze z pytaniem). Rodzaj po odbiorze i tak ustala
/// [`sniff_chat_media`] (z treści).
pub fn offer_is_chat_media(name: &str, size: u64) -> bool {
    if size == 0 || size > MAX_CHAT_MEDIA as u64 {
        return false;
    }
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    matches!(
        ext.as_str(),
        "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "m4a"
            | "mp3"
            | "ogg"
            | "oga"
            | "opus"
            | "wav"
            | "aac"
            | "webm"
    )
}

impl ChatMedia {
    pub fn ext(&self) -> &'static str {
        match self {
            Self::Image(k) => k.ext(),
            Self::Audio(k) => k.ext(),
            Self::Video(k) => k.ext(),
        }
    }

    pub fn mime(&self) -> &'static str {
        match self {
            Self::Image(k) => k.mime(),
            Self::Audio(k) => k.mime(),
            Self::Video(k) => k.mime(),
        }
    }

    /// Rodzaj zapisanej kopii po nazwie; nazwa spoza rdzenia – `None`.
    pub fn from_name(name: &str) -> Option<Self> {
        let (hash, ext) = name.split_once('.')?;
        if !is_hash(hash) {
            return None;
        }
        match ext {
            "png" => Some(Self::Image(ImageKind::Png)),
            "jpg" => Some(Self::Image(ImageKind::Jpeg)),
            "gif" => Some(Self::Image(ImageKind::Gif)),
            "webp" => Some(Self::Image(ImageKind::Webp)),
            "mp4" => Some(Self::Video(VideoKind::Mp4)),
            "mov" => Some(Self::Video(VideoKind::Mov)),
            "mkv" => Some(Self::Video(VideoKind::Webm)),
            e => AudioKind::from_ext(e).map(Self::Audio),
        }
    }

    fn mark_kind(&self) -> MarkKind {
        match self {
            Self::Image(_) => MarkKind::Image,
            Self::Audio(_) => MarkKind::Audio,
            Self::Video(_) => MarkKind::Video,
        }
    }
}

/// Rodzaj pliku znacznika [`MediaMark`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkKind {
    Image,
    Audio,
    Video,
}

impl MarkKind {
    /// Po nazwie od nadawcy, zanim program pozna treść; nieznana – obrazek.
    pub fn of_name(name: &str) -> Self {
        let ext = name
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default();
        match ext.as_str() {
            "mp4" | "m4v" | "mov" => Self::Video,
            "oga" | "opus" => Self::Audio,
            e if AudioKind::from_ext(e).is_some() => Self::Audio,
            _ => Self::Image,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Audio => "audio",
            Self::Video => "video",
        }
    }
}

/// Znacznik wiersza z odebranym obrazkiem, nagraniem albo filmem: cała treść wiersza to `{media:<plik>}`
/// (plik – nazwa rdzenia, [`ChatMedia::from_name`]) albo – gdy program jeszcze go nie pobrał (od
/// 0.9.24) – `{media-wait:<skrót adresu>.<image|audio|video>}` (film od 0.9.34).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaMark<'a> {
    File {
        name: &'a str,
        kind: MarkKind,
    },
    /// `key` – skrót SHA-1 adresu.
    Wait {
        key: &'a str,
        kind: MarkKind,
    },
}

const MEDIA_OPEN: &str = "{media:";
const MEDIA_WAIT_OPEN: &str = "{media-wait:";
/// Napis w miejscu nagrania, którego nie udało się pobrać (obrazek – [`IMAGE_UNAVAILABLE`]).
pub const AUDIO_UNAVAILABLE: &str = tr_mark!("[nagranie niedostępne]");
/// Jak [`AUDIO_UNAVAILABLE`] dla filmu.
pub const VIDEO_UNAVAILABLE: &str = tr_mark!("[film niedostępny]");

impl<'a> MediaMark<'a> {
    /// Treść wiersza będąca w całości znacznikiem; każda inna (także tylko podobna) – `None`.
    pub fn parse(body: &'a str) -> Option<Self> {
        let body = body.trim().strip_suffix('}')?;
        if let Some(name) = body.strip_prefix(MEDIA_OPEN) {
            let kind = ChatMedia::from_name(name)?.mark_kind();
            return Some(Self::File { name, kind });
        }
        let (key, kind) = body.strip_prefix(MEDIA_WAIT_OPEN)?.split_once('.')?;
        let kind = [MarkKind::Image, MarkKind::Audio, MarkKind::Video]
            .into_iter()
            .find(|k| k.name() == kind)?;
        is_hash(key).then_some(Self::Wait { key, kind })
    }

    pub fn kind(&self) -> MarkKind {
        match self {
            Self::File { kind, .. } | Self::Wait { kind, .. } => *kind,
        }
    }

    /// Napis zamiast znacznika – podgląd, powiadomienie, cytat.
    pub fn label(&self) -> String {
        match self.kind() {
            MarkKind::Image => tr!("[obrazek]"),
            MarkKind::Audio => tr!("[nagranie]"),
            MarkKind::Video => tr!("[film]"),
        }
    }

    /// Napis w miejscu pliku, którego nie ma.
    pub fn unavailable(&self) -> String {
        crate::i18n::tr(match self.kind() {
            MarkKind::Image => IMAGE_UNAVAILABLE,
            MarkKind::Audio => AUDIO_UNAVAILABLE,
            MarkKind::Video => VIDEO_UNAVAILABLE,
        })
    }
}

impl std::fmt::Display for MediaMark<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::File { name, .. } => write!(f, "{MEDIA_OPEN}{name}}}"),
            Self::Wait { key, kind } => write!(f, "{MEDIA_WAIT_OPEN}{key}.{}}}", kind.name()),
        }
    }
}

/// Treść od rozmówcy: wpisany znacznik obrazka albo nagrania ([`MediaMark`]) zostaje zwykłym
/// tekstem (niewidoczny łącznik po klamrze) – znaczniki stawia tylko program.
pub fn plain_media_mark(body: &str) -> std::borrow::Cow<'_, str> {
    match MediaMark::parse(body) {
        Some(_) => body.replacen('{', "{\u{2060}", 1).into(),
        None => body.into(),
    }
}

/// Skrót awatara (SHA-1, 40 małych cyfr szesnastkowych – XEP-0153 i XEP-0084).
pub fn is_hash(s: &str) -> bool {
    s.len() == 40
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Awatar sprawdzony: rodzaj z sygnatury, rozmiar w limicie.
pub fn check_avatar(data: &[u8]) -> Option<ImageKind> {
    if data.is_empty() || data.len() > MAX_AVATAR {
        return None;
    }
    sniff(data)
}

/// Pamięć awatarów: pliki `avatars/<skrót>` i przypisanie adresu do skrótu (`avatars/index.json`).
/// Plik jest nazwany skrótem – nazwa nie pochodzi od nadawcy; odczyt sprawdza rozmiar i rodzaj.
#[derive(Clone, Debug)]
pub struct AvatarStore {
    dir: PathBuf,
    index: AvatarIndex,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct AvatarIndex {
    #[serde(default)]
    pub by_jid: BTreeMap<String, String>,
}

impl AvatarIndex {
    fn sanitize(&mut self) {
        self.by_jid
            .retain(|jid, hash| !jid.is_empty() && jid.len() <= 3071 && is_hash(hash));
        while self.by_jid.len() > MAX_AVATAR_INDEX {
            let Some(k) = self.by_jid.keys().next().cloned() else {
                break;
            };
            self.by_jid.remove(&k);
        }
    }
}

impl AvatarStore {
    pub const DIR: &'static str = "avatars";
    pub const INDEX: &'static str = "index.json";

    /// Otwiera pamięć w `root/avatars`; uszkodzony spis – odłożony, pamięć od nowa.
    pub fn open(root: &Path) -> Result<Self, StoreError> {
        let dir = root.join(Self::DIR);
        fs::create_dir_all(&dir).map_err(|source| StoreError::Io {
            path: dir.clone(),
            source,
        })?;
        let mut index: AvatarIndex = store::load_or_default(&dir.join(Self::INDEX))?.value;
        index.sanitize();
        Ok(Self { dir, index })
    }

    /// Skrót awatara przypisany do adresu.
    pub fn hash_of(&self, jid: &str) -> Option<&str> {
        self.index.by_jid.get(jid).map(String::as_str)
    }

    /// Wszystkie przypisania „adres → skrót”.
    pub fn index(&self) -> &BTreeMap<String, String> {
        &self.index.by_jid
    }

    /// Czy obrazek o tym skrócie jest na dysku.
    pub fn has(&self, hash: &str) -> bool {
        is_hash(hash) && self.dir.join(hash).is_file()
    }

    /// Zapisuje obrazek (po sprawdzeniu) pod skrótem; skrót liczy wywołujący (SHA-1 treści).
    pub fn put(&self, hash: &str, data: &[u8]) -> Result<ImageKind, String> {
        if !is_hash(hash) {
            return Err(tr!("Nieprawidłowy skrót awatara"));
        }
        let kind =
            check_avatar(data).ok_or_else(|| tr!("Awatar nie jest obrazkiem albo jest za duży"))?;
        let path = self.dir.join(hash);
        if !path.is_file() {
            store::write_atomic(&path, data).map_err(|e| e.to_string())?;
        }
        Ok(kind)
    }

    /// Obrazek o skrócie z dysku (sprawdzony jak przy zapisie).
    pub fn get(&self, hash: &str) -> Option<(ImageKind, Vec<u8>)> {
        if !is_hash(hash) {
            return None;
        }
        let f = fs::File::open(self.dir.join(hash)).ok()?;
        let mut data = Vec::new();
        f.take(MAX_AVATAR as u64 + 1).read_to_end(&mut data).ok()?;
        check_avatar(&data).map(|k| (k, data))
    }

    /// Przypisuje adresowi skrót (pusty – brak awatara) w pamięci; na dysk – [`Self::save`], raz dla serii
    /// zmian (każdy zapis to `fsync`). Zwraca `true`, gdy coś się zmieniło.
    pub fn assign(&mut self, jid: &str, hash: Option<&str>) -> bool {
        let jid = jid.trim();
        if jid.is_empty() || jid.len() > 3071 {
            return false;
        }
        let changed = match hash {
            Some(h) if !is_hash(h) => return false,
            Some(h) => {
                self.index
                    .by_jid
                    .insert(jid.to_owned(), h.to_owned())
                    .as_deref()
                    != Some(h)
            }
            None => self.index.by_jid.remove(jid).is_some(),
        };
        if changed {
            self.index.sanitize();
        }
        changed
    }

    /// Zapisuje spis przypisań.
    pub fn save(&self) -> Result<(), StoreError> {
        store::save_json(&self.dir.join(Self::INDEX), &self.index)
    }
}

/// Nazwa pliku z sieci zdatna do zapisu: tylko ostatni człon ścieżki, bez znaków sterujących
/// i zabronionych w Windows, bez kropek i spacji na końcach, bez nazw urządzeń (`CON`, `NUL`…),
/// do [`MAX_FILE_NAME`] znaków (rozszerzenie zostaje). Pusta – „plik”.
pub fn safe_file_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let mut s: String = last
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect();
    s = s
        .trim_matches(|c: char| c == '.' || c.is_whitespace())
        .to_owned();
    if s.chars().count() > MAX_FILE_NAME {
        let (stem, ext) = match s.rsplit_once('.') {
            Some((a, b)) if !a.is_empty() && b.chars().count() <= 10 => {
                (a.to_owned(), format!(".{b}"))
            }
            _ => (s.clone(), String::new()),
        };
        let keep = MAX_FILE_NAME - ext.chars().count();
        s = stem
            .chars()
            .take(keep)
            .collect::<String>()
            .trim_end()
            .to_owned()
            + &ext;
    }
    let stem = s.split('.').next().unwrap_or_default().to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit());
    if reserved {
        s.insert(0, '_');
    }
    if s.is_empty() { "plik".into() } else { s }
}

/// Wolna ścieżka w `dir` dla nazwy `name` (po [`safe_file_name`]): `plik.txt`, `plik (2).txt`…
pub fn free_path(dir: &Path, name: &str) -> PathBuf {
    let name = safe_file_name(name);
    let first = dir.join(&name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((a, b)) if !a.is_empty() => (a.to_owned(), format!(".{b}")),
        _ => (name.clone(), String::new()),
    };
    for n in 2..10_000 {
        let p = dir.join(format!("{stem} ({n}){ext}"));
        if !p.exists() {
            return p;
        }
    }
    dir.join(format!("{stem} ({}){ext}", std::process::id()))
}

/// Rozmiar w czytelnej postaci (wzór: „12,3 KB” w oknie transferów).
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut v = bytes as f64 / 1024.0;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    crate::i18n::decimal(&format!("{v:.1} {}", UNITS[u]))
}

#[cfg(test)]
mod tests {
    #[test]
    fn waiting_images_filled() {
        let hash = "0123456789abcdef0123456789abcdef01234567";
        let body = "Zobacz {image-wait:a1}{image-wait:b2} i {image-wait:z/z}";
        assert_eq!(waiting_names(body), vec!["a1", "b2"]);
        let filled = vec![
            ("a1".to_owned(), Some(format!("{hash}.png"))),
            ("b2".to_owned(), Some("../x.png".to_owned())),
        ];
        assert_eq!(
            fill_waiting(body, &filled),
            format!("Zobacz {{image:{hash}.png}}[obrazek niedostępny] i {{image-wait:z/z}}")
        );
        // Nieznana nazwa i zła nazwa – bez zmian.
        let other = vec![("c3".to_owned(), None), ("z/z".to_owned(), None)];
        assert_eq!(fill_waiting(body, &other), body);
        assert!(waiting_names("{image-wait:").is_empty());
    }

    #[test]
    fn chat_image_names_come_only_from_the_core() {
        let h = "0123456789abcdef0123456789abcdef01234567";
        assert!(is_chat_image_name(&format!("{h}.png")));
        assert!(is_chat_image_name(&format!("{h}.webp")));
        for bad in [
            format!("{h}.svg"),
            format!("../{h}.png"),
            "a.png".into(),
            format!("{h}.png.png"),
            h.to_owned(),
        ] {
            assert!(!is_chat_image_name(&bad), "{bad}");
        }
    }

    use super::*;

    #[test]
    fn received_media_is_recognised_by_content() {
        let mut m4a = vec![0, 0, 0, 0x20];
        m4a.extend_from_slice(b"ftypM4A \0\0\0\0");
        assert_eq!(sniff_audio(&m4a, "x.bin"), Some(AudioKind::M4a));
        let mut mp4 = vec![0, 0, 0, 0x20];
        mp4.extend_from_slice(b"ftypisom\0\0\0\0");
        assert_eq!(sniff_audio(&mp4, "film.mp4"), None);
        assert_eq!(sniff_audio(&mp4, "glos.m4a"), Some(AudioKind::M4a));
        assert_eq!(sniff_audio(b"OggS\0\x02", "a"), Some(AudioKind::Ogg));
        assert_eq!(sniff_audio(b"ID3\x04\0", "a"), Some(AudioKind::Mp3));
        assert_eq!(
            sniff_audio(&[0xff, 0xfb, 0x90], "a.mp3"),
            Some(AudioKind::Mp3)
        );
        assert_eq!(sniff_audio(&[0xff, 0xf1, 0x50], "a"), Some(AudioKind::Aac));
        assert_eq!(sniff_audio(b"<svg>", "a.mp3"), None);
        let ebml = [0x1a, 0x45, 0xdf, 0xa3, 0x9f];
        assert_eq!(sniff_audio(&ebml, "1.webm"), Some(AudioKind::Webm));
        assert_eq!(sniff_audio(&ebml, "film.mkv"), None);
        assert!(matches!(
            sniff_chat_media(b"GIF89a....", "a.txt"),
            Some(ChatMedia::Image(ImageKind::Gif))
        ));
        assert!(sniff_chat_media(b"", "a.mp3").is_none());
        assert!(sniff_chat_media(&vec![b'O'; MAX_CHAT_MEDIA + 1], "a").is_none());
        assert!(offer_is_chat_media("IMG_1.JPG", 3_000_000));
        assert!(offer_is_chat_media("1734.m4a", 40_000));
        assert!(!offer_is_chat_media("film.mp4", 1000));
        assert!(!offer_is_chat_media("program.exe", 1000));
        assert!(!offer_is_chat_media("jpg", 1000));
        assert!(!offer_is_chat_media("a.png", 0));
        assert!(!offer_is_chat_media("a.png", MAX_CHAT_MEDIA as u64 + 1));
    }

    fn mp4_box(name: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut b = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        b.extend_from_slice(name);
        b.extend_from_slice(body);
        b
    }

    /// Plik MP4 marki `brand` ze ścieżkami `tracks`, z opisem za treścią (jak z aparatu).
    fn mp4_file(brand: &[u8; 4], tracks: &[&[u8; 4]]) -> Vec<u8> {
        let mut moov = Vec::new();
        for t in tracks {
            let hdlr = [&[0u8; 8][..], *t, &[0; 13]].concat();
            moov.extend(mp4_box(b"trak", &mp4_box(b"hdlr", &hdlr)));
        }
        [
            mp4_box(b"ftyp", &[&brand[..], &[0; 4]].concat()),
            mp4_box(b"mdat", b"hdlr\0\0\0\0\0\0\0\0vide"),
            mp4_box(b"moov", &moov),
        ]
        .concat()
    }

    #[test]
    fn films_are_recognised_by_their_picture_track() {
        let film = |kind, silent| Some(Video { kind, silent });
        assert_eq!(
            sniff_video(&mp4_file(b"isom", &[b"vide", b"soun"])),
            film(VideoKind::Mp4, false)
        );
        assert_eq!(
            sniff_video(&mp4_file(b"mp42", &[b"vide"])),
            film(VideoKind::Mp4, true)
        );
        assert_eq!(
            sniff_video(&mp4_file(b"qt  ", &[b"vide"])),
            film(VideoKind::Mov, true)
        );
        // Samo nagranie, zdjęcie HEIC, plik ucięty przed opisem ścieżek – nie film.
        assert_eq!(sniff_video(&mp4_file(b"isom", &[b"soun"])), None);
        assert_eq!(sniff_video(&mp4_file(b"heic", &[b"vide"])), None);
        let whole = mp4_file(b"isom", &[b"vide"]);
        for n in 0..whole.len() {
            assert_eq!(sniff_video(&whole[..n]), None, "{n}");
        }
        let webm = |codecs: &[u8]| {
            let mut d = vec![0x1a, 0x45, 0xdf, 0xa3, 0x9f, 0x42, 0x82, 0x84];
            d.extend_from_slice(b"webm");
            d.extend_from_slice(codecs);
            d
        };
        let film_webm = webm(b"..V_VP9..A_OPUS");
        assert_eq!(sniff_video(&film_webm), film(VideoKind::Webm, false));
        assert_eq!(sniff_audio(&film_webm, "a.webm"), None);
        assert_eq!(sniff_video(&webm(b"..A_OPUS")), None);
        assert_eq!(
            sniff_audio(&webm(b"..A_OPUS"), "a.webm"),
            Some(AudioKind::Webm)
        );
        // Film ma własny, większy limit; nagranie – dotychczasowy.
        let mut big = mp4_file(b"isom", &[b"vide"]);
        big.extend(mp4_box(b"free", &vec![0; MAX_CHAT_MEDIA]));
        assert!(matches!(
            sniff_chat_media(&big, "a.mp4"),
            Some(ChatMedia::Video(VideoKind::Mp4))
        ));
        big.extend(mp4_box(b"free", &vec![0; MAX_CHAT_MEDIA]));
        assert!(sniff_chat_media(&big, "a.mp4").is_none());
    }

    #[test]
    fn chat_media_names_come_only_from_the_core() {
        let h = "0123456789abcdef0123456789abcdef01234567";
        assert!(matches!(
            ChatMedia::from_name(&format!("{h}.m4a")),
            Some(ChatMedia::Audio(AudioKind::M4a))
        ));
        assert!(matches!(
            ChatMedia::from_name(&format!("{h}.jpg")),
            Some(ChatMedia::Image(ImageKind::Jpeg))
        ));
        for bad in [
            format!("{h}.exe"),
            format!("../{h}.m4a"),
            "a.m4a".into(),
            format!("{h}.m4a.m4a"),
        ] {
            assert!(ChatMedia::from_name(&bad).is_none(), "{bad}");
        }
    }

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nreszta";

    #[test]
    fn images_are_recognised_by_signature() {
        assert_eq!(sniff(PNG), Some(ImageKind::Png));
        assert_eq!(sniff(&[0xff, 0xd8, 0xff, 0xe0]), Some(ImageKind::Jpeg));
        assert_eq!(sniff(b"GIF89a..."), Some(ImageKind::Gif));
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some(ImageKind::Webp));
        assert_eq!(sniff(b"<svg xmlns='http://www.w3.org/2000/svg'/>"), None);
        assert_eq!(sniff(b"RIFF\0\0\0\0WAVE"), None);
        assert_eq!(sniff(b""), None);
        assert_eq!(check_avatar(&vec![0x89; MAX_AVATAR + 1]), None);
        let mut big = PNG.to_vec();
        big.resize(MAX_AVATAR + 1, 0);
        assert_eq!(check_avatar(&big), None);
    }

    #[test]
    fn hashes_are_strict() {
        assert!(is_hash("da39a3ee5e6b4b0d3255bfef95601890afd80709"));
        assert!(!is_hash("DA39A3EE5E6B4B0D3255BFEF95601890AFD80709"));
        assert!(!is_hash("../../etc/passwd/aaaaaaaaaaaaaaaaaaaaaaaaa"));
        assert!(!is_hash(""));
    }

    #[test]
    fn avatar_store_round_trip() {
        let root = crate::test_dir("avatars");
        let mut s = AvatarStore::open(&root).unwrap();
        let h = "0123456789abcdef0123456789abcdef01234567";
        assert!(s.put("zły", PNG).is_err());
        assert!(s.put(h, b"to nie obrazek").is_err());
        assert_eq!(s.put(h, PNG).unwrap(), ImageKind::Png);
        assert!(s.has(h));
        assert_eq!(s.get(h).unwrap().1, PNG);
        assert!(s.assign("ola@example.org", Some(h)));
        assert!(!s.assign("ola@example.org", Some(h)));
        assert!(!s.assign("ola@example.org", Some("zły")));
        // Na dysku dopiero po zapisie.
        assert_eq!(
            AvatarStore::open(&root).unwrap().hash_of("ola@example.org"),
            None
        );
        s.save().unwrap();
        let s2 = AvatarStore::open(&root).unwrap();
        assert_eq!(s2.hash_of("ola@example.org"), Some(h));
        assert_eq!(s2.hash_of("jan@example.org"), None);
        // Plik podmieniony na dysku na coś innego – nie jest obrazkiem.
        std::fs::write(root.join("avatars").join(h), b"<svg/>").unwrap();
        assert!(s2.get(h).is_none());
        let mut s3 = s2.clone();
        assert!(s3.assign("ola@example.org", None));
        assert_eq!(s3.hash_of("ola@example.org"), None);
        // Uszkodzony spis – pamięć od nowa, bez błędu.
        std::fs::write(root.join("avatars").join("index.json"), b"{").unwrap();
        assert!(AvatarStore::open(&root).is_ok());
    }

    #[test]
    fn file_names_from_the_network_are_made_safe() {
        assert_eq!(safe_file_name("../../etc/passwd"), "passwd");
        assert_eq!(safe_file_name("C:\\Windows\\system32\\cmd.exe"), "cmd.exe");
        assert_eq!(
            safe_file_name("a<b>:c\"d|e?f*g\u{7}.txt"),
            "a_b__c_d_e_f_g_.txt"
        );
        assert_eq!(safe_file_name("  ..ukryty.  "), "ukryty");
        assert_eq!(safe_file_name("CON.txt"), "_CON.txt");
        assert_eq!(safe_file_name("com1"), "_com1");
        assert_eq!(safe_file_name("comma.txt"), "comma.txt");
        assert_eq!(safe_file_name(""), "plik");
        assert_eq!(safe_file_name("/"), "plik");
        let long = format!("{}.jpeg", "ż".repeat(300));
        let s = safe_file_name(&long);
        assert_eq!(s.chars().count(), MAX_FILE_NAME);
        assert!(s.ends_with(".jpeg"));
    }

    #[test]
    fn free_path_does_not_overwrite() {
        let dir = crate::test_dir("free-path");
        let p1 = free_path(&dir, "zdjęcie.png");
        assert_eq!(p1, dir.join("zdjęcie.png"));
        std::fs::write(&p1, b"x").unwrap();
        assert_eq!(free_path(&dir, "zdjęcie.png"), dir.join("zdjęcie (2).png"));
        assert_eq!(
            free_path(&dir, "../zdjęcie.png"),
            dir.join("zdjęcie (2).png")
        );
    }

    #[test]
    fn sizes_are_human() {
        assert_eq!(human_size(10), "10 B");
        assert_eq!(human_size(1536), "1,5 KB");
        assert_eq!(human_size(5 * 1024 * 1024), "5,0 MB");
    }

    #[test]
    fn media_marks_are_whole_lines_from_the_core() {
        let h = "16700108f5df2fcc2b77e748b2f7fe03aa11bb22";
        use MarkKind::{Audio, Image, Video};
        for (body, kind, label) in [
            (format!("{{media:{h}.jpg}}"), Image, "[obrazek]"),
            (format!("{{media:{h}.ogg}}"), Audio, "[nagranie]"),
            (format!("{{media:{h}.webm}}"), Audio, "[nagranie]"),
            (format!("{{media:{h}.mp4}}"), Video, "[film]"),
            (format!("{{media:{h}.mkv}}"), Video, "[film]"),
            (format!("{{media-wait:{h}.image}}"), Image, "[obrazek]"),
            (format!("{{media-wait:{h}.audio}}"), Audio, "[nagranie]"),
            (format!("{{media-wait:{h}.video}}"), Video, "[film]"),
        ] {
            let m = MediaMark::parse(&body).unwrap();
            assert_eq!((m.kind(), m.label().as_str()), (kind, label));
            assert_eq!(m.to_string(), body);
            // Ten sam tekst od rozmówcy przestaje być znacznikiem, ale wygląda tak samo.
            let plain = plain_media_mark(&body);
            assert!(MediaMark::parse(&plain).is_none());
            assert_eq!(plain.replace('\u{2060}', ""), body);
        }
        for body in [
            "{media:kot.png}".to_owned(),
            format!("{{media:{h}.exe}}"),
            format!("{{media-wait:{h}}}"),
            format!("{{media-wait:{h}.film}}"),
            format!("Patrz {{media:{h}.jpg}}"),
            format!("{{media:{h}.jpg"),
            String::new(),
        ] {
            assert!(MediaMark::parse(&body).is_none(), "{body}");
            assert_eq!(plain_media_mark(&body), body);
        }
        for (name, kind) in [
            ("glos.OGG", Audio),
            ("kot.png", Image),
            ("ogg", Image),
            ("a.MP4", Video),
        ] {
            assert_eq!(MarkKind::of_name(name), kind, "{name}");
        }
    }
}
