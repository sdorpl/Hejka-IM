//! Zmniejszanie obrazka do limitu sieci przed wysłaniem (np. GG – 1 MiB). Obrazek w limicie idzie
//! bez zmian; większy – dekodowany (PNG, JPEG, GIF, WebP; obrót z EXIF), przezroczystość na białym
//! tle, potem JPEG: najpierw dłuższy bok do [`START_EDGE`] i coraz niższa jakość, potem coraz mniejszy
//! obraz, aż zmieści się w limicie (najmniej [`MIN_EDGE`] na dłuższym boku). Animacja GIF – pierwsza
//! klatka.
//!
//! Dane są obce (plik wybrany przez użytkownika, ale dowolny): wejście do [`MAX_SHRINK_INPUT`] bajtów,
//! wymiary do [`MAX_DIMENSION`], pamięć dekodera do [`MAX_DECODE_ALLOC`].

use crate::tr;
use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageReader, Limits, RgbImage};

use crate::media::{self, ImageKind};

/// Największy obrazek, który program zmniejsza (większy idzie tylko jako plik).
pub const MAX_SHRINK_INPUT: usize = 32 * 1024 * 1024;
/// Największy bok dekodowanego obrazka.
pub const MAX_DIMENSION: u32 = 16_384;
/// Najwięcej pamięci na zdekodowany obrazek.
pub const MAX_DECODE_ALLOC: u64 = 512 * 1024 * 1024;
/// Dłuższy bok przy pierwszej próbie (jak klienty komunikatorów – zdjęcie do oglądania na ekranie).
pub const START_EDGE: u32 = 2560;
/// Najmniejszy dłuższy bok – mniejszy obrazek nie ma sensu, wtedy błąd.
pub const MIN_EDGE: u32 = 256;
/// Jakości JPEG kolejnych prób przy jednym rozmiarze.
const QUALITIES: [u8; 4] = [85, 75, 65, 50];

/// Obrazek w limicie `max` bajtów: bez zmian (gdy już się mieści) albo zmniejszony JPEG.
pub fn fit_image(data: Vec<u8>, max: usize) -> Result<(Vec<u8>, ImageKind), String> {
    let kind = media::sniff(&data).ok_or_else(|| tr!("To nie jest obrazek"))?;
    if data.len() <= max {
        return Ok((data, kind));
    }
    if data.len() > MAX_SHRINK_INPUT {
        return Err(tr!(
            "Obrazek jest za duży do zmniejszenia (limit {limit})",
            limit = media::human_size(MAX_SHRINK_INPUT as u64)
        ));
    }
    let rgb = decode(&data)?;
    drop(data);
    shrink(&rgb, max).map(|out| (out, ImageKind::Jpeg))
}

/// Najdłuższy bok miniatury ([`thumbnail`]).
pub const MAX_THUMB_EDGE: u32 = 512;

/// Miniatura obrazka (pasek galerii w rozmowie): JPEG o dłuższym boku najwyżej `edge` (16–[`MAX_THUMB_EDGE`]),
/// obrót z EXIF, przezroczystość na białym tle. Mniejszy obrazek – bez powiększania.
pub fn thumbnail(data: &[u8], edge: u32) -> Result<Vec<u8>, String> {
    media::sniff(data).ok_or_else(|| tr!("To nie jest obrazek"))?;
    if data.len() > MAX_SHRINK_INPUT {
        return Err(tr!("Obrazek jest za duży na miniaturę"));
    }
    let edge = edge.clamp(16, MAX_THUMB_EDGE);
    let rgb = decode(data)?;
    let (w, h) = rgb.dimensions();
    let longest = w.max(h).max(1);
    let scaled;
    let img = if longest > edge {
        let nw = ((u64::from(w) * u64::from(edge)) / u64::from(longest)).max(1) as u32;
        let nh = ((u64::from(h) * u64::from(edge)) / u64::from(longest)).max(1) as u32;
        scaled = image::imageops::thumbnail(&rgb, nw, nh);
        &scaled
    } else {
        &rgb
    };
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, 80)
        .encode_image(img)
        .map_err(|e| tr!("Nie można zrobić miniatury: {error}", error = e))?;
    Ok(out)
}

fn decode(data: &[u8]) -> Result<RgbImage, String> {
    let bad = |e: image::ImageError| tr!("Nie można odczytać obrazka: {error}", error = e);
    let mut reader = ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .map_err(|e| tr!("Nie można odczytać obrazka: {error}", error = e))?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(MAX_DECODE_ALLOC);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(bad)?;
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder).map_err(bad)?;
    img.apply_orientation(orientation);
    Ok(on_white(img))
}

/// RGB bez przezroczystości – piksele przezroczyste na białym tle (JPEG nie ma kanału alfa).
fn on_white(img: DynamicImage) -> RgbImage {
    if !img.color().has_alpha() {
        return img.into_rgb8();
    }
    let rgba = img.into_rgba8();
    let (w, h) = rgba.dimensions();
    RgbImage::from_fn(w, h, |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let mix = |c: u8| ((u16::from(c) * u16::from(a) + 255 * (255 - u16::from(a))) / 255) as u8;
        image::Rgb([mix(r), mix(g), mix(b)])
    })
}

