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

use hejka_core::tr;
use std::io::Cursor;

use crate::Error;
use crate::skin::Style;
use crate::template::{Node, Piece};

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
        let bad =
            |e: &dyn std::fmt::Display| Error::Package(tr!("obrazek PNG: {error}", error = e));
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
            return Err(Error::Package(tr!(
                "obrazek PNG {width}×{height} – za duży do przekolorowania (najwięcej {max} px \
                 na bok)",
                width = width,
                height = height,
                max = MAX_SIDE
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
            .ok_or_else(|| bad(&tr!("za duży obrazek")))?;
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

// ------------------------------------------------------------------ cała skórka

impl Recolor {
    /// Przekolorowuje skórkę gotową dla okna: wartości zmiennych, wartości deklaracji arkusza
    /// (selektory bez zmian – `#abc` może być identyfikatorem) i obrazki PNG `data:` w arkuszu
    /// i w szablonach. Obrazek, który się nie przeliczy, zostaje bez zmian.
    pub fn style(&self, style: &Style) -> Style {
        let mut out = style.clone();
        if self.is_identity() {
            return out;
        }
        for (_, value) in &mut out.variables {
            *value = self.css_value(value);
        }
        out.css = self.css(&style.css);
        for tree in out.templates.values_mut() {
            self.node(tree);
        }
        for p in out.plugins.values_mut() {
            for (_, value) in &mut p.variables {
                *value = self.css_value(value);
            }
            p.sheet.css = self.css(&p.sheet.css);
            for tree in p.templates.values_mut() {
                self.node(tree);
            }
        }
        out
    }

    /// Arkusz: kawałki zakończone `{` (selektory, warunki `@`) bez zmian, deklaracje (zakończone
    /// `;` albo `}`) – przekolorowana część po pierwszym `:`.
    fn css(&self, css: &str) -> String {
        let mut out = String::with_capacity(css.len());
        let mut start = 0;
        let mut paren = 0usize;
        for (i, c) in css.char_indices() {
            match c {
                '(' => paren += 1,
                ')' => paren = paren.saturating_sub(1),
                // `;` w `url(data:…;base64,…)` nie kończy deklaracji.
                '{' | '}' | ';' if paren == 0 => {
                    let part = &css[start..i];
                    if c == '{' {
                        out.push_str(part);
                    } else {
                        match part.split_once(':') {
                            Some((name, value)) => {
                                out.push_str(name);
                                out.push(':');
                                out.push_str(&self.css_value(value));
                            }
                            None => out.push_str(part),
                        }
                    }
                    out.push(c);
                    start = i + 1;
                }
                _ => {}
            }
        }
        out.push_str(&css[start..]);
        out
    }

    /// Wartość CSS: kolory `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `rgb()` / `rgba()` z liczbami
    /// i obrazki `url("data:image/png;base64,…")`; reszta bez zmian.
    fn css_value(&self, value: &str) -> String {
        let mut out = String::with_capacity(value.len());
        // Małe litery raz dla całej wartości: `to_ascii_lowercase` nie zmienia długości,
        // więc `lower_all[pos..]` odpowiada bajt w bajt `rest`.
        let lower_all = value.to_ascii_lowercase();
        let mut rest = value;
        while !rest.is_empty() {
            let lower = &lower_all[value.len() - rest.len()..];
            if lower.starts_with("url(") {
                let end = rest.find(')').map_or(rest.len(), |e| e + 1);
                out.push_str(&self.url(&rest[..end]));
                rest = &rest[end..];
            } else if let Some(len) = color_fn_len(lower) {
                out.push_str(&self.color_fn(&rest[..len]));
                rest = &rest[len..];
            } else if rest.starts_with('#') {
                let digits = rest[1..].bytes().take_while(u8::is_ascii_hexdigit).count();
                let boundary = rest[1 + digits..]
                    .chars()
                    .next()
                    .is_none_or(|c| !(c.is_alphanumeric() || c == '-' || c == '_'));
                if matches!(digits, 3 | 4 | 6 | 8) && boundary {
                    out.push_str(&self.hex(&rest[1..1 + digits]));
                } else {
                    out.push_str(&rest[..1 + digits]);
                }
                rest = &rest[1 + digits..];
            } else {
                // Słowo naraz – `rgb(` w środku nazwy (np. `xrgb(`) nie jest kolorem; inny znak – sam.
                let word = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
                let first = rest.chars().next().map_or(1, char::len_utf8);
                let len = if rest.starts_with(word) {
                    rest.char_indices()
                        .find(|&(_, c)| !word(c))
                        .map_or(rest.len(), |(i, _)| i)
                } else {
                    first
                };
                out.push_str(&rest[..len]);
                rest = &rest[len..];
            }
        }
        out
    }

    fn hex(&self, digits: &str) -> String {
        let d: Vec<u8> = digits
            .bytes()
            .map(|b| (b as char).to_digit(16).unwrap_or(0) as u8)
            .collect();
        let (rgb, alpha) = match d.len() {
            3 | 4 => (
                [d[0] * 17, d[1] * 17, d[2] * 17],
                d.get(3).map(|a| format!("{:02x}", a * 17)),
            ),
            _ => (
                [d[0] * 16 + d[1], d[2] * 16 + d[3], d[4] * 16 + d[5]],
                (d.len() == 8).then(|| format!("{:02x}", d[6] * 16 + d[7])),
            ),
        };
        let [r, g, b] = self.rgb(rgb);
        format!("#{r:02x}{g:02x}{b:02x}{}", alpha.unwrap_or_default())
    }

    /// `rgb(…)` / `rgba(…)` z trzema liczbami 0..255 (przecinki albo spacje, krycie po `,` lub `/`).
    fn color_fn(&self, text: &str) -> String {
        let open = text.find('(').unwrap_or(0);
        let inner = &text[open + 1..text.len() - 1];
        let (channels, alpha) = match inner.find('/') {
            Some(at) => (&inner[..at], Some(inner[at..].trim())),
            None => (inner, None),
        };
        let parts: Vec<&str> = channels
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|p| !p.is_empty())
            .collect();
        let nums: Vec<u8> = parts
            .iter()
            .take(3)
            .filter_map(|p| p.parse::<f64>().ok())
            .filter(|f| (0.0..=255.0).contains(f))
            .map(|f| f.round() as u8)
            .collect();
        if nums.len() != 3 || parts.len() > 4 {
            return text.to_owned();
        }
        let [r, g, b] = self.rgb([nums[0], nums[1], nums[2]]);
        let mut tail = String::new();
        if let Some(a) = parts.get(3) {
            tail = format!(", {a}");
        }
        if let Some(a) = alpha {
            tail = format!(" {a}");
        }
        let comma = alpha.is_none();
        let name = &text[..open];
        if comma {
            format!("{name}({r}, {g}, {b}{tail})")
        } else {
            format!("{name}({r} {g} {b}{tail})")
        }
    }

    /// `url(…)` z obrazkiem PNG `data:` – przekolorowany; inne adresy bez zmian.
    fn url(&self, text: &str) -> String {
        let inner = text
            .get(4..text.len().saturating_sub(1))
            .unwrap_or("")
            .trim()
            .trim_matches(|c| c == '"' || c == '\'');
        match self.data_png(inner) {
            Some(uri) => format!("url(\"{uri}\")"),
            None => text.to_owned(),
        }
    }

    fn data_png(&self, uri: &str) -> Option<String> {
        use base64::Engine;
        let b64 = uri.strip_prefix("data:image/png;base64,")?;
        let data = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
        let png = self.png(&data).ok()?;
        Some(crate::data_uri("image/png", &png))
    }

    fn node(&self, node: &mut Node) {
        if let Node::Element { a, c, .. } = node {
            for (name, pieces) in a.iter_mut() {
                if name != "src" {
                    continue;
                }
                for p in pieces.iter_mut() {
                    if let Piece::Text(t) = p
                        && let Some(uri) = self.data_png(t)
                    {
                        *t = uri;
                    }
                }
            }
            for child in c {
                self.node(child);
            }
        }
    }
}

/// Długość `rgb(…)` / `rgba(…)` na początku tekstu (małymi literami).
fn color_fn_len(lower: &str) -> Option<usize> {
    let open = if lower.starts_with("rgba(") {
        5
    } else if lower.starts_with("rgb(") {
        4
    } else {
        return None;
    };
    let close = lower[open..].find(')')?;
    // Zagnieżdżone funkcje (`var()`, `calc()`) – nie liczby, bez zmian.
    (!lower[open..open + close].contains('(')).then_some(open + close + 1)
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
    fn skorka_zmienne_arkusz_i_obrazki() {
        let red = encode(1, 1, png::ColorType::Rgb, &[255, 0, 0]);
        let uri = crate::data_uri("image/png", &red);
        let style = Style {
            variables: vec![
                ("--hk-bg".into(), "#f00".into()),
                ("--hk-accent".into(), "#FF0000cc".into()),
                ("--hk-fg".into(), "#ffffff".into()),
                ("--hk-font".into(), "12px \"Segoe UI\"".into()),
            ],
            css: format!(
                "#bad, .x:hover {{ color: rgb(255, 0, 0); border: 1px solid rgba(255,0,0,0.5) }}\n\
                 @media (pointer: coarse) {{ #fed {{ background: url(\"{uri}\") #f00 }} }}\n\
                 a {{ color: rgb(var(--x)); b: #f00b; c: #ff00; d: #abcdefg; e: xrgb(1,2,3) }}"
            ),
            ..Style::default()
        };
        let r = Recolor::new(120, 0, 0);
        let out = r.style(&style);
        let vars: Vec<&str> = out.variables.iter().map(|(_, v)| v.as_str()).collect();
        assert_eq!(
            vars,
            ["#00ff00", "#00ff00cc", "#ffffff", "12px \"Segoe UI\""]
        );
        // Selektory (`#bad`, `#fed`) bez zmian, deklaracje przekolorowane.
        assert!(
            out.css.starts_with(
                "#bad, .x:hover { color: rgb(0, 255, 0); border: 1px solid rgba(0, 255, 0, 0.5) }"
            ),
            "{}",
            out.css
        );
        assert!(out.css.contains(
            "@media (pointer: coarse) { #fed { background: url(\"data:image/png;base64,"
        ));
        assert!(out.css.contains("\") #00ff00 }"), "{}", out.css);
        assert!(!out.css.contains(&uri), "obrazek przekolorowany");
        assert!(
            out.css.contains(
                "color: rgb(var(--x)); b: #00ff00bb; c: #00ffff00; d: #abcdefg; e: xrgb(1,2,3)"
            ),
            "{}",
            out.css
        );
        // Bez zmian przy ustawieniu domyślnym.
        assert_eq!(Recolor::default().style(&style), style);
        // Obrazek uszkodzony – bez zmian, bez awarii.
        let broken = Style {
            css: "a { b: url(\"data:image/png;base64,AAAA\") }".into(),
            ..Style::default()
        };
        assert_eq!(r.style(&broken).css, broken.css);
        // Kolor w spacjach z kryciem po ukośniku.
        let s2 = Style {
            css: "a { color: rgb(255 0 0 / 50%) }".into(),
            ..Style::default()
        };
        assert_eq!(r.style(&s2).css, "a { color: rgb(0 255 0 / 50%) }");
        // Znaki spoza ASCII przed kolorem i wielkie litery – pozycje się nie rozjeżdżają.
        let s3 = Style {
            css: "a { font-family: \"Zażółć\" RGB(255,0,0) #F00 }".into(),
            ..Style::default()
        };
        assert_eq!(
            r.style(&s3).css,
            "a { font-family: \"Zażółć\" RGB(0, 255, 0) #00ff00 }"
        );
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
