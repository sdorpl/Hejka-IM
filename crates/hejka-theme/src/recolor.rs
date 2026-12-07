//! Kolorystyka skórki: przesunięcie barwy, nasycenia i jasności kolorów i obrazków PNG
//! (wzór: suwaki „Kolorystyka stylizacji okien” w oknie dostosowania wyglądu; plan – `docs/PLAN.md`
//! etap 5b, projekt – `docs/ANALIZA.md` § „Skórki a kompozycje AQQ 3.0”).
//!
//! Przeliczanie koloru na podstawie AQQ-RS (`crates/aqq-theme/src/skin.rs`: `shift_color_rgb`,
//! `shift_hsl_rgb`), MIT. Odcienie szarości zostają bez zmian – tekst czarny i biały, cienie i maski
//! skórki się nie przebarwiają.
//!
//! Obrazek PNG jest obcy (z paczki skórki): rozmiar pliku ogranicza arkusz skórki (`skin::MAX_IMAGE`),
//! tutaj – wymiary i pamięć dekodera. Animowane PNG i obrazki w odcieniach szarości zostają bez
//! zmian (przekolorowanie zgubiłoby animację albo niczego by nie zmieniło).

use std::io::Cursor;

use crate::Error;

/// Najdłuższy bok przekolorowywanego obrazka (px).
pub const MAX_SIDE: u32 = 4096;
/// Najwięcej pikseli przekolorowywanego obrazka (4 Mpx – 16 MiB w RGBA).
pub const MAX_PIXELS: u64 = 4 * 1024 * 1024;
/// Pamięć, którą dekoder może zająć (bufor obrazka i pomocnicze).
const DECODER_BYTES: usize = 24 * 1024 * 1024;

/// Ustawienie kolorystyki: barwa 0..360°, nasycenie i jasność −100..100 %.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Recolor {
    hue: i16,
    saturation: i16,
    brightness: i16,
}

impl Recolor {
    /// Wartości spoza zakresu są sprowadzane do zakresu (barwa – modulo 360).
    pub fn new(hue: i16, saturation: i16, brightness: i16) -> Self {
        Self {
            hue: hue.rem_euclid(360),
            saturation: saturation.clamp(-100, 100),
            brightness: brightness.clamp(-100, 100),
        }
    }

    pub fn hue(&self) -> i16 {
        self.hue
    }

    pub fn saturation(&self) -> i16 {
        self.saturation
    }

    pub fn brightness(&self) -> i16 {
        self.brightness
    }

    /// Ustawienie niczego nie zmienia (wartości domyślne).
    pub fn is_identity(&self) -> bool {
        *self == Self::default()
    }

    /// Przelicza kolor RGB. Jasność > 0 rozjaśnia ku bieli, < 0 przyciemnia ku czerni.
    pub fn rgb(&self, rgb: [u8; 3]) -> [u8; 3] {
        if is_gray(rgb) || self.is_identity() {
            return rgb;
        }
        let out = shift_hsl(rgb, self.hue, self.saturation);
        let bp = f64::from(self.brightness) / 100.0;
        if bp == 0.0 {
            return out;
        }
        out.map(|c| {
            let c = f64::from(c);
            let v = if bp > 0.0 {
                c + (255.0 - c) * bp
            } else {
                c * (1.0 + bp)
            };
            v.round().clamp(0.0, 255.0) as u8
        })
    }

