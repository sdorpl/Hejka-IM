//! Dostawcy zapasowego serwera TURN z krótkotrwałymi danymi logowania (2026-12-21, prośba użytkownika).
//! Przed rozmową ponowioną przez zapasowy serwer program pobiera od dostawcy świeże dane
//! (adresy, login, hasło) kluczem użytkownika – klucz zostaje w programie (`secrets.json`), do rozmowy
//! trafiają tylko dane na kilka minut. Tu: opis dostawców, budowa zapytania i odczyt odpowiedzi
//! (bez sieci – zapytanie wysyła program). Dokumentacja dostawców (sprawdzona 2026-12-21):
//! - Cloudflare Realtime TURN – `POST rtc.live.cloudflare.com/v1/turn/keys/<klucz>/credentials/generate-ice-servers`,
//!   `Bearer` z sekretem klucza, `{"ttl"}` (60 s – 48 h), odpowiedź `{"iceServers": [...]}`;
//! - rstream – `POST rstream.io/api/projects/tunnels/resolve/<projekt>/turn-server/credentials`,
//!   `Bearer` z tokenem, `{"ttlSeconds"}` (1 – 3600 s), odpowiedź `{"urls", "username", "credential"}`;
//! - Metered – `GET <aplikacja>.metered.live/api/v1/turn/credentials?apiKey=…`, odpowiedź – tablica serwerów;
//! - Twilio Network Traversal – `POST api.twilio.com/2010-04-01/Accounts/<SID>/Tokens.json`, Basic
//!   (klucz API albo SID i token), `Ttl` w formularzu, odpowiedź `{"ice_servers": [...]}`;
//! - Xirsys – `PUT global.xirsys.net/_turn/<kanał>?webrtc=1&expire=…`, Basic `ident:secret`,
//!   odpowiedź `{"s": "ok", "v": {"iceServers": [...]}}`.

use crate::{tr, tr_mark};
use serde_json::Value;

use crate::settings::{IceEntry, parse_ice_url};

/// Ważność pobieranych danych (s): na zestawienie rozmowy wystarczy, przedłużanie przydziału
/// w trakcie rozmowy nie wymaga nowych danych u tych dostawców.
pub const TTL_SECS: u32 = 600;
/// Najwięcej serwerów z odpowiedzi.
pub const MAX_SERVERS: usize = 8;
/// Największa odpowiedź dostawcy (bajty).
pub const MAX_RESPONSE: usize = 64 * 1024;

/// Dostawca zapasowego TURN.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    /// Własny serwer: adres, login i hasło z ustawień (bez pobierania).
    Custom,
    Cloudflare,
    Rstream,
    Metered,
    Twilio,
    Xirsys,
}

/// Opis dostawcy dla okna ustawień.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ProviderInfo {
    pub id: &'static str,
    #[serde(serialize_with = "crate::i18n::serialize_tr")]
    pub name: &'static str,
    /// Etykieta pola identyfikatora (zapisywanego w ustawieniach).
    #[serde(serialize_with = "crate::i18n::serialize_tr")]
    pub key_label: &'static str,
    /// Etykieta pola sekretu (zapisywanego w `secrets.json`).
    #[serde(serialize_with = "crate::i18n::serialize_tr")]
    pub secret_label: &'static str,
    /// Strona, na której zakłada się klucz.
    pub site: &'static str,
    /// Krótko: darmowy limit i ceny (stan z 2026-12-21).
    #[serde(serialize_with = "crate::i18n::serialize_tr")]
    pub note: &'static str,
}

