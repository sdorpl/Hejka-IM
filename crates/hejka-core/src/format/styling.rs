//! Formatowanie wiadomości z innych klientów (XEP-0393): `*pogrubienie*`, `_kursywa_`, `~przekreślenie~`,
//! kod w wierszu, blok kodu i cytat. Reguły inne niż w polu pisania ([`super::from_markup`]): znaki
//! formatujące zostają w treści (zakresy [`Span::mark`]), więc archiwum i schowek mają oryginał.

use super::{Block, MAX_SPANS, Span};

/// Najgłębsze zagnieżdżenie cytatów; dalsze `>` to zwykły tekst.
const MAX_DEPTH: usize = 8;
const FENCE: [char; 3] = ['`'; 3];

/// Wiersz treści (pozycje w znakach): początek, początek po znakach cytatu, koniec bez `\n`.
#[derive(Clone, Copy)]
struct Line {
    start: usize,
    from: usize,
    end: usize,
}

struct Parser<'a> {
    chars: &'a [char],
    spans: Vec<Span>,
}

/// Zakresy stylów treści `text` według XEP-0393; treść się nie zmienia. Najwyżej [`MAX_SPANS`] zakresów –
/// dalsza część długiej wiadomości zostaje bez stylów.
pub fn from_styling(text: &str) -> Vec<Span> {
    // Większość wiadomości nie ma żadnego znaku formatującego.
    if !text.contains(['*', '_', '~', '`', '>']) {
        return Vec::new();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut lines = Vec::new();
    let mut start = 0;
    for line in chars.split(|c| *c == '\n') {
        let end = start + line.len();
        lines.push(Line {
            start,
            from: start,
            end,
        });
        start = end + 1;
    }
    let mut p = Parser {
        chars: &chars,
        spans: Vec::new(),
    };
    p.blocks(&mut lines, 0);
    p.spans.sort_by_key(|s| (s.start, s.end));
    p.spans
}

fn span(start: usize, end: usize) -> Span {
    Span {
        start: u32::try_from(start).unwrap_or(u32::MAX),
        end: u32::try_from(end).unwrap_or(u32::MAX),
        ..Span::default()
    }
}

fn mark(start: usize, end: usize) -> Span {
    Span {
        mark: true,
        ..span(start, end)
    }
}

impl Parser<'_> {
    /// Styl razem ze swoimi znakami – albo wcale, gdy przekroczyłby limit.
    fn push(&mut self, group: impl IntoIterator<Item = Span>) {
        let before = self.spans.len();
        self.spans
            .extend(group.into_iter().filter(|s| s.start < s.end));
        if self.spans.len() > MAX_SPANS {
            self.spans.truncate(before);
        }
    }

    fn full(&self) -> bool {
        self.spans.len() >= MAX_SPANS
    }

    /// Bloki obejmują całe wiersze (z `>` cytatów nadrzędnych) – okno pokazuje je jako akapity.
    fn blocks(&mut self, lines: &mut [Line], depth: usize) {
        let mut i = 0;
        while i < lines.len() && !self.full() {
            let text = &self.chars[lines[i].from..lines[i].end];
            if text.starts_with(&FENCE) {
                // Bez zamknięcia – do końca bloku nadrzędnego.
                let close = (i + 1..lines.len())
                    .find(|j| self.chars[lines[*j].from..lines[*j].end] == FENCE);
                let next = close.unwrap_or(lines.len());
                if next > i + 1 {
                    let code = Span {
                        block: Some(Block::Code),
                        ..span(lines[i + 1].start, lines[next - 1].end)
                    };
                    let fences = [Some(i), close].into_iter().flatten();
                    let fences: Vec<Span> =
                        fences.map(|k| mark(lines[k].from, lines[k].end)).collect();
                    self.push(fences.into_iter().chain([code]));
                }
                i = next + 1;
            } else if text.starts_with(&['>']) && depth < MAX_DEPTH {
                let n = lines[i..]
                    .iter()
                    .take_while(|l| l.from < l.end && self.chars[l.from] == '>')
                    .count();
                let inner = &mut lines[i..i + n];
                let quote = Span {
                    block: Some(Block::Quote),
                    ..span(inner[0].start, inner[n - 1].end)
                };
                let marks: Vec<Span> = inner.iter().map(|l| mark(l.from, l.from + 1)).collect();
                self.push([quote].into_iter().chain(marks));
                for l in inner.iter_mut() {
                    l.from += 1;
                    if l.from < l.end && self.chars[l.from].is_whitespace() {
                        l.from += 1;
                    }
                }
                self.blocks(inner, depth + 1);
                i += n;
            } else {
                self.inline(lines[i].from, lines[i].end);
                i += 1;
            }
        }
    }

    /// Style w wierszu między `a` i `b`. Zagnieżdżenie ma najwyżej cztery poziomy: wewnątrz pary nie ma już
    /// znaku, który mógłby ją zamknąć.
    fn inline(&mut self, a: usize, b: usize) {
        let chars = self.chars;
        // Znaki bez zamknięcia dalej w tym zakresie – bez ponownego szukania do końca (długa treść).
        let mut hopeless: Vec<char> = Vec::new();
        let mut i = a;
        while i < b && !self.full() {
            let c = chars[i];
            let opens = matches!(c, '*' | '_' | '~' | '`')
                && (i == a || chars[i - 1].is_whitespace())
                && i + 1 < b
                && !chars[i + 1].is_whitespace()
                && !hopeless.contains(&c);
            if !opens {
                i += 1;
                continue;
            }
            let close = (i + 1..b).find(|j| chars[*j] == c && !chars[*j - 1].is_whitespace());
            match close {
                None => {
                    hopeless.push(c);
                    i += 1;
                }
                // Para bez treści: żaden z tych znaków niczego nie zaczyna.
                Some(j) if j == i + 1 => i += 2,
                Some(j) => {
                    let whole = span(i, j + 1);
                    let style = match c {
                        '*' => Span {
                            bold: true,
                            ..whole
                        },
                        '_' => Span {
                            italic: true,
                            ..whole
                        },
                        '~' => Span {
                            strike: true,
                            ..whole
                        },
                        _ => Span {
                            code: true,
                            ..span(i + 1, j)
                        },
                    };
                    self.push([style, mark(i, i + 1), mark(j, j + 1)]);
                    if c != '`' {
                        self.inline(i + 1, j);
                    }
                    i = j + 1;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Zakresy bez znaków formatujących: „styl:treść”, a na końcu liczba znaków przygaszonych.
    fn styled(text: &str) -> String {
        let spans = from_styling(text);
        let cut = |s: &Span| -> String {
            let (a, b) = (s.start as usize, s.end as usize);
            text.chars().skip(a).take(b - a).collect()
        };
        let mut out: Vec<String> = spans
            .iter()
            .filter(|s| !s.mark)
            .map(|s| {
                let kind = match s.block {
                    Some(Block::Code) => "pre",
                    Some(_) => "q",
                    None if s.bold => "b",
                    None if s.italic => "i",
                    None if s.strike => "s",
                    None => "c",
                };
                format!("{kind}:{}", cut(s))
            })
            .collect();
        let marks = spans.iter().filter(|s| s.mark).map(|s| s.end - s.start);
        out.push(marks.sum::<u32>().to_string());
        out.join("|")
    }

    #[test]
    fn spans_from_the_specification() {
        for (text, want) in [
            ("plain span", "0"),
            ("*strong span*", "b:*strong span*|2"),
            ("plain _emphasis_ plain", "i:_emphasis_|2"),
            ("`pre` plain *strong*", "c:pre|b:*strong*|4"),
            ("*strong*plain*", "b:*strong*|2"),
            ("* plain *strong*", "b:*strong*|2"),
            ("Everyone ~dis~likes cake.", "s:~dis~|2"),
            ("This is `*monospace*`", "c:*monospace*|2"),
            (
                "*`monospace and bold`*",
                "b:*`monospace and bold`*|c:monospace and bold|4",
            ),
            ("There is no *formatting\nas spans* here", "0"),
            // Nic nie jest stylem.
            ("not strong*", "0"),
            ("*not strong", "0"),
            ("*not \n strong*", "0"),
            ("*not *strong", "0"),
            ("**", "0"),
            ("***", "0"),
            ("****", "0"),
            // Nie znaczniki: nazwy, działania, adresy.
            ("snake_case i a*b*c", "0"),
            ("https://a.pl/_x_/*y*", "0"),
        ] {
            assert_eq!(styled(text), want, "{text}");
        }
    }

    #[test]
    fn blocks_from_the_specification() {
        for (text, want) in [
            (
                "```ignored\n(println \"*Hi*\")\n```\npo *bloku*",
                "pre:(println \"*Hi*\")|b:*bloku*|15",
            ),
            // Bez zamknięcia: do końca cytatu, a następny wiersz jest zwykły.
            (
                "> ```\n> (println)\nzwykły",
                "q:> ```\n> (println)|pre:> (println)|5",
            ),
            ("> That that is, is.\nSaid", "q:> That that is, is.|1"),
            (">> *A*\n> B\nWho?", "q:>> *A*|q:>> *A*\n> B|b:*A*|5"),
            ("```", "0"),
            ("tekst > nie cytat", "0"),
        ] {
            assert_eq!(styled(text), want, "{text}");
        }
        // Zakres cytatu: cały wiersz, znak `>` przygaszony; pozycje w znakach, nie bajtach.
        let s = from_styling("żółć\n> ąę *ś*");
        assert_eq!(
            (s[1].start, s[1].end, s[1].block),
            (5, 13, Some(Block::Quote))
        );
        assert!(s[0].mark && (s[0].start, s[0].end) == (5, 6));
        assert!(s[3].bold || s[2].bold);
    }

    #[test]
    fn long_and_hostile_input_is_bounded() {
        let start = std::time::Instant::now();
        for text in [
            "*a ".repeat(60_000),
            "*a* ".repeat(60_000),
            "*_~`".repeat(60_000),
            ">".repeat(200_000),
            "> \n".repeat(60_000),
            "```\n".repeat(60_000),
            "*a _b ~c `d ".repeat(20_000),
        ] {
            let spans = from_styling(&text);
            assert!(spans.len() <= MAX_SPANS);
            let len = text.chars().count() as u32;
            assert!(spans.iter().all(|s| s.start < s.end && s.end <= len));
        }
        assert!(start.elapsed().as_secs() < 5);
    }
}
