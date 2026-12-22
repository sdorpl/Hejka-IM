//! Obrazki w wiadomościach sieci wtyczki – API 3, funkcja `images` w `protocol.features`.
//!
//! Wtyczka dołącza do akcji `message` (i `room-message`) listę `images` (`name`, `type`, `data`
//! w base64), a w treści stawia znaczniki `{image:<name>}`. Rdzeń sprawdza obrazki (rodzaj po
//! treści: PNG, JPEG, GIF, WebP; do [`MAX_IMAGE`], do [`MAX_IMAGES`] na wiadomość), zapisuje je
//! przez program pod nazwą `<SHA-1>.<rozszerzenie>` (nie od nadawcy) i zamienia znaczniki na
//! `{image:<ta nazwa>}` – okno rozmowy pokazuje w ich miejscu obrazek. Obrazek bez znacznika
//! trafia na koniec treści; znacznik bez obrazka (także wpisany przez rozmówcę) przestaje być
//! znacznikiem. W drugą stronę program wysyła obrazek z okna rozmowy zdarzeniem `send-image`,
//! a kilka obrazków wysłanych naraz do sieci z funkcją `image-album` (od 0.9.10) – jednym
//! zdarzeniem `send-images`.
//!
//! Obrazki doładowywane (od 0.9.11): wiadomość (`message` od rozmówcy, z `id`) przychodzi od razu
//! z listą `images_wait` – nazwami obrazków, które sieć jeszcze dociąga – i znacznikami
//! `{image-wait:<nazwa>}` w treści (okno pokazuje zastępnik ładowania). Gdy obrazek przyjdzie,
//! wtyczka wysyła akcję `message-images` (`from`, `id`, `images` jak w `message`, `missing` – nazwy,
//! które już nie przyjdą); rdzeń zapisuje obrazki i zgłasza [`Event::ImagesFilled`], a program
//! podmienia znaczniki w tym samym wierszu rozmowy i w archiwum (obrazek albo
//! „[obrazek niedostępny]”). Znacznik oczekujący spoza `images_wait` przestaje być znacznikiem.

use base64::Engine;
use hejka_core::media::{self, MAX_CHAT_IMAGE};
use hejka_core::tr;
use serde_json::{Value, json};

use super::{B64, Session, str_id};
use hejka_xmpp::Event;

/// Najwięcej obrazków w jednej wiadomości od wtyczki (od 0.9.10; wcześniej 4). Więcej – wtyczka
/// dosyła kolejnymi wiadomościami (okno łączy je w jedną galerię).
pub const MAX_IMAGES: usize = 10;
/// Najwięcej obrazków w jednym zdarzeniu `send-images` (funkcja `image-album`, od 0.9.10).
pub const MAX_ALBUM: usize = 10;
/// Łączny rozmiar obrazków jednego `send-images` (surowe bajty; w base64 ok. 5,4 MiB – mieści się
/// w wiadomości programu do wtyczki). Większa partia – program dzieli ją na kolejne albumy.
pub const MAX_ALBUM_BYTES: usize = 4 * 1024 * 1024;
/// Największy obrazek (bajty).
pub const MAX_IMAGE: usize = MAX_CHAT_IMAGE;
/// Najwięcej obrazków doładowywanych w jednej wiadomości (`images_wait`, od 0.9.11) – sieć dosyła je
/// po jednym albo po kilka akcją `message-images`, więc liczba nie zależy od limitu jednej akcji.
pub const MAX_WAITING: usize = 256;
const MARK: &str = "{image:";
const WAIT_MARK: &str = media::IMAGE_WAIT_MARK;

/// Obrazek sprawdzony przez rdzeń.
struct Image {
    /// Nazwa od wtyczki (ze znacznika).
    name: String,
    data: Vec<u8>,
    kind: media::ImageKind,
}

fn image_name_ok(n: &str) -> bool {
    media::is_plugin_image_name(n)
}

