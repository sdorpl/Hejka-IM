//! Tekst wiadomości GG 11: zwykły tekst i jego postać XHTML (`<span>…</span>`), którą serwer
//! przyjmuje razem z tekstem. Wiadomości z sieci są obce: zamiana XHTML na tekst nie
//! interpretuje znaczników, tylko je usuwa (`<br>` → nowy wiersz) i rozwija encje.

/// Tekst → XHTML wysyłany razem z wiadomością (znaki specjalne jako encje).
pub fn to_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    out.push_str("<span>");
    for c in text.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\n' => out.push_str("<br>"),
            '\r' => {}
            '\u{a0}' => out.push_str("&nbsp;"),
            c => out.push(c),
        }
    }
    out.push_str("</span>");
    out
}

/// Rozwija encje XML/HTML (nazwane podstawowe i liczbowe). Nieznane zostają bez zmian.
pub fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        // Szukanie w bajtach – cięcie tekstu w połowie znaku UTF-8 kończyło się paniką.
        let Some(end) = rest.bytes().take(12).position(|b| b == b';') else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let name = &rest[1..end];
        let ch = match name {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some('\u{a0}'),
            n if n.starts_with("#x") || n.starts_with("#X") => u32::from_str_radix(&n[2..], 16)
                .ok()
                .and_then(char::from_u32),
            n if n.starts_with('#') => n[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// XHTML wiadomości → tekst: znaczniki usunięte, `<br>` i koniec akapitu → nowy wiersz.
pub fn from_html(html: &str) -> String {
    let mut text = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(i) = rest.find('<') {
        text.push_str(&rest[..i]);
        let Some(end) = rest[i..].find('>') else {
            rest = "";
            break;
        };
        let tag = rest[i + 1..i + end]
            .trim_start_matches('/')
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if tag == "br" || (tag == "p" && rest[i + 1..].starts_with('/')) {
            text.push('\n');
        }
        rest = &rest[i + end + 1..];
    }
    text.push_str(rest);
    unescape(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_to_html_escapes() {
        assert_eq!(
            to_html("a<b> & \"c\"\r\nd"),
            "<span>a&lt;b&gt; &amp; &quot;c&quot;<br>d</span>"
        );
    }

    #[test]
    fn html_to_text_strips_markup() {
        assert_eq!(
            from_html(
                "<span style=\"color:#000\">Cześć<br/>tu &lt;b&gt; &amp; &#261;&#x105;</span>"
            ),
            "Cześć\ntu <b> & ąą"
        );
        assert_eq!(from_html("<p>raz</p><p>dwa</p>"), "raz\ndwa\n");
        assert_eq!(from_html("ucięty <span"), "ucięty ");
        assert_eq!(unescape("a & b &bogus; &#xZZ;"), "a & b &bogus; &#xZZ;");
        // Znaki wielobajtowe tuż po „&” – bez paniki.
        assert_eq!(unescape("&zażółć gęślą;"), "&zażółć gęślą;");
        assert_eq!(unescape("&ąąąąąą&amp;"), "&ąąąąąą&");
    }

    #[test]
    fn round_trip() {
        let t = "Hej <ty>\n& \"ty\" 'też'";
        assert_eq!(from_html(&to_html(t)), t);
    }
}
