//! Odczyt archiwum ZIP paczki dodatku (`.hjk`) z pamięci. Paczka pochodzi z zewnątrz, więc:
//! limity liczby plików i rozmiarów (także po rozpakowaniu – ochrona przed „bombą”),
//! ścieżki tylko względne, bez `..`, liter dysków, nazw urządzeń Windows i powtórzeń
//! różniących się wielkością liter. Obsługa metod „bez kompresji” i deflate; ZIP64
//! i szyfrowanie – odmowa. Na podstawie AQQ-RS (`crates/aqq-theme/src/library.rs`), MIT.

use hejka_core::tr;
use std::io::Read;

use crate::Error;

/// Najwięcej plików w paczce.
pub const MAX_ENTRIES: usize = 512;
/// Największy plik po rozpakowaniu – tyle, co moduł WASM wtyczki.
pub const MAX_ENTRY_BYTES: usize = crate::plugin::MAX_MODULE;
/// Najwięcej danych po rozpakowaniu całej paczki.
pub const MAX_TOTAL_BYTES: usize = 64 * 1024 * 1024;
/// Najgłębsze zagnieżdżenie katalogów i najdłuższa nazwa jednego elementu ścieżki.
const MAX_DEPTH: usize = 8;
const MAX_COMPONENT: usize = 100;

/// Plik z paczki: ścieżka względna (elementy rozdzielone `/`) i zawartość.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub data: Vec<u8>,
}

fn u16_at(b: &[u8], at: usize) -> Result<usize, Error> {
    b.get(at..at + 2)
        .map(|s| usize::from(u16::from_le_bytes([s[0], s[1]])))
        .ok_or_else(|| Error::Package(tr!("uszkodzone archiwum ZIP")))
}

fn u32_at(b: &[u8], at: usize) -> Result<usize, Error> {
    b.get(at..at + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize)
        .ok_or_else(|| Error::Package(tr!("uszkodzone archiwum ZIP")))
}