    /// Przekolorowuje obrazek PNG; wynik – PNG 8 bitów na kanał (RGB albo RGBA, jak po rozwinięciu
    /// palety). Obrazek bez zmian (ustawienie domyślne, odcienie szarości, animacja) – kopia wejścia.
    pub fn png(&self, data: &[u8]) -> Result<Vec<u8>, Error> {
        if self.is_identity() {
            return Ok(data.to_vec());
        }
        let bad = |e: &dyn std::fmt::Display| Error::Package(format!("obrazek PNG: {e}"));
        let mut decoder = png::Decoder::new_with_limits(
            Cursor::new(data),
            png::Limits {
                bytes: DECODER_BYTES,
            },
        );
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().map_err(|e| bad(&e))?;
        let (width, height, animated) = {
            let info = reader.info();
            (info.width, info.height, info.animation_control.is_some())
        };
        if width > MAX_SIDE
            || height > MAX_SIDE
            || u64::from(width) * u64::from(height) > MAX_PIXELS
        {
            return Err(Error::Package(format!(
                "obrazek PNG {width}×{height} – za duży do przekolorowania (najwięcej {MAX_SIDE} px \
                 na bok)"
            )));
        }
        let (color, depth) = reader.output_color_type();
        let channels = match color {
            png::ColorType::Rgb => 3,
            png::ColorType::Rgba => 4,
            _ => return Ok(data.to_vec()),
        };
        if animated || depth != png::BitDepth::Eight {
            return Ok(data.to_vec());
        }
        let size = reader
            .output_buffer_size()
            .ok_or_else(|| bad(&"za duży obrazek"))?;
        let mut buf = vec![0u8; size];
        let frame = reader.next_frame(&mut buf).map_err(|e| bad(&e))?;
        buf.truncate(frame.buffer_size());
        let line = width as usize * channels;
        for row in buf.chunks_exact_mut(frame.line_size) {
            for p in row[..line].chunks_exact_mut(channels) {
                if channels == 4 && p[3] == 0 {
                    continue;
                }
                let [r, g, b] = self.rgb([p[0], p[1], p[2]]);
                p[..3].copy_from_slice(&[r, g, b]);
            }
        }
        let mut out = Vec::with_capacity(data.len());
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(color);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| bad(&e))?;
        writer.write_image_data(&buf).map_err(|e| bad(&e))?;
        writer.finish().map_err(|e| bad(&e))?;
        Ok(out)
    }
}

fn is_gray(rgb: [u8; 3]) -> bool {
    rgb[0] == rgb[1] && rgb[1] == rgb[2]
}

