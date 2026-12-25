//! Teksty kodu Kotlin (`packaging/android/*.kt`) w języku programu: powiadomienia, ich kanały i przyciski, błędy plików.
//! Usługi i odbiorniki Androida działają też bez rdzenia, więc rdzeń podaje im gotowe tłumaczenia przy starcie,
//! a `Texts.kt` je zapisuje. Kluczem jest polski tekst, jak wszędzie (`docs/TLUMACZENIA.md`).

use std::collections::BTreeMap;

use hejka_core::{i18n, tr_mark};

/// Każdy tekst z wywołań `Texts.of(…)` (pilnuje test).
const TEXTS: &[&str] = &[
    tr_mark!("Rozmowy głosowe i wideo"),
    tr_mark!("Przychodzące rozmowy – z „Odbierz” i „Odrzuć”"),
    tr_mark!("Nieznany rozmówca"),
    tr_mark!("Przychodząca rozmowa wideo"),
    tr_mark!("Przychodząca rozmowa głosowa"),
    tr_mark!("Odrzuć"),
    tr_mark!("Odbierz"),
    tr_mark!("nieprawidłowy identyfikator powiadomienia"),
    tr_mark!("nieprawidłowe miejsce zapisu"),
    tr_mark!("system nie otworzył pliku do zapisu"),
    tr_mark!("nieprawidłowy plik"),
    tr_mark!("system nie otworzył pliku"),
    tr_mark!("plik jest za duży"),
    tr_mark!("nie ma takiego pliku"),
    tr_mark!("system nie utworzył pliku w Pobranych"),
    tr_mark!("brak programu, który otworzy ten plik"),
    tr_mark!("brak programu do przeglądania Pobranych"),
    tr_mark!("Połączenie w tle"),
    tr_mark!(
        "Stałe powiadomienie, dzięki któremu Hejka IM pozostaje połączona po wyjściu z aplikacji"
    ),
    tr_mark!("Łączenie…"),
    tr_mark!("Nowe wiadomości (push)"),
    tr_mark!("Nowe wiadomości – dotknij, aby odebrać"),
    tr_mark!("Wiadomości"),
    tr_mark!(
        "Nowe wiadomości w rozmowach i pokojach – z treścią, odpowiedzią i „Oznacz jako przeczytane”"
    ),
    tr_mark!("Odpowiedz"),
    tr_mark!("Oznacz jako przeczytane"),
    tr_mark!("Nowe wiadomości"),
    tr_mark!("Nowa wiadomość"),
    tr_mark!("Pusta odpowiedź – nic nie wysłano"),
    tr_mark!("Nie wysłano – Hejka IM nie działa. Otwórz program i odpowiedz w rozmowie."),
];

/// Tłumaczenia dla Kotlina: polski tekst → tekst w bieżącym języku. Po polsku (i dla braków) – bez wpisu.
pub fn translated() -> BTreeMap<&'static str, String> {
    TEXTS
        .iter()
        .map(|t| (*t, i18n::tr(t).to_string()))
        .filter(|(polish, text)| polish != text)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// Lista jest dokładnie tym, o co pyta kod Kotlin, a polskich napisów poza `Texts.of` tam nie ma.
    #[test]
    fn kotlin_texts_match_the_list() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../packaging/android");
        let mut used = BTreeSet::new();
        for file in std::fs::read_dir(dir).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_none_or(|e| e != "kt") || path.ends_with("Texts.kt") {
                continue;
            }
            let code = std::fs::read_to_string(&path).unwrap();
            for call in code.split("Texts.of(").skip(1) {
                let mut parts = call.splitn(3, '"');
                let before = parts.next().unwrap();
                assert!(
                    before.trim_end().ends_with(','),
                    "klucz musi być napisem: {before}"
                );
                used.insert(parts.next().unwrap().to_string());
            }
            for line in code.lines().map(str::trim) {
                let skip =
                    line.starts_with("//") || line.starts_with('*') || line.starts_with("/*");
                let polish = line
                    .split('"')
                    .skip(1)
                    .step_by(2)
                    .any(|s| s.contains(|c| "ąćęłńóśźżĄĆĘŁŃÓŚŹŻ".contains(c)));
                assert!(
                    skip || !polish || line.contains("Texts.of(") || line.contains("Log."),
                    "{}: tekst poza Texts.of: {line}",
                    path.display()
                );
            }
        }
        let listed: BTreeSet<String> = TEXTS.iter().map(ToString::to_string).collect();
        assert_eq!(listed.len(), TEXTS.len());
        assert_eq!(listed, used);
        assert!(
            translated().is_empty(),
            "po polsku Kotlin zostaje przy kluczach"
        );
    }
}