pub const PROVIDERS: [ProviderInfo; 6] = [
    ProviderInfo {
        id: "custom",
        name: tr_mark!("Własny serwer"),
        key_label: "",
        secret_label: "",
        site: "",
        note: tr_mark!(
            "Adres, login i hasło wpisane na stałe (np. własny coturn albo darmowy ExpressTURN)."
        ),
    },
    ProviderInfo {
        id: "cloudflare",
        name: "Cloudflare",
        key_label: tr_mark!("Identyfikator klucza TURN"),
        secret_label: tr_mark!("Sekret klucza (API token)"),
        site: "https://dash.cloudflare.com/?to=/:account/calls",
        note: tr_mark!(
            "1000 GB miesięcznie bez opłat, potem 0,05 USD za GB; porty 3478, 80 i 443."
        ),
    },
    ProviderInfo {
        id: "rstream",
        name: "rstream",
        key_label: tr_mark!("Projekt (endpoint)"),
        secret_label: tr_mark!("Token (uprawnienie turn.credentials.create)"),
        site: "https://rstream.io/",
        note: tr_mark!("Plan darmowy: 5 GB TURN miesięcznie."),
    },
    ProviderInfo {
        id: "metered",
        name: "Metered",
        key_label: tr_mark!("Nazwa aplikacji (…metered.live)"),
        secret_label: tr_mark!("Klucz API"),
        site: "https://www.metered.ca/stun-turn",
        note: tr_mark!("Porty 80 i 443; limit zależny od planu."),
    },
    ProviderInfo {
        id: "twilio",
        name: "Twilio",
        key_label: "Account SID",
        secret_label: tr_mark!("Klucz API i sekret („SK…:sekret”) albo Auth Token"),
        site: "https://www.twilio.com/stun-turn",
        note: tr_mark!("Płatny za GB; dane ważne do 24 h."),
    },
    ProviderInfo {
        id: "xirsys",
        name: "Xirsys",
        key_label: tr_mark!("Kanał"),
        secret_label: tr_mark!("Ident i sekret („ident:sekret”)"),
        site: "https://xirsys.com/",
        note: tr_mark!("Konto darmowe dla programistów; porty 80, 443, 3478 i 5349."),
    },
];

impl Provider {
    pub fn from_id(id: &str) -> Option<Self> {
        Some(match id {
            "custom" => Self::Custom,
            "cloudflare" => Self::Cloudflare,
            "rstream" => Self::Rstream,
            "metered" => Self::Metered,
            "twilio" => Self::Twilio,
            "xirsys" => Self::Xirsys,
            _ => return None,
        })
    }

    pub fn info(self) -> &'static ProviderInfo {
        let i = match self {
            Self::Custom => 0,
            Self::Cloudflare => 1,
            Self::Rstream => 2,
            Self::Metered => 3,
            Self::Twilio => 4,
            Self::Xirsys => 5,
        };
        &PROVIDERS[i]
    }
}

/// Identyfikator (klucz, projekt, aplikacja, SID, kanał): wchodzi do adresu zapytania, więc tylko
/// litery, cyfry, `-`, `_` i `.` (bez `..`), do 128 znaków.
pub fn key_ok(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 128
        && !key.contains("..")
        && !key.starts_with('.')
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Uwierzytelnienie zapytania (nagłówek składa program – sekret nie trafia do komunikatów).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Auth {
    None,
    Bearer(String),
    /// Basic: użytkownik i hasło (przed kodowaniem base64).
    Basic(String, String),
}

/// Zapytanie o dane TURN.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub method: &'static str,
    pub url: String,
    pub auth: Auth,
    pub content_type: Option<&'static str>,
    pub body: Vec<u8>,
}

