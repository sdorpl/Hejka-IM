//! Podglądy GIF-ów w oknie wyboru: sprawdzenie pliku. Sam GIF wysyła się jako adres w wiadomości.

use crate::media::{self, ImageKind};
use crate::sticker;

/// Największy plik podglądu.
pub const MAX_PREVIEW: usize = 2 * 1024 * 1024;

/// Rodzaj podglądu; `None` – za duży, o złych wymiarach albo nie obrazek.
pub fn check_preview(data: &[u8]) -> Option<ImageKind> {
    if data.len() > MAX_PREVIEW {
        return None;
    }
    media::sniff(data).filter(|k| sticker::image_size_ok(*k, data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previews_are_small_images() {
        let gif = b"GIF89a\x40\x01\x40\x01";
        assert_eq!(check_preview(gif), Some(ImageKind::Gif));
        assert_eq!(check_preview(b"GIF89a\xff\xff\x40\x01"), None);
        assert_eq!(check_preview(b"{}"), None);
        let mut big = gif.to_vec();
        big.resize(MAX_PREVIEW + 1, 0);
        assert_eq!(check_preview(&big), None);
    }
}