/// Element ścieżki dozwolony w paczce: litery, cyfry, `.`, `_`, `-`, spacja; nie zaczyna się
/// kropką (pliki ukryte, `..`), nie kończy kropką ani spacją, nie jest nazwą urządzenia Windows.
pub fn is_valid_component(c: &str) -> bool {
    const RESERVED: [&str; 6] = ["con", "prn", "aux", "nul", "com", "lpt"];
    let stem = c.split('.').next().unwrap_or("").to_ascii_lowercase();
    let reserved = RESERVED.contains(&stem.as_str())
        || ((stem.starts_with("com") || stem.starts_with("lpt"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit());
    !c.is_empty()
        && c.chars().count() <= MAX_COMPONENT
        && !c.starts_with('.')
        && !c.ends_with('.')
        && !c.ends_with(' ')
        && !reserved
        && c.chars()
            .all(|ch| ch.is_alphanumeric() || matches!(ch, '.' | '_' | '-' | ' '))
}

/// Ścieżka względna z archiwum albo z opisu dodatku: `\` jak `/`, bez pustych elementów;
/// `None`, gdy ścieżka wychodzi poza katalog albo ma niedozwolony element.
pub fn clean_path(raw: &str) -> Option<String> {
    let norm = raw.replace('\\', "/");
    if norm.starts_with('/') || norm.contains(':') {
        return None;
    }
    let parts: Vec<&str> = norm.split('/').filter(|p| !p.is_empty()).collect();
    if parts.is_empty() || parts.len() > MAX_DEPTH || !parts.iter().all(|p| is_valid_component(p)) {
        return None;
    }
    Some(parts.join("/"))
}

/// Wszystkie pliki archiwum (katalogi pomijane), w kolejności katalogu centralnego.
pub fn read(bytes: &[u8]) -> Result<Vec<Entry>, Error> {
    let bad = |m: &str| Error::Package(m.to_owned());
    if bytes.len() < 22 {
        return Err(bad(&tr!("to nie jest archiwum ZIP")));
    }
    // Rekord końcowy: ostatnie 22 bajty plus komentarz do 64 KiB.
    let from = bytes.len().saturating_sub(22 + 65535);
    let eocd = (from..=bytes.len() - 22)
        .rev()
        .find(|&i| &bytes[i..i + 4] == b"PK\x05\x06")
        .ok_or_else(|| bad(&tr!("to nie jest archiwum ZIP")))?;
    let total = u16_at(bytes, eocd + 10)?;
    let cd_size = u32_at(bytes, eocd + 12)?;
    let cd_off = u32_at(bytes, eocd + 16)?;
    if total == 0xFFFF || cd_off == 0xFFFF_FFFF {
        return Err(bad(&tr!("archiwa ZIP64 nie są obsługiwane")));
    }
    if total > MAX_ENTRIES {
        return Err(Error::Package(tr!(
            "za dużo plików w paczce (najwięcej {max})",
            max = MAX_ENTRIES
        )));
    }
    if cd_off.checked_add(cd_size).is_none_or(|end| end > eocd) {
        return Err(bad(&tr!("uszkodzony katalog archiwum ZIP")));
    }

    let mut out: Vec<Entry> = Vec::with_capacity(total);
    let mut seen: std::collections::HashSet<String> =
        std::collections::HashSet::with_capacity(total);
    let mut sum = 0usize;
    let mut pos = cd_off;
    for _ in 0..total {
        if bytes.get(pos..pos + 4) != Some(b"PK\x01\x02") {
            return Err(bad(&tr!("uszkodzony katalog archiwum ZIP")));
        }
        let flags = u16_at(bytes, pos + 8)?;
        let method = u16_at(bytes, pos + 10)?;
        let comp = u32_at(bytes, pos + 20)?;
        let size = u32_at(bytes, pos + 24)?;
        let name_len = u16_at(bytes, pos + 28)?;
        let extra_len = u16_at(bytes, pos + 30)?;
        let comment_len = u16_at(bytes, pos + 32)?;
        let local = u32_at(bytes, pos + 42)?;
        let name = bytes
            .get(pos + 46..pos + 46 + name_len)
            .ok_or_else(|| bad(&tr!("uszkodzony katalog archiwum ZIP")))?;
        let name = std::str::from_utf8(name)
            .map_err(|_| bad(&tr!("nazwa pliku w archiwum nie jest w UTF-8")))?
            .to_owned();
        pos += 46 + name_len + extra_len + comment_len;

        if name.ends_with('/') || name.ends_with('\\') {
            continue;
        }
        if flags & 1 != 0 {
            return Err(bad(&tr!("zaszyfrowane archiwa nie są obsługiwane")));
        }
        let path = clean_path(&name).ok_or_else(|| {
            Error::Package(tr!("niedozwolona ścieżka w paczce: {name}", name = name))
        })?;
        let lower = path.to_lowercase();
        if !seen.insert(lower) {
            return Err(Error::Package(tr!(
                "plik {path} powtarza się w paczce",
                path = path
            )));
        }
        if size > MAX_ENTRY_BYTES || comp > MAX_ENTRY_BYTES {
            return Err(Error::Package(tr!(
                "plik {path} jest za duży (najwięcej {max} MiB)",
                path = path,
                max = MAX_ENTRY_BYTES / 1024 / 1024
            )));
        }
        if bytes.get(local..local + 4) != Some(b"PK\x03\x04") {
            return Err(bad(&tr!("uszkodzony nagłówek pliku w archiwum ZIP")));
        }
        let start = local + 30 + u16_at(bytes, local + 26)? + u16_at(bytes, local + 28)?;
        let raw = bytes
            .get(start..start + comp)
            .ok_or_else(|| bad(&tr!("obcięte dane w archiwum ZIP")))?;
        let data = match method {
            0 => raw.to_vec(),
            8 => {
                let mut buf = Vec::with_capacity(size.min(1 << 20));
                flate2::read::DeflateDecoder::new(raw)
                    .take(MAX_ENTRY_BYTES as u64 + 1)
                    .read_to_end(&mut buf)
                    .map_err(|_| {
                        Error::Package(tr!("uszkodzone dane pliku {path}", path = path))
                    })?;
                buf
            }
            m => {
                return Err(Error::Package(tr!(
                    "nieobsługiwana metoda kompresji ({method}) pliku {path}",
                    method = m,
                    path = path
                )));
            }
        };
        if data.len() > MAX_ENTRY_BYTES || data.len() != size {
            return Err(Error::Package(tr!(
                "rozmiar pliku {path} nie zgadza się z archiwum",
                path = path
            )));
        }
        sum += data.len();
        if sum > MAX_TOTAL_BYTES {
            return Err(Error::Package(tr!(
                "paczka po rozpakowaniu jest za duża (najwięcej {max} MiB)",
                max = MAX_TOTAL_BYTES / 1024 / 1024
            )));
        }
        out.push(Entry { path, data });
    }
    Ok(out)
}

/// Archiwum ZIP do testów i dla autorów dodatków: pliki „bez kompresji” albo deflate.
#[doc(hidden)]
pub fn write(entries: &[(&str, &[u8])], deflate: bool) -> Vec<u8> {
    use std::io::Write;
    let mut out = Vec::new();
    let mut cd = Vec::new();
    for &(name, data) in entries {
        let body = if deflate {
            let mut enc =
                flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
            let _ = enc.write_all(data);
            enc.finish().unwrap_or_default()
        } else {
            data.to_vec()
        };
        let method: u16 = if deflate { 8 } else { 0 };
        let crc = crc32(data);
        let off = out.len() as u32;
        let header = |sig: &[u8], central: bool| {
            let mut h = Vec::new();
            h.extend_from_slice(sig);
            if central {
                h.extend_from_slice(&20u16.to_le_bytes());
            }
            h.extend_from_slice(&20u16.to_le_bytes());
            h.extend_from_slice(&0u16.to_le_bytes());
            h.extend_from_slice(&method.to_le_bytes());
            h.extend_from_slice(&0u32.to_le_bytes());
            h.extend_from_slice(&crc.to_le_bytes());
            h.extend_from_slice(&(body.len() as u32).to_le_bytes());
            h.extend_from_slice(&(data.len() as u32).to_le_bytes());
            h.extend_from_slice(&(name.len() as u16).to_le_bytes());
            h.extend_from_slice(&0u16.to_le_bytes());
            if central {
                h.extend_from_slice(&[0; 6]);
                h.extend_from_slice(&0u32.to_le_bytes());
                h.extend_from_slice(&off.to_le_bytes());
            }
            h.extend_from_slice(name.as_bytes());
            h
        };
        out.extend(header(b"PK\x03\x04", false));
        out.extend_from_slice(&body);
        cd.extend(header(b"PK\x01\x02", true));
    }
    let cd_off = out.len() as u32;
    out.extend_from_slice(&cd);
    out.extend_from_slice(b"PK\x05\x06");
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(cd.len() as u32).to_le_bytes());
    out.extend_from_slice(&cd_off.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_stored_and_deflated() {
        for deflate in [false, true] {
            let zip = write(
                &[("addon.json", b"{}"), ("obrazki/a.png", b"PNG..")],
                deflate,
            );
            let e = read(&zip).unwrap();
            assert_eq!(e.len(), 2);
            assert_eq!(e[1].path, "obrazki/a.png");
            assert_eq!(e[1].data, b"PNG..");
        }
    }

    #[test]
    fn rejects_bad_paths() {
        for name in [
            "../evil",
            "/etc/passwd",
            "C:/x",
            "a/../../b",
            ".ukryty",
            "con.txt",
            "COM1",
            "a/b<c",
            "x.",
        ] {
            assert!(read(&write(&[(name, b"x")], false)).is_err(), "{name}");
        }
        assert_eq!(clean_path("a\\b//c.png").as_deref(), Some("a/b/c.png"));
        assert!(is_valid_component("Uśmiech 1.png"));
    }

    #[test]
    fn rejects_duplicates_and_junk() {
        assert!(read(&write(&[("A.png", b"1"), ("a.png", b"2")], false)).is_err());
        assert!(read(b"nie zip").is_err());
        assert!(read(&[0u8; 100]).is_err());
        let mut zip = write(&[("a.png", b"123456")], false);
        let cut = zip.len() - 40;
        zip.truncate(cut);
        assert!(read(&zip).is_err());
    }

    #[test]
    fn rejects_bombs() {
        let big = vec![0u8; MAX_ENTRY_BYTES + 1];
        let zip = write(&[("a.bin", &big)], true);
        assert!(zip.len() < 100_000);
        assert!(read(&zip).is_err());
    }

    #[test]
    fn crc_matches_reference() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }
}