/// Zapytanie dostawcy `p` z identyfikatorem `key` i sekretem `secret`.
pub fn request(p: Provider, key: &str, secret: &str) -> Result<Request, String> {
    if p == Provider::Custom {
        return Err(tr!("Własny serwer nie pobiera danych"));
    }
    let key = key.trim();
    let secret = secret.trim();
    if !key_ok(key) {
        return Err(tr!(
            "Nieprawidłowe pole „{field}”",
            field = crate::i18n::tr(p.info().key_label)
        ));
    }
    if secret.is_empty() || secret.len() > 512 || secret.chars().any(char::is_control) {
        return Err(tr!(
            "Brak albo nieprawidłowe pole „{field}”",
            field = crate::i18n::tr(p.info().secret_label)
        ));
    }
    let pair = |what: &str| {
        secret
            .split_once(':')
            .filter(|(a, b)| !a.is_empty() && !b.is_empty())
            .map(|(a, b)| (a.to_owned(), b.to_owned()))
            .ok_or_else(|| tr!("Sekret w postaci „{what}”", what = what))
    };
    let json = |v: Value| Some(v.to_string().into_bytes());
    let (method, url, auth, content_type, body) = match p {
        Provider::Custom => unreachable!(),
        Provider::Cloudflare => (
            "POST",
            format!(
                "https://rtc.live.cloudflare.com/v1/turn/keys/{key}/credentials/generate-ice-servers"
            ),
            Auth::Bearer(secret.to_owned()),
            Some("application/json"),
            json(serde_json::json!({ "ttl": TTL_SECS })),
        ),
        Provider::Rstream => (
            "POST",
            format!(
                "https://rstream.io/api/projects/tunnels/resolve/{key}/turn-server/credentials"
            ),
            Auth::Bearer(secret.to_owned()),
            Some("application/json"),
            json(serde_json::json!({ "ttlSeconds": TTL_SECS })),
        ),
        Provider::Metered => {
            if !secret
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            {
                return Err(tr!("Nieprawidłowy klucz API"));
            }
            (
                "GET",
                format!("https://{key}.metered.live/api/v1/turn/credentials?apiKey={secret}"),
                Auth::None,
                None,
                None,
            )
        }
        Provider::Twilio => {
            // Klucz API („SK…:sekret”) albo sam Auth Token konta (użytkownik = SID).
            let (user, pass) =
                pair("SK…:sekret").unwrap_or_else(|_| (key.to_owned(), secret.to_owned()));
            (
                "POST",
                format!("https://api.twilio.com/2010-04-01/Accounts/{key}/Tokens.json"),
                Auth::Basic(user, pass),
                Some("application/x-www-form-urlencoded"),
                Some(format!("Ttl={TTL_SECS}").into_bytes()),
            )
        }
        Provider::Xirsys => {
            let (user, pass) = pair("ident:sekret")?;
            (
                "PUT",
                format!("https://global.xirsys.net/_turn/{key}?webrtc=1&expire={TTL_SECS}"),
                Auth::Basic(user, pass),
                None,
                None,
            )
        }
    };
    Ok(Request {
        method,
        url,
        auth,
        content_type,
        body: body.unwrap_or_default(),
    })
}