/// Przesuwa barwę (stopnie) i nasycenie (%) koloru w przestrzeni HSL.
fn shift_hsl(rgb: [u8; 3], hue_deg: i16, sat_pct: i16) -> [u8; 3] {
    if (hue_deg == 0 && sat_pct == 0) || is_gray(rgb) {
        return rgb;
    }
    let [rf, gf, bf] = rgb.map(|c| f64::from(c) / 255.0);
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let d = max - min;
    let l = (max + min) * 0.5;
    if d <= 1e-6 {
        return rgb;
    }
    let mut s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let mut h = if (max - rf).abs() < 1e-9 {
        (gf - bf) / d + if gf < bf { 6.0 } else { 0.0 }
    } else if (max - gf).abs() < 1e-9 {
        (bf - rf) / d + 2.0
    } else {
        (rf - gf) / d + 4.0
    };
    h = (h * 60.0 + f64::from(hue_deg)).rem_euclid(360.0) / 360.0;
    let sp = f64::from(sat_pct.clamp(-100, 100)) / 100.0;
    if sp < 0.0 {
        s *= 1.0 + sp;
    } else {
        s += (1.0 - s) * sp;
    }
    s = s.clamp(0.0, 1.0);
    if s <= 1e-6 {
        let g = (l * 255.0).round().clamp(0.0, 255.0) as u8;
        return [g, g, g];
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let channel = |mut t: f64| -> u8 {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        let v = if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        };
        (v * 255.0).round().clamp(0.0, 255.0) as u8
    };
    [channel(h + 1.0 / 3.0), channel(h), channel(h - 1.0 / 3.0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(width: u32, height: u32, color: png::ColorType, pixels: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, width, height);
        enc.set_color(color);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().unwrap();
        w.write_image_data(pixels).unwrap();
        w.finish().unwrap();
        out
    }

    fn decode(data: &[u8]) -> (png::ColorType, Vec<u8>) {
        let mut r = png::Decoder::new(Cursor::new(data)).read_info().unwrap();
        let mut buf = vec![0; r.output_buffer_size().unwrap()];
        let info = r.next_frame(&mut buf).unwrap();
        buf.truncate(info.buffer_size());
        (info.color_type, buf)
    }

    #[test]
    fn zakresy_i_domyslne() {
        let r = Recolor::new(-30, 500, -500);
        assert_eq!((r.hue(), r.saturation(), r.brightness()), (330, 100, -100));
        assert!(Recolor::new(360, 0, 0).is_identity());
        assert_eq!(Recolor::default().rgb([12, 34, 56]), [12, 34, 56]);
    }

    #[test]
    fn barwa_nasycenie_jasnosc() {
        // Czerwony obrócony o 120° – zielony, o 240° – niebieski.
        assert_eq!(Recolor::new(120, 0, 0).rgb([255, 0, 0]), [0, 255, 0]);
        assert_eq!(Recolor::new(240, 0, 0).rgb([255, 0, 0]), [0, 0, 255]);
        // Nasycenie −100 – szarość o tej samej jasności.
        assert_eq!(Recolor::new(0, -100, 0).rgb([255, 0, 0]), [128, 128, 128]);
        // Jasność ±100 – biel / czerń.
        assert_eq!(Recolor::new(0, 0, 100).rgb([30, 60, 90]), [255, 255, 255]);
        assert_eq!(Recolor::new(0, 0, -100).rgb([30, 60, 90]), [0, 0, 0]);
        // Szarości bez zmian, także przy jasności.
        for g in [[0, 0, 0], [128, 128, 128], [255, 255, 255]] {
            assert_eq!(Recolor::new(90, 50, 50).rgb(g), g);
        }
    }

    #[test]
    fn png_rgba_przekolorowany_przezroczyste_bez_zmian() {
        let src = encode(2, 1, png::ColorType::Rgba, &[255, 0, 0, 255, 255, 0, 0, 0]);
        let out = Recolor::new(120, 0, 0).png(&src).unwrap();
        let (color, px) = decode(&out);
        assert_eq!(color, png::ColorType::Rgba);
        assert_eq!(px, [0, 255, 0, 255, 255, 0, 0, 0]);
    }

    #[test]
    fn png_z_paleta_rozwiniety_do_rgb() {
        let mut src = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut src, 2, 2);
            enc.set_color(png::ColorType::Indexed);
            enc.set_depth(png::BitDepth::Eight);
            enc.set_palette(vec![255, 0, 0, 40, 40, 40]);
            let mut w = enc.write_header().unwrap();
            w.write_image_data(&[0, 1, 1, 0]).unwrap();
        }
        let (color, px) = decode(&Recolor::new(240, 0, 0).png(&src).unwrap());
        assert_eq!(color, png::ColorType::Rgb);
        assert_eq!(&px[..6], [0, 0, 255, 40, 40, 40]);
    }

    #[test]
    fn png_szary_i_domyslne_bez_zmian() {
        let gray = encode(1, 1, png::ColorType::Grayscale, &[77]);
        assert_eq!(Recolor::new(90, 0, 0).png(&gray).unwrap(), gray);
        let rgb = encode(1, 1, png::ColorType::Rgb, &[1, 2, 3]);
        assert_eq!(Recolor::default().png(&rgb).unwrap(), rgb);
    }

    #[test]
    fn png_obcy_odrzucony() {
        let r = Recolor::new(90, 0, 0);
        assert!(r.png(b"\x89PNG").is_err());
        assert!(r.png(b"to nie jest obrazek").is_err());
        // Nagłówek obiecujący 5000×5000 – odmowa przed przydziałem pamięci.
        let mut big = encode(1, 1, png::ColorType::Rgb, &[1, 2, 3]);
        big[16..20].copy_from_slice(&5000u32.to_be_bytes());
        big[20..24].copy_from_slice(&5000u32.to_be_bytes());
        let crc = crc_ihdr(&big[12..29]);
        big[29..33].copy_from_slice(&crc.to_be_bytes());
        let err = r.png(&big).unwrap_err().to_string();
        assert!(err.contains("za duży"), "{err}");
    }

    /// CRC32 fragmentu PNG (typ i dane IHDR) – do poprawienia nagłówka w teście.
    fn crc_ihdr(bytes: &[u8]) -> u32 {
        let mut crc = 0xffff_ffffu32;
        for &b in bytes {
            crc ^= u32::from(b);
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    0xedb8_8320 ^ (crc >> 1)
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }
}