fn shrink(rgb: &RgbImage, max: usize) -> Result<Vec<u8>, String> {
    let (w, h) = rgb.dimensions();
    let longest = w.max(h).max(1);
    let mut edge = longest.min(START_EDGE);
    loop {
        let scaled;
        let img = if edge < longest {
            let nw = ((u64::from(w) * u64::from(edge)) / u64::from(longest)).max(1) as u32;
            let nh = ((u64::from(h) * u64::from(edge)) / u64::from(longest)).max(1) as u32;
            scaled = image::imageops::resize(rgb, nw, nh, FilterType::Triangle);
            &scaled
        } else {
            rgb
        };
        for q in QUALITIES {
            let mut out = Vec::new();
            JpegEncoder::new_with_quality(&mut out, q)
                .encode_image(img)
                .map_err(|e| tr!("Nie można zmniejszyć obrazka: {error}", error = e))?;
            if out.len() <= max {
                return Ok(out);
            }
        }
        if edge <= MIN_EDGE {
            return Err(tr!(
                "Nie można zmniejszyć obrazka do {limit}",
                limit = media::human_size(max as u64)
            ));
        }
        edge = (edge * 3 / 4).max(MIN_EDGE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Szum (prawie nie do skompresowania) – PNG duży mimo średnich wymiarów.
    fn noisy_png(w: u32, h: u32, alpha: bool) -> Vec<u8> {
        let mut s: u32 = 12345;
        let mut next = || {
            s = s.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (s >> 16) as u8
        };
        let img = if alpha {
            DynamicImage::ImageRgba8(image::RgbaImage::from_fn(w, h, |_, _| {
                image::Rgba([next(), next(), next(), next()])
            }))
        } else {
            DynamicImage::ImageRgb8(RgbImage::from_fn(w, h, |_, _| {
                image::Rgb([next(), next(), next()])
            }))
        };
        let mut out = Vec::new();
        img.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
            .unwrap();
        out
    }

    #[test]
    fn thumbnail_small_jpeg_keeps_aspect() {
        let out = thumbnail(&noisy_png(1200, 600, true), 160).unwrap();
        assert_eq!(media::sniff(&out), Some(ImageKind::Jpeg));
        let img = image::load_from_memory(&out).unwrap();
        assert_eq!((img.width(), img.height()), (160, 80));
        // Mniejszy obrazek – bez powiększania; nie-obrazek – błąd.
        let small =
            image::load_from_memory(&thumbnail(&noisy_png(40, 20, false), 160).unwrap()).unwrap();
        assert_eq!((small.width(), small.height()), (40, 20));
        assert!(thumbnail(b"not an image", 160).is_err());
    }

    #[test]
    fn small_image_unchanged() {
        let png = noisy_png(32, 32, false);
        let (out, kind) = fit_image(png.clone(), 1024 * 1024).unwrap();
        assert_eq!((out, kind), (png, ImageKind::Png));
    }

    #[test]
    fn large_image_shrunk_to_limit() {
        let png = noisy_png(3000, 1000, true);
        let max = 1024 * 1024;
        assert!(png.len() > max);
        let (out, kind) = fit_image(png, max).unwrap();
        assert_eq!(kind, ImageKind::Jpeg);
        assert!(out.len() <= max, "{} > {max}", out.len());
        assert_eq!(media::sniff(&out), Some(ImageKind::Jpeg));
        let img = image::load_from_memory(&out).unwrap();
        assert!(img.width() <= START_EDGE && img.width() >= MIN_EDGE);
        // Proporcje zachowane (3:1).
        assert!((img.width() / img.height()).abs_diff(3) == 0);
    }

    #[test]
    fn tiny_limit_shrinks_further() {
        let png = noisy_png(1200, 1200, false);
        let max = 64 * 1024;
        let (out, _) = fit_image(png, max).unwrap();
        assert!(out.len() <= max);
        assert!(image::load_from_memory(&out).unwrap().width() < 1200);
    }

    #[test]
    fn bad_input_is_error() {
        assert!(fit_image(b"not an image".to_vec(), 4).is_err());
        // Nagłówek PNG bez treści – za duży na limit, ale nie da się odczytać.
        let mut fake = b"\x89PNG\r\n\x1a\n".to_vec();
        fake.extend([0u8; 64]);
        assert!(fit_image(fake, 8).is_err());
        // Ponad limit wejścia – bez dekodowania.
        let mut huge = b"\x89PNG\r\n\x1a\n".to_vec();
        huge.resize(MAX_SHRINK_INPUT + 1, 0);
        assert!(fit_image(huge, 1024).unwrap_err().contains("za duży"));
    }

    #[test]
    fn impossible_limit_is_error() {
        let png = noisy_png(600, 600, false);
        assert!(fit_image(png, 100).is_err());
    }
}
