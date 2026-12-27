//! Zapisany tekst programu w innym języku niż bieżący (np. zdarzenie w „Powiadomieniach” sprzed zmiany
//! języka): rozpoznanie zdania z katalogu, odczytanie wartości pól i ułożenie go na nowo.
//!
//! W zapisie jest gotowe zdanie, więc działa też dla wpisów ze starszych wersji i komunikatów z okien.
//! Zdania, którego nie da się rozpoznać (tekst serwera, wtyczki), nie zmieniamy.

use super::{Catalog, Entry, fill, polish_form, slots};

/// Najmniej liter stałego tekstu w zdaniu z polami: „{name}: {text}” pasowałoby do wszystkiego.
const MIN_LETTERS: usize = 5;
/// Pola z innym tekstem programu (powód błędu) – też są tłumaczone.
const NESTED: [&str; 4] = ["error", "reason", "e", "err"];
const MAX_DEPTH: usize = 3;

type Fields = Vec<(String, String)>;

/// Odstępy jak w zapisanym zdarzeniu: jeden wiersz, pojedyncze spacje.
fn squeeze(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Wartości pól, jeśli `text` powstał z `template`; druga liczba – litery stałego tekstu.
fn read(template: &str, text: &str) -> Option<(Fields, usize)> {
    let template = squeeze(template);
    let places = slots(&template);
    let letters = |t: &str| t.chars().filter(|c| c.is_alphabetic()).count();
    let Some(&(first, ..)) = places.first() else {
        return (template == text).then(|| (Fields::new(), letters(text)));
    };
    let mut rest = text.strip_prefix(&template[..first])?;
    let mut score = letters(&template[..first]);
    let mut out = Fields::new();
    for (i, &(_, end, name)) in places.iter().enumerate() {
        let last = i + 1 == places.len();
        let next = places.get(i + 1).map_or(template.len(), |p| p.0);
        let fixed = &template[end..next];
        score += letters(fixed);
        let value = if last {
            rest.strip_suffix(fixed)?
        } else if fixed.is_empty() {
            // Dwa pola obok siebie: nie wiadomo, gdzie kończy się pierwsze.
            return None;
        } else {
            &rest[..rest.find(fixed)?]
        };
        if value.is_empty() || out.iter().any(|(k, v)| k == name && v != value) {
            return None;
        }
        rest = &rest[value.len() + fixed.len()..];
        out.push((name.to_owned(), value.to_owned()));
    }
    (score >= MIN_LETTERS).then_some((out, score))
}

/// Klucz zdania i jego pola: najdokładniejsze dopasowanie w języku `from` (`None` – polski).
fn recognize<'a>(
    text: &str,
    from: Option<&Catalog>,
    keys: &'a Catalog,
) -> Option<(&'a str, &'a Entry, Fields)> {
    let mut best: Option<(&str, &Entry, Fields, usize)> = None;
    for (key, entry) in &keys.texts {
        let mut check = |template: &str| {
            if let Some((fields, score)) = read(template, text)
                && best.as_ref().is_none_or(|b| score > b.3)
            {
                best = Some((key, entry, fields, score));
            }
        };
        match (from.and_then(|c| c.texts.get(key)), entry) {
            (Some(Entry::Text(t)), _) if !t.is_empty() => check(t),
            (Some(Entry::Plural(forms)), _) => forms.values().for_each(|t| check(t)),
            (_, Entry::Plural(_)) => key.split('|').for_each(check),
            (_, Entry::Text(_)) => check(key),
        }
    }
    best.map(|(k, e, f, _)| (k, e, f))
}

fn compose(
    key: &str,
    entry: &Entry,
    to: Option<&Catalog>,
    args: &[(&str, String)],
) -> Option<String> {
    let template = match entry {
        Entry::Text(_) => match to.map(|c| c.texts.get(key)) {
            None => key,
            Some(Some(Entry::Text(t))) if !t.is_empty() => t,
            Some(_) => return None,
        },
        Entry::Plural(_) => {
            let n = args.iter().find(|(k, _)| *k == "n")?.1.parse().ok()?;
            let forms: [&str; 3] = key.split('|').collect::<Vec<_>>().try_into().ok()?;
            match to {
                None => forms[polish_form(n)],
                Some(c) => c.plural(n, forms)?,
            }
        }
    };
    Some(fill(template, args))
}

