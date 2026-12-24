//! Ankieta w rozmowie sieci z wtyczki (API 3, od programu 0.9.26): pytanie, odpowiedzi z liczbą głosów
//! i własnym głosem. Wtyczka podaje dane polem `poll` wiadomości i akcją `poll-update`; tu – granica
//! danych: identyfikatory, długości, liczba odpowiedzi. Treść wiadomości zostaje zwykłym tekstem
//! (archiwum, powiadomienia, starsze programy) – okno rozmowy rysuje w jej miejscu kartę.

use crate::contact::clean_text;
use crate::tr;
use serde::Serialize;
use serde_json::Value;

/// Najdłuższe pytanie (znaki).
pub const MAX_QUESTION: usize = 300;
/// Najdłuższa odpowiedź (znaki).
pub const MAX_ANSWER: usize = 100;
/// Najwięcej odpowiedzi.
pub const MAX_ANSWERS: usize = 25;
/// Liczniki powyżej – przycięte.
pub const MAX_VOTES: u32 = 9_999_999;

/// Odpowiedź ankiety.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Answer {
    /// Numer z sieci – wraca w zdarzeniu `poll-vote`.
    pub id: u32,
    pub text: String,
    pub votes: u32,
    /// Własny głos.
    pub mine: bool,
}

/// Sprawdzona ankieta.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Poll {
    pub question: String,
    /// Można zaznaczyć kilka odpowiedzi.
    pub multi: bool,
    /// Zakończona – bez głosowania.
    pub closed: bool,
    /// Koniec głosowania (sekundy od 1970, UTC).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ends: Option<i64>,
    pub answers: Vec<Answer>,
}

impl Poll {
    /// Głos z okna: numery odpowiedzi tej ankiety, bez powtórzeń, najwyżej jeden bez `multi`; pusty –
    /// wycofanie głosu.
    pub fn vote(&self, answers: &[u32]) -> Result<Vec<u32>, String> {
        if self.closed {
            return Err(tr!("Ankieta jest zakończona"));
        }
        let mut out: Vec<u32> = Vec::new();
        for a in answers {
            if !self.answers.iter().any(|x| x.id == *a) {
                return Err(tr!("Ankieta nie ma takiej odpowiedzi"));
            }
            if !out.contains(a) {
                out.push(*a);
            }
        }
        if out.len() > 1 && !self.multi {
            return Err(tr!("W tej ankiecie można wybrać jedną odpowiedź"));
        }
        Ok(out)
    }

    /// Własny głos zaznaczony od razu; liczniki poprawia o zmianę, do nowego stanu z sieci.
    pub fn set_mine(&mut self, answers: &[u32]) {
        for a in &mut self.answers {
            let mine = answers.contains(&a.id);
            match (a.mine, mine) {
                (false, true) => a.votes = a.votes.saturating_add(1).min(MAX_VOTES),
                (true, false) => a.votes = a.votes.saturating_sub(1),
                _ => {}
            }
            a.mine = mine;
        }
    }
}