/// Serwery z odpowiedzi dostawcy (kod `status`, treść `body`). Odpowiedź jest obca: tylko poprawne
/// adresy `stun:`/`turn:`/`turns:`, login i hasło przycięte, najwyżej [`MAX_SERVERS`].
pub fn parse(p: Provider, status: u16, body: &[u8]) -> Result<Vec<IceEntry>, String> {
    let name = p.info().name;
    let v: Option<Value> = serde_json::from_slice(body).ok();
    if !(200..300).contains(&status) {
        let why = v
            .as_ref()
            .and_then(|v| {
                ["error", "message", "v"]
                    .iter()
                    .find_map(|k| v.get(*k).and_then(Value::as_str))
                    .or_else(|| v.pointer("/errors/0/message").and_then(Value::as_str))
            })
            .map(|s| {
                s.chars()
                    .filter(|c| !c.is_control())
                    .take(120)
                    .collect::<String>()
            });
        let what = match status {
            401 | 403 => tr!("zły klucz albo brak uprawnień"),
            404 => tr!("nie ma takiego klucza, projektu albo aplikacji"),
            429 => tr!("za dużo zapytań"),
            _ => tr!("błąd dostawcy"),
        };
        return Err(match why {
            Some(w) if !w.is_empty() => tr!(
                "{name}: {what} (kod {status}: {error})",
                name = name,
                what = what,
                status = status,
                error = w
            ),
            _ => tr!(
                "{name}: {what} (kod {status})",
                name = name,
                what = what,
                status = status
            ),
        });
    }
    let v = v.ok_or_else(|| tr!("{name}: nieczytelna odpowiedź", name = name))?;
    if p == Provider::Xirsys && v.get("s").and_then(Value::as_str) != Some("ok") {
        let w = v
            .get("v")
            .and_then(Value::as_str)
            .map_or_else(|| tr!("błąd"), str::to_owned);
        return Err(format!(
            "{name}: {}",
            w.chars().take(120).collect::<String>()
        ));
    }
    let list = match p {
        Provider::Cloudflare => v.get("iceServers").cloned(),
        Provider::Rstream | Provider::Metered => Some(v),
        Provider::Twilio => v.get("ice_servers").cloned(),
        Provider::Xirsys => v.pointer("/v/iceServers").cloned(),
        Provider::Custom => None,
    }
    .ok_or_else(|| tr!("{name}: brak serwerów w odpowiedzi", name = name))?;
    let mut out = Vec::new();
    let entries: Vec<&Value> = match &list {
        Value::Array(a) => a.iter().collect(),
        o @ Value::Object(_) => vec![o],
        _ => Vec::new(),
    };
    let clean = |v: Option<&Value>| {
        v.and_then(Value::as_str)
            .filter(|s| s.len() <= 512 && !s.chars().any(char::is_control))
            .unwrap_or_default()
            .to_owned()
    };
    for e in entries {
        let urls: Vec<&str> = match e.get("urls").or_else(|| e.get("url")) {
            Some(Value::String(s)) => vec![s.as_str()],
            Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).collect(),
            _ => Vec::new(),
        };
        let username = clean(e.get("username"));
        let password = clean(e.get("credential").or_else(|| e.get("password")));
        for url in urls {
            let Some(u) = parse_ice_url(url) else {
                continue;
            };
            let turn = u.kind != "stun";
            if turn && (username.is_empty() || password.is_empty()) {
                continue;
            }
            let entry = IceEntry {
                url: url.trim().to_owned(),
                username: if turn {
                    username.clone()
                } else {
                    String::new()
                },
                password: if turn {
                    password.clone()
                } else {
                    String::new()
                },
            };
            if out.len() < MAX_SERVERS && !out.contains(&entry) {
                out.push(entry);
            }
        }
    }
    if !out
        .iter()
        .any(|e| !e.url.to_ascii_lowercase().starts_with("stun:"))
    {
        return Err(tr!("{name}: brak serwera TURN w odpowiedzi", name = name));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn providers_known() {
        for p in PROVIDERS {
            assert_eq!(Provider::from_id(p.id).unwrap().info().id, p.id);
        }
        assert_eq!(Provider::from_id("google"), None);
    }

    #[test]
    fn key_must_be_safe_in_url() {
        assert!(key_ok("abc-123_x.y"));
        for bad in ["", "a/b", "a?b", "..", "a..b", ".a", "a b", "ą", "a@b"] {
            assert!(!key_ok(bad), "{bad}");
        }
        assert!(request(Provider::Cloudflare, "a/../b", "s").is_err());
        assert!(request(Provider::Cloudflare, "abc", "").is_err());
        assert!(request(Provider::Cloudflare, "abc", "a\nb").is_err());
        assert!(request(Provider::Custom, "abc", "s").is_err());
        assert!(request(Provider::Xirsys, "chan", "no-colon").is_err());
        assert!(request(Provider::Metered, "app", "k&x=1").is_err());
    }

    #[test]
    fn requests() {
        let r = request(Provider::Cloudflare, "kid", "sek").unwrap();
        assert_eq!(r.method, "POST");
        assert_eq!(
            r.url,
            "https://rtc.live.cloudflare.com/v1/turn/keys/kid/credentials/generate-ice-servers"
        );
        assert_eq!(r.auth, Auth::Bearer("sek".into()));
        assert_eq!(r.body, br#"{"ttl":600}"#);
        let r = request(Provider::Rstream, "proj", "tok").unwrap();
        assert!(r.url.ends_with("/resolve/proj/turn-server/credentials"));
        assert_eq!(r.body, br#"{"ttlSeconds":600}"#);
        let r = request(Provider::Metered, "app", "KEY1").unwrap();
        assert_eq!(
            r.url,
            "https://app.metered.live/api/v1/turn/credentials?apiKey=KEY1"
        );
        assert_eq!(r.auth, Auth::None);
        let r = request(Provider::Twilio, "AC1", "SK1:sec").unwrap();
        assert_eq!(r.auth, Auth::Basic("SK1".into(), "sec".into()));
        assert_eq!(r.body, b"Ttl=600");
        let r = request(Provider::Twilio, "AC1", "token").unwrap();
        assert_eq!(r.auth, Auth::Basic("AC1".into(), "token".into()));
        let r = request(Provider::Xirsys, "chan", "id:sec").unwrap();
        assert_eq!(r.method, "PUT");
        assert_eq!(
            r.url,
            "https://global.xirsys.net/_turn/chan?webrtc=1&expire=600"
        );
    }

    #[test]
    fn parse_cloudflare() {
        let body = br#"{"iceServers":[{"urls":["stun:stun.cloudflare.com:3478"]},
            {"urls":["turn:turn.cloudflare.com:3478?transport=udp","turns:turn.cloudflare.com:443?transport=tcp","bad:x"],
             "username":"u","credential":"c"}]}"#;
        let l = parse(Provider::Cloudflare, 201, body).unwrap();
        assert_eq!(l.len(), 3);
        assert_eq!(l[0].username, "");
        assert_eq!(l[2].url, "turns:turn.cloudflare.com:443?transport=tcp");
        assert_eq!((l[2].username.as_str(), l[2].password.as_str()), ("u", "c"));
    }

    #[test]
    fn parse_others() {
        let r = br#"{"urls":["turn:r.example:3478"],"username":"u","credential":"c","ttl":600}"#;
        assert_eq!(parse(Provider::Rstream, 200, r).unwrap().len(), 1);
        let m = br#"[{"urls":"stun:a.metered.live:80"},{"urls":"turn:a.metered.live:443?transport=tcp","username":"u","credential":"c"}]"#;
        assert_eq!(parse(Provider::Metered, 200, m).unwrap().len(), 2);
        let t = br#"{"ice_servers":[{"urls":"turn:global.turn.twilio.com:443?transport=tcp","username":"u","credential":"c"}]}"#;
        assert_eq!(parse(Provider::Twilio, 201, t).unwrap().len(), 1);
        let x = br#"{"s":"ok","v":{"iceServers":[{"username":"u","credential":"c","urls":["turn:x.xirsys.com:80?transport=udp"]}]}}"#;
        assert_eq!(parse(Provider::Xirsys, 200, x).unwrap().len(), 1);
        let xe = br#"{"s":"error","v":"auth_failed"}"#;
        assert!(
            parse(Provider::Xirsys, 200, xe)
                .unwrap_err()
                .contains("auth_failed")
        );
    }

    #[test]
    fn parse_errors() {
        let e = parse(Provider::Metered, 401, br#"{"error":"Invalid API Key"}"#).unwrap_err();
        assert!(
            e.contains("zły klucz") && e.contains("Invalid API Key"),
            "{e}"
        );
        assert!(parse(Provider::Cloudflare, 200, b"<html>").is_err());
        // Bez TURN (sam STUN albo TURN bez danych logowania) – błąd: zapas nic by nie dał.
        assert!(
            parse(
                Provider::Cloudflare,
                200,
                br#"{"iceServers":[{"urls":"stun:s:3478"}]}"#
            )
            .is_err()
        );
        assert!(
            parse(
                Provider::Cloudflare,
                200,
                br#"{"iceServers":[{"urls":"turn:s:3478"}]}"#
            )
            .is_err()
        );
        let many: Vec<String> = (0..20)
            .map(|i| format!("\"turn:h{i}.example:3478\""))
            .collect();
        let body = format!(
            r#"{{"iceServers":[{{"urls":[{}],"username":"u","credential":"c"}}]}}"#,
            many.join(",")
        );
        assert_eq!(
            parse(Provider::Cloudflare, 200, body.as_bytes())
                .unwrap()
                .len(),
            MAX_SERVERS
        );
    }
}