/// Znaczniki oczekujące spoza `wait` przestają być znacznikami (`{image-wait:x}` → `[obrazek x]`).
fn neutralize_waiting(body: &str, wait: &[String]) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(i) = rest.find(WAIT_MARK) {
        out.push_str(&rest[..i]);
        let after = &rest[i + WAIT_MARK.len()..];
        match after.split_once('}') {
            Some((name, tail)) if wait.iter().any(|w| w == name) => {
                out.push_str(WAIT_MARK);
                out.push_str(name);
                out.push('}');
                rest = tail;
            }
            Some((name, tail)) => {
                out.push_str(&tr!("[obrazek {name}]", name = name));
                rest = tail;
            }
            None => {
                out.push_str("[obrazek ");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Lista obrazków `images` z akcji (do [`MAX_IMAGES`]) sprawdzona i zdekodowana.
fn parse_images(args: &Value) -> Result<Vec<Image>, String> {
    let list = match args.get("images") {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(a)) if a.len() <= MAX_IMAGES => a,
        Some(_) => return Err(format!("„images”: lista do {MAX_IMAGES} obrazków")),
    };
    let mut images: Vec<Image> = Vec::new();
    for i in list {
        let name = i
            .get("name")
            .and_then(Value::as_str)
            .filter(|n| image_name_ok(n))
            .ok_or("zła nazwa obrazka (litery, cyfry, . _ -, do 64 znaków)")?;
        if images.iter().any(|x| x.name == name) {
            return Err(format!("obrazek „{name}” powtórzony"));
        }
        let data = i
            .get("data")
            .and_then(Value::as_str)
            .ok_or("brak „data” obrazka")?;
        let (data, kind) = decode(data, i.get("type").and_then(Value::as_str))?;
        images.push(Image {
            name: name.to_owned(),
            data,
            kind,
        });
    }
    Ok(images)
}

/// Lista nazw z akcji (`images_wait`, `missing`): do [`MAX_WAITING`], poprawne, bez powtórzeń.
fn name_list(args: &Value, key: &str) -> Result<Vec<String>, String> {
    let list = match args.get(key) {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(a)) if a.len() <= MAX_WAITING => a,
        Some(_) => return Err(format!("„{key}”: lista do {MAX_WAITING} nazw")),
    };
    let mut out: Vec<String> = Vec::new();
    for n in list {
        let n = n
            .as_str()
            .filter(|n| image_name_ok(n))
            .ok_or_else(|| format!("zła nazwa obrazka w „{key}”"))?;
        if out.iter().any(|x| x == n) {
            return Err(format!("obrazek „{n}” powtórzony w „{key}”"));
        }
        out.push(n.to_owned());
    }
    Ok(out)
}

/// Dane obrazka z base64: rozmiar w limicie, rodzaj po treści zgodny z `type` (gdy podany).
fn decode(data: &str, kind: Option<&str>) -> Result<(Vec<u8>, media::ImageKind), String> {
    if data.len() > MAX_IMAGE * 4 / 3 + 4 {
        return Err(tr!("obrazek ponad {max} KiB", max = MAX_IMAGE / 1024));
    }
    let bytes = B64.decode(data).map_err(|_| tr!("zły „data” (base64)"))?;
    let found = media::sniff(&bytes)
        .filter(|_| !bytes.is_empty() && bytes.len() <= MAX_IMAGE)
        .ok_or_else(|| tr!("obrazek nie jest PNG, JPEG, GIF ani WebP w limicie"))?;
    if kind.is_some_and(|k| k != found.mime()) {
        return Err(tr!(
            "„type” nie zgadza się z obrazkiem ({kind})",
            kind = found.mime()
        ));
    }
    Ok((bytes, found))
}

/// Znaczniki obrazków spoza `names` w treści przestają być znacznikami (`{image:x}` → `[obrazek x]`).
fn neutralize(body: &str, names: &[(String, String)]) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(i) = rest.find(MARK) {
        out.push_str(&rest[..i]);
        let after = &rest[i + MARK.len()..];
        match after.find('}') {
            Some(end) => {
                let name = &after[..end];
                match names.iter().find(|(n, _)| n == name) {
                    Some((_, saved)) => {
                        out.push_str(MARK);
                        out.push_str(saved);
                        out.push('}');
                    }
                    None => {
                        out.push_str(&tr!("[obrazek {name}]", name = name));
                    }
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str("[obrazek ");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

impl Session {
    pub(super) fn images_on(&self) -> bool {
        self.v3() && self.cfg.features.iter().any(|f| f == "images")
    }

    /// Treść wiadomości z obrazkami z akcji (`images`): obrazki zapisane przez program, znaczniki
    /// zamienione na nazwy rdzenia. Sieć bez `images` – treść bez zmian (okno nie pokazuje
    /// znaczników takich sieci).
    pub(super) fn with_images(&self, args: &Value, body: &str) -> Result<String, String> {
        self.with_images_wait(args, body, false)
    }

    /// Jak [`Self::with_images`]; z `wait` (akcja `message` od rozmówcy, od 0.9.11) także obrazki
    /// doładowywane: `images_wait` (wymaga `id`) – ich znaczniki `{image-wait:<nazwa>}` zostają
    /// (brakujące – na końcu treści), inne znaczniki oczekujące przestają nimi być.
    pub(super) fn with_images_wait(
        &self,
        args: &Value,
        body: &str,
        wait: bool,
    ) -> Result<String, String> {
        if !self.images_on() {
            if args.get("images").is_some_and(|i| !i.is_null())
                || args.get("images_wait").is_some_and(|i| !i.is_null())
            {
                return Err("sieć bez funkcji „images” w protocol.features".into());
            }
            return Ok(body.to_owned());
        }
        let images = parse_images(args)?;
        let waiting = if wait {
            name_list(args, "images_wait")?
        } else if args.get("images_wait").is_some_and(|i| !i.is_null()) {
            return Err("„images_wait” tylko w wiadomości od rozmówcy".into());
        } else {
            Vec::new()
        };
        if !waiting.is_empty() && args.get("id").is_none_or(Value::is_null) {
            return Err("„images_wait” wymaga „id” wiadomości".into());
        }
        if let Some(n) = waiting
            .iter()
            .find(|n| images.iter().any(|i| &i.name == *n))
        {
            return Err(format!(
                "obrazek „{n}” jednocześnie w „images” i „images_wait”"
            ));
        }
        let saved = self.save_images(&images)?;
        let mut out = neutralize_waiting(&neutralize(body, &saved), &waiting);
        // Obrazki bez znacznika w treści – na końcu wiadomości.
        for (name, file) in &saved {
            if !body.contains(&format!("{MARK}{name}}}")) {
                if !out.is_empty() {
                    out.push('\n');
                }
                out.push_str(&format!("{MARK}{file}}}"));
            }
        }
        for name in &waiting {
            let mark = format!("{WAIT_MARK}{name}}}");
            if !body.contains(&mark) {
                if !out.is_empty() && !out.ends_with('}') {
                    out.push('\n');
                }
                out.push_str(&mark);
            }
        }
        Ok(out)
    }

    /// Obrazki zapisane przez program pod nazwą rdzenia: pary (nazwa od wtyczki, plik).
    fn save_images(&self, images: &[Image]) -> Result<Vec<(String, String)>, String> {
        let mut saved: Vec<(String, String)> = Vec::new();
        if !images.is_empty() {
            let host = self.cfg.host.clone().ok_or("obrazki niedostępne")?;
            for img in images {
                let file = format!("{}.{}", hejka_xmpp::sha1_hex(&img.data), img.kind.ext());
                host.save_image(&file, &img.data)?;
                saved.push((img.name.clone(), file));
            }
        }
        Ok(saved)
    }

    /// `message-images` (od 0.9.11): obrazki doładowane do wiadomości `id` od `from` (`images` –
    /// do [`MAX_IMAGES`] w akcji, `missing` – nazwy obrazków, które nie przyjdą). Program podmienia
    /// znaczniki `{image-wait:<nazwa>}` w wierszu i w archiwum.
    pub(super) fn message_images(&mut self, args: &Value) -> Result<(), String> {
        if !self.images_on() {
            return Err("sieć bez funkcji „images” w protocol.features".into());
        }
        let from = str_id(args, "from")?;
        let id = args
            .get("id")
            .and_then(Value::as_str)
            .filter(|i| hejka_xmpp::valid_message_id(i))
            .ok_or("zły „id”")?
            .to_owned();
        let images = parse_images(args)?;
        let missing = name_list(args, "missing")?;
        if let Some(n) = missing
            .iter()
            .find(|n| images.iter().any(|i| &i.name == *n))
        {
            return Err(format!("obrazek „{n}” jednocześnie w „images” i „missing”"));
        }
        if images.is_empty() && missing.is_empty() {
            return Err("brak „images” i „missing”".into());
        }
        let mut filled: Vec<(String, Option<String>)> = self
            .save_images(&images)?
            .into_iter()
            .map(|(n, f)| (n, Some(f)))
            .collect();
        filled.extend(missing.into_iter().map(|n| (n, None)));
        let peer = self.jid(from);
        self.emit(Event::ImagesFilled {
            peer,
            id,
            images: filled,
        });
        Ok(())
    }

    /// `send-image` z okna rozmowy: `to` – kontakt sieci (albo `room` – konferencja, od 0.9.4),
    /// `name`, `data` (base64).
    pub(super) fn send_image(&self, data: &Value) -> Result<Value, String> {
        if !self.images_on() {
            return Err(tr!(
                "Sieć {net} nie przyjmuje obrazków",
                net = self.cfg.name
            ));
        }
        let (key, to) = data
            .get("to")
            .and_then(Value::as_str)
            .and_then(|j| self.send_target(j))
            .ok_or_else(|| tr!("Nieprawidłowy adres odbiorcy obrazka"))?;
        let name = data
            .get("name")
            .and_then(Value::as_str)
            .map(media::safe_file_name)
            .unwrap_or_default();
        let raw = data
            .get("data")
            .and_then(Value::as_str)
            .ok_or_else(|| tr!("Brak danych obrazka"))?;
        let (_, kind) = decode(raw, None)?;
        Ok(self.event(
            "send-image",
            json!({ key: to, "name": name, "type": kind.mime(), "data": raw }),
        ))
    }

    /// `send-images` z okna rozmowy (funkcja `image-album`, od 0.9.10): `to` – kontakt albo
    /// konferencja sieci, `images` – 2 do [`MAX_ALBUM`] obrazków (`name`, `data` w base64), każdy
    /// sprawdzony jak w `send-image`. Wtyczka dostaje je jedną wiadomością sieci.
    pub(super) fn send_images(&self, data: &Value) -> Result<Value, String> {
        if !self.images_on() || !self.has("image-album") {
            return Err(tr!(
                "Sieć {net} nie przyjmuje kilku obrazków w jednej wiadomości",
                net = self.cfg.name
            ));
        }
        let (key, to) = data
            .get("to")
            .and_then(Value::as_str)
            .and_then(|j| self.send_target(j))
            .ok_or_else(|| tr!("Nieprawidłowy adres odbiorcy obrazków"))?;
        let list = match data.get("images") {
            Some(Value::Array(a)) if (2..=MAX_ALBUM).contains(&a.len()) => a,
            _ => {
                return Err(tr!(
                    "Od 2 do {max} obrazków w jednej wiadomości",
                    max = MAX_ALBUM
                ));
            }
        };
        let mut images = Vec::with_capacity(list.len());
        let mut total = 0usize;
        for i in list {
            let name = i
                .get("name")
                .and_then(Value::as_str)
                .map(media::safe_file_name)
                .unwrap_or_default();
            let raw = i
                .get("data")
                .and_then(Value::as_str)
                .ok_or_else(|| tr!("Brak danych obrazka"))?;
            let (bytes, kind) = decode(raw, None)?;
            total += bytes.len();
            if total > MAX_ALBUM_BYTES {
                return Err(tr!(
                    "Obrazki jednej wiadomości razem do {max} MiB",
                    max = MAX_ALBUM_BYTES / (1024 * 1024)
                ));
            }
            images.push(json!({ "name": name, "type": kind.mime(), "data": raw }));
        }
        Ok(self.event("send-images", json!({ key: to, "images": images })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_only_for_images_of_the_message() {
        let saved = [("a.png".to_owned(), "abc.png".to_owned())];
        assert_eq!(
            neutralize("x {image:a.png} y {image:../etc} {image:b", &saved),
            "x {image:abc.png} y [obrazek ../etc] [obrazek b"
        );
        assert_eq!(neutralize("bez znaczników", &[]), "bez znaczników");
    }

    #[test]
    fn waiting_markers_only_for_listed_names() {
        let wait = ["k1".to_owned()];
        assert_eq!(
            neutralize_waiting("a {image-wait:k1} {image-wait:k2} {image-wait:k3", &wait),
            "a {image-wait:k1} [obrazek k2] [obrazek k3"
        );
        let args = json!({ "images_wait": ["a", "b"], "missing": ["a/b"] });
        assert_eq!(name_list(&args, "images_wait").unwrap(), ["a", "b"]);
        assert!(name_list(&args, "missing").is_err());
        assert!(name_list(&json!({ "x": ["a", "a"] }), "x").is_err());
        let many: Vec<String> = (0..=MAX_WAITING).map(|n| format!("n{n}")).collect();
        assert!(name_list(&json!({ "x": many }), "x").is_err());
        assert!(name_list(&json!({}), "x").unwrap().is_empty());
    }

    #[test]
    fn image_data_is_checked() {
        let png = B64.encode(b"\x89PNG\r\n\x1a\n0000");
        assert!(decode(&png, Some("image/png")).is_ok());
        assert!(decode(&png, Some("image/jpeg")).is_err());
        assert!(decode(&B64.encode(b"<svg/>"), None).is_err());
        assert!(decode("%%%", None).is_err());
        let big = B64.encode(vec![0u8; MAX_IMAGE + 1]);
        assert!(decode(&big, None).is_err());
        assert!(image_name_ok("kot-1.png") && !image_name_ok("a/b") && !image_name_ok(""));
    }
}