/// Ankieta z danych wtyczki; błąd – tekst dla wtyczki.
pub fn parse(v: &Value) -> Result<Poll, String> {
    let text = |v: &Value, key: &str, max: usize| {
        let t = clean_text(
            v.get(key)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim(),
            max,
        );
        if t.is_empty() {
            Err(tr!("ankieta: brak „{key}”", key = key))
        } else {
            Ok(t)
        }
    };
    let flag = |v: &Value, key: &str| match v.get(key) {
        None | Some(Value::Null) => Ok(false),
        Some(b) => b
            .as_bool()
            .ok_or_else(|| tr!("ankieta: zły „{key}”", key = key)),
    };
    let list = v
        .get("answers")
        .and_then(Value::as_array)
        .filter(|a| (1..=MAX_ANSWERS).contains(&a.len()))
        .ok_or_else(|| {
            tr!(
                "ankieta: „answers” – od 1 do {max} odpowiedzi",
                max = MAX_ANSWERS
            )
        })?;
    let mut answers: Vec<Answer> = Vec::with_capacity(list.len());
    for a in list {
        let id = a
            .get("id")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| !answers.iter().any(|x| x.id == *n))
            .ok_or_else(|| tr!("ankieta: zły albo powtórzony „id” odpowiedzi"))?;
        let votes = match a.get("votes") {
            None | Some(Value::Null) => 0,
            Some(n) => n
                .as_u64()
                .map(|n| n.min(u64::from(MAX_VOTES)) as u32)
                .ok_or_else(|| tr!("ankieta: zły „{key}”", key = "votes"))?,
        };
        answers.push(Answer {
            id,
            text: text(a, "text", MAX_ANSWER)?,
            votes,
            mine: flag(a, "mine")?,
        });
    }
    let ends = match v.get("ends") {
        None | Some(Value::Null) => None,
        // Do końca roku 9999 – dalej okno nie umie pokazać daty.
        Some(t) => Some(
            t.as_i64()
                .filter(|t| (0..253_402_300_800).contains(t))
                .ok_or_else(|| tr!("ankieta: zły „{key}”", key = "ends"))?,
        ),
    };
    Ok(Poll {
        question: text(v, "question", MAX_QUESTION)?,
        multi: flag(v, "multi")?,
        closed: flag(v, "closed")?,
        ends,
        answers,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn poll_is_checked_and_votes_fit_it() {
        let p = parse(
            &json!({ "question": " Kiedy?\u{7} ", "ends": 1_800_000_000, "answers": [
            { "id": 1, "text": "Dziś", "votes": 3, "mine": true },
            { "id": 2, "text": "x".repeat(200), "votes": 99_999_999_999u64 }
        ] }),
        )
        .unwrap();
        assert_eq!(p.question, "Kiedy?");
        assert!(p.answers[0].mine && !p.multi && !p.closed);
        assert_eq!(p.answers[1].text.chars().count(), MAX_ANSWER);
        assert_eq!(p.answers[1].votes, MAX_VOTES);
        assert_eq!(p.vote(&[2, 2]).unwrap(), [2]);
        assert_eq!(p.vote(&[]).unwrap(), [0u32; 0]);
        assert!(p.vote(&[1, 2]).is_err());
        assert!(p.vote(&[7]).is_err());
        let mut voted = p.clone();
        voted.set_mine(&[2]);
        assert_eq!((voted.answers[0].votes, voted.answers[0].mine), (2, false));
        assert!(voted.answers[1].mine);
        let multi = Poll {
            multi: true,
            ..p.clone()
        };
        assert_eq!(multi.vote(&[1, 2]).unwrap(), [1, 2]);
        assert!(Poll { closed: true, ..p }.vote(&[1]).is_err());

        let a = json!([{ "id": 1, "text": "a" }]);
        for bad in [
            json!({ "question": "", "answers": a }),
            json!({ "question": "q", "answers": [] }),
            json!({ "question": "q", "answers": [{ "id": 1, "text": "a" }, { "id": 1, "text": "b" }] }),
            json!({ "question": "q", "answers": [{ "id": -1, "text": "a" }] }),
            json!({ "question": "q", "answers": [{ "id": 1, "text": " " }] }),
            json!({ "question": "q", "answers": [{ "id": 1, "text": "a", "votes": "2" }] }),
            json!({ "question": "q", "answers": a, "multi": 1 }),
            json!({ "question": "q", "answers": a, "ends": -5 }),
            json!("q"),
        ] {
            assert!(parse(&bad).is_err(), "{bad}");
        }
        let many: Vec<Value> = (0..=MAX_ANSWERS)
            .map(|i| json!({ "id": i, "text": "a" }))
            .collect();
        assert!(parse(&json!({ "question": "q", "answers": many })).is_err());
    }
}
