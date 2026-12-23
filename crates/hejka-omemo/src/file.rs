//! Zaszyfrowane pliki (XEP-0454, „aesgcm://”): AES-256-GCM z losowym kluczem i wektorem, które idą tylko
//! w zaszyfrowanej wiadomości – jako fragment adresu (`#` + wektor + klucz szesnastkowo). Na serwerze plików
//! leży sama treść zaszyfrowana ze znacznikiem na końcu.
//!
//! Cały plik jest w pamięci: GCM potwierdza treść dopiero po przeczytaniu całości, a częściowo sprawdzonych
//! danych nie wolno oddać.

use aes_gcm::aead::consts::U16;
use aes_gcm::{AeadInPlace, Aes256Gcm, AesGcm, KeyInit, Nonce};
use rand::RngCore;

use crate::{Error, Result, err};

/// O ile zaszyfrowany plik jest dłuższy od jawnego (znacznik GCM).
pub const TAG_LEN: usize = 16;
const KEY_LEN: usize = 32;

/// Szyfruje plik w miejscu; wynik – fragment adresu z wektorem i kluczem.
pub fn encrypt(data: &mut Vec<u8>) -> Result<String> {
    let mut secret = [0u8; 12 + KEY_LEN];
    rand::rng().fill_bytes(&mut secret);
    let (iv, key) = secret.split_at(12);
    Aes256Gcm::new_from_slice(key)
        .map_err(|_| err("AES"))?
        .encrypt_in_place(Nonce::from_slice(iv), b"", data)
        .map_err(|_| err(tr_mark!("Nie udało się zaszyfrować pliku")))?;
    Ok(secret.iter().map(|b| format!("{b:02x}")).collect())
}

/// Odszyfrowuje plik w miejscu kluczem z fragmentu adresu (wektor 12 B, w starszych programach 16 B).
/// Przy błędzie zawartość `data` jest bez wartości.
pub fn decrypt(data: &mut Vec<u8>, fragment: &str) -> Result<()> {
    let secret = parse(fragment).ok_or_else(|| err(tr_mark!("Nieprawidłowy klucz pliku")))?;
    let (iv, key) = secret.split_at(secret.len() - KEY_LEN);
    let bad = |_| -> Error { err(tr_mark!("Nie udało się odszyfrować pliku")) };
    if iv.len() == 12 {
        Aes256Gcm::new_from_slice(key)
            .map_err(|_| err("AES"))?
            .decrypt_in_place(Nonce::from_slice(iv), b"", data)
            .map_err(bad)
    } else {
        AesGcm::<aes_gcm::aes::Aes256, U16>::new_from_slice(key)
            .map_err(|_| err("AES"))?
            .decrypt_in_place(aes_gcm::Nonce::<U16>::from_slice(iv), b"", data)
            .map_err(bad)
    }
}

/// Losowa nazwa (32 cyfry szesnastkowe) – serwer plików nie poznaje prawdziwej nazwy.
pub fn random_name() -> String {
    format!("{:032x}", rand::random::<u128>())
}

/// Fragment ma poprawną budowę (88 albo 96 cyfr szesnastkowych).
pub fn valid_fragment(fragment: &str) -> bool {
    parse(fragment).is_some()
}

fn parse(fragment: &str) -> Option<Vec<u8>> {
    if !matches!(fragment.len(), 88 | 96) || !fragment.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..fragment.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&fragment[i..i + 2], 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_round_trip_and_tampering() {
        let plain = b"tajny plik".to_vec();
        let mut data = plain.clone();
        let fragment = encrypt(&mut data).unwrap();
        assert_eq!((fragment.len(), data.len()), (88, plain.len() + TAG_LEN));
        assert_ne!(data[..plain.len()], plain[..]);
        let mut back = data.clone();
        decrypt(&mut back, &fragment.to_uppercase()).unwrap();
        assert_eq!(back, plain);
        let mut broken = data.clone();
        broken[0] ^= 1;
        assert!(decrypt(&mut broken, &fragment).is_err());
        let mut short = vec![1, 2, 3];
        assert!(decrypt(&mut short, &fragment).is_err());
    }

    #[test]
    fn legacy_16_byte_iv() {
        let secret = [7u8; 48];
        let mut data = b"stary program".to_vec();
        AesGcm::<aes_gcm::aes::Aes256, U16>::new_from_slice(&secret[16..])
            .unwrap()
            .encrypt_in_place(
                aes_gcm::Nonce::<U16>::from_slice(&secret[..16]),
                b"",
                &mut data,
            )
            .unwrap();
        decrypt(&mut data, &"07".repeat(48)).unwrap();
        assert_eq!(data, b"stary program");
    }

    #[test]
    fn fragments_are_validated() {
        for bad in ["", "zz", &"g".repeat(88), &"0".repeat(90), &"ż".repeat(44)] {
            assert!(!valid_fragment(bad), "{bad}");
        }
        assert!(valid_fragment(&"0a".repeat(44)));
    }
}