fn convert(
    text: &str,
    from: Option<&Catalog>,
    to: Option<&Catalog>,
    depth: usize,
) -> Option<String> {
    let text = squeeze(text);
    // Polskie zdania są kluczami każdego katalogu.
    let (key, entry, fields) = recognize(&text, from, from.or(to)?)?;
    let args: Vec<(&str, String)> = fields
        .iter()
        .map(|(name, value)| {
            let nested = (depth < MAX_DEPTH && NESTED.contains(&name.as_str()))
                .then(|| convert(value, from, to, depth + 1))
                .flatten();
            (name.as_str(), nested.unwrap_or_else(|| value.clone()))
        })
        .collect();
    compose(key, entry, to, &args)
}

/// Zdanie programu zapisane w języku `from`, ułożone w języku `to` (`None` – polski). Nierozpoznane
/// albo bez tłumaczenia – `None`.
pub fn restate(text: &str, from: Option<&Catalog>, to: Option<&Catalog>) -> Option<String> {
    convert(text, from, to, 0)
}

/// Czy to zdanie programu w języku `lang` (`None` – polski; wtedy zdania bierzemy z `any`).
pub fn is_written_in(text: &str, lang: Option<&Catalog>, any: &Catalog) -> bool {
    recognize(&squeeze(text), lang, lang.unwrap_or(any)).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn en() -> Catalog {
        Catalog::parse(
            r#"{"language":"en","name":"English","texts":{
            "{name}: {text}":"{name}: {text}",
            "Odebrano plik {file}":"Received file {file}",
            "Zaproszenie od {who}":"Invitation from {who}",
            "Zaproszenie od {who}: {reason}":"Invitation from {who}: {reason}",
            "Brak sieci":"No network",
            "Nie wysłano":"",
            "Utracono połączenie.\nSerwer: {server}\nPowód: {reason}":"Connection lost.\nServer: {server}\nReason: {reason}",
            "Usunięto {n} plik|Usunięto {n} pliki|Usunięto {n} plików":{"one":"{n} file deleted","other":"{n} files deleted"}}}"#,
        )
        .unwrap()
    }

    #[test]
    fn sentences_go_both_ways() {
        let en = en();
        for (pl, other) in [
            ("Brak sieci", "No network"),
            (
                "Odebrano plik raport: maj.pdf",
                "Received file raport: maj.pdf",
            ),
            ("Zaproszenie od Ola", "Invitation from Ola"),
            ("Zaproszenie od Ola: wejdź", "Invitation from Ola: wejdź"),
            // Powód jest też zdaniem programu, a wiersze zapisano jako jeden.
            (
                "Utracono połączenie. Serwer: x.pl Powód: Brak sieci",
                "Connection lost. Server: x.pl Reason: No network",
            ),
            ("Usunięto 1 plik", "1 file deleted"),
            ("Usunięto 3 pliki", "3 files deleted"),
            ("Usunięto 12 plików", "12 files deleted"),
        ] {
            let there = restate(pl, None, Some(&en)).expect(pl);
            assert_eq!(squeeze(&there), other);
            let back = restate(other, Some(&en), None).expect(other);
            assert_eq!(squeeze(&back), pl);
        }
    }

    #[test]
    fn foreign_text_stays() {
        let en = en();
        for text in ["Ola: cześć", "not-authorized", "", "Zaproszenie od "] {
            assert_eq!(restate(text, None, Some(&en)), None, "{text}");
        }
        // Bez tłumaczenia – zostaje polskie; nazwa osoby nie jest zdaniem programu.
        assert_eq!(restate("Nie wysłano", None, Some(&en)), None);
        assert_eq!(
            restate("Zaproszenie od Brak sieci", None, Some(&en)).unwrap(),
            "Invitation from Brak sieci"
        );
        assert!(is_written_in("No network", Some(&en), &en));
        assert!(!is_written_in("No network", None, &en));
    }
}
