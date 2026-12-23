//! Położenie użytkownika dla wtyczki protokołowej (API 3, od 0.9.25): akcja `location-get` i zdarzenie
//! `location-reply`. O zgodę pyta okno programu; sesja przepuszcza prośbę tylko do [`GRANT`] po działaniu
//! użytkownika (polecenie, odpowiedź w oknie, działanie w widoku), jedną na działanie i jedną naraz.
//! Sekcję `location` opisu dodatku sprawdza program. Wtyczka dostaje współrzędne przybliżone do ok. 1 km.

use std::time::Duration;

use hejka_core::location::Position;
use hejka_core::{contact, tr};
use serde_json::{Value, json};

use super::{MAX_REASON, Session, u32_arg};

/// Czas po działaniu użytkownika, w którym wtyczka może poprosić o położenie.
pub const GRANT: Duration = Duration::from_secs(60);

/// Treść `location-reply` z odpowiedzi okna: współrzędne (znowu przybliżone), `refused` albo `error`.
pub fn reply(request: u32, data: &Value) -> Value {
    if let Some(e) = data.get("error").and_then(Value::as_str) {
        return json!({ "request": request, "error": contact::clean_text(e, MAX_REASON) });
    }
    let n = |k: &str| data.get(k).and_then(Value::as_f64);
    match n("lat")
        .zip(n("lon"))
        .and_then(|(a, b)| Position::new(a, b))
        .map(Position::coarse)
    {
        Some(p) => json!({ "request": request, "lat": p.lat, "lon": p.lon }),
        None => json!({ "request": request, "refused": true }),
    }
}

impl Session {
    pub(super) fn location_get(&mut self, args: &Value) -> Result<(), String> {
        let host = self
            .cfg
            .host
            .clone()
            .ok_or_else(|| tr!("położenie niedostępne"))?;
        let request = u32_arg(args, "request").ok_or_else(|| tr!("brak „request”"))?;
        if self.location.is_some() {
            return Err(tr!("okno położenia już jest otwarte"));
        }
        if !self
            .location_grant
            .take()
            .is_some_and(|t| t.elapsed() < GRANT)
        {
            return Err(tr!("o położenie – tylko po działaniu użytkownika"));
        }
        host.location(request)?;
        self.location = Some(request);
        Ok(())
    }

    /// Odpowiedź okna → zdarzenie dla wtyczki; `None` – nikt na nią nie czeka.
    pub(super) fn location_reply(&mut self, data: &Value) -> Option<Value> {
        let request = u32_arg(data, "request").filter(|r| self.location == Some(*r))?;
        self.location = None;
        Some(self.event("location-reply", reply(request, data)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reply_is_coarse_and_checked() {
        assert_eq!(
            reply(1, &json!({ "lat": 52.229_67, "lon": 21.012_2 })),
            json!({ "request": 1, "lat": 52.23, "lon": 21.01 })
        );
        for bad in [
            json!({}),
            json!({ "lat": 91, "lon": 0 }),
            json!({ "lat": "52", "lon": 21 }),
            json!({ "lat": 52 }),
        ] {
            assert_eq!(reply(2, &bad), json!({ "request": 2, "refused": true }));
        }
        assert_eq!(
            reply(3, &json!({ "error": "brak\nusługi" })),
            json!({ "request": 3, "error": "brak usługi" })
        );
    }
}
