//! Położenie użytkownika: odczyt współrzędnych wpisanych ręcznie albo wklejonych z mapy (`geo:`,
//! OpenStreetMap, Google Maps), zaokrąglanie i odnośnik do mapy. Bez dostępu do systemu – pomiar robi okno
//! programu (`navigator.geolocation`).

use serde::{Deserialize, Serialize};

/// Najdłuższy czytany napis (znaki).
pub const MAX_TEXT: usize = 2048;

/// Punkt na mapie (stopnie, WGS 84).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Position {
    pub lat: f64,
    pub lon: f64,
}

impl Position {
    /// Sprawdzone współrzędne; poza zakresem albo nie liczby – `None`.
    pub fn new(lat: f64, lon: f64) -> Option<Self> {
        let ok = (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon);
        ok.then_some(Self { lat, lon })
    }

    /// Przybliżenie do 0,01° (ok. 1 km) – tyle dostają wtyczki.
    pub fn coarse(self) -> Self {
        self.rounded(100.0)
    }

    fn rounded(self, scale: f64) -> Self {
        // `+ 0.0` – bez „-0”.
        let r = |v: f64| (v * scale).round() / scale + 0.0;
        Self {
            lat: r(self.lat),
            lon: r(self.lon),
        }
    }

    /// Współrzędne z napisu: `52.23, 21.01`, `52,23 21,01`, `geo:…`, adres mapy.
    pub fn parse(text: &str) -> Option<Self> {
        let t = text.trim();
        if t.is_empty() || t.chars().count() > MAX_TEXT {
            return None;
        }
        let low = t.to_ascii_lowercase();
        if let Some(rest) = low.strip_prefix("geo:") {
            return pair(rest.split([';', '?']).next()?);
        }
        if low.starts_with("https://") || low.starts_with("http://") {
            return from_url(&low.replace("%2c", ","));
        }
        pair(t)
    }

    /// Odnośnik do OpenStreetMap ze znacznikiem; najwyżej 5 miejsc po przecinku (ok. 1 m).
    pub fn map_link(self) -> String {
        let p = self.rounded(100_000.0);
        format!(
            "https://www.openstreetmap.org/?mlat={0}&mlon={1}#map=15/{0}/{1}",
            p.lat, p.lon
        )
    }
}

fn number(s: &str) -> Option<f64> {
    let s = s.trim().trim_end_matches('°');
    let digits = s.trim_start_matches(['-', '+']);
    // Same cyfry i kropka: `parse` przyjąłby też „inf”, „nan” i „1e5”.
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    s.parse().ok()
}

/// Dwie liczby: przecinek między nimi albo przecinki dziesiętne i odstęp lub średnik.
fn pair(s: &str) -> Option<Position> {
    let two = |a: &str, b: &str| Position::new(number(a)?, number(b)?);
    let parts: Vec<&str> = s
        .split(|c: char| c.is_whitespace() || c == ';')
        .filter(|p| !p.is_empty())
        .collect();
    if let [a, b] = parts[..]
        && !a.ends_with(',')
        && !b.starts_with(',')
    {
        return two(&a.replace(',', "."), &b.replace(',', "."));
    }
    // `geo:` może mieć trzecią liczbę – wysokość.
    let parts: Vec<&str> = s.split(',').collect();
    match parts[..] {
        [a, b] => two(a, b),
        [a, b, alt] => number(alt).and_then(|_| two(a, b)),
        _ => None,
    }
}

/// Adres mapy: `mlat`/`mlon`, `q`, `query`, `ll`, `#map=z/lat/lon`, `/@lat,lon,…`.
fn from_url(url: &str) -> Option<Position> {
    let (path, hash) = url.split_once('#').unwrap_or((url, ""));
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let get = |k: &str| {
        query
            .split('&')
            .find_map(|p| p.split_once('=').filter(|(n, _)| *n == k).map(|(_, v)| v))
    };
    if let (Some(a), Some(b)) = (get("mlat"), get("mlon")) {
        return Position::new(number(a)?, number(b)?);
    }
    if let Some(p) = ["q", "query", "ll"]
        .iter()
        .find_map(|k| pair(&get(k)?.replace('+', " ")))
    {
        return Some(p);
    }
    if let Some(at) = path.split("/@").nth(1) {
        let mut n = at.split([',', '/']);
        return Position::new(number(n.next()?)?, number(n.next()?)?);
    }
    let map = hash.split('&').find_map(|p| p.strip_prefix("map="))?;
    let mut n = map.split('/').skip(1);
    Position::new(number(n.next()?)?, number(n.next()?)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_typed_and_pasted_positions() {
        for t in [
            "52.23, 21.01",
            "52.23,21.01",
            "52.23 21.01",
            " 52,23 21,01 ",
            "52,23; 21,01",
            "52.23° 21.01°",
            "geo:52.23,21.01",
            "GEO:52.23,21.01,110;u=35",
            "geo:52.23,21.01?z=15",
            "https://www.openstreetmap.org/?mlat=52.23&mlon=21.01#map=15/1/2",
            "https://www.openstreetmap.org/#map=12/52.23/21.01&layers=N",
            "https://www.google.com/maps/@52.23,21.01,15z",
            "https://www.google.com/maps/place/X/@52.23,21.01,15z/data=1",
            "https://maps.google.com/?q=52.23,21.01",
            "https://www.google.com/maps/search/?api=1&query=52.23%2C21.01",
        ] {
            assert_eq!(Position::parse(t), Position::new(52.23, 21.01), "{t}");
        }
        assert_eq!(Position::parse("-33.9, -70.5"), Position::new(-33.9, -70.5));
    }

    #[test]
    fn rejects_other_text() {
        for t in [
            "",
            "Warszawa",
            "52.23",
            "91, 0",
            "0, 181",
            "nan, 1",
            "inf 1",
            "1e1, 2",
            "1, 2, 3, 4",
            "52.23, 21.01, x",
            "https://example.org/",
            "https://maps.google.com/?q=Warszawa",
            "geo:",
        ] {
            assert_eq!(Position::parse(t), None, "{t}");
        }
        assert_eq!(Position::parse(&"1".repeat(MAX_TEXT + 1)), None);
        assert_eq!(Position::new(f64::NAN, 0.0), None);
    }

    #[test]
    fn rounding_and_link() {
        let p = Position::new(52.229_675_6, -0.001).unwrap();
        assert_eq!(p.coarse(), Position::new(52.23, 0.0).unwrap());
        assert!(!p.coarse().lon.is_sign_negative());
        let link = p.map_link();
        assert_eq!(
            link,
            "https://www.openstreetmap.org/?mlat=52.22968&mlon=-0.001#map=15/52.22968/-0.001"
        );
        assert_eq!(Position::parse(&link), Position::new(52.22968, -0.001));
    }
}
