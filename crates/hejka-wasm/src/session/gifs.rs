//! GIF-y sieci wtyczki (API 3): akcje `gif-support`, `gif-results` i `gif-image`, zdarzenia
//! `gif-search`, `gif-get` i `gif-favorite`. Wybrany GIF wysyła się jako zwykła wiadomość z adresem.
//!
//! Granica danych: odpowiedź liczy się tylko na ostatnią prośbę, podgląd – tylko na prośbę
//! i tylko pozycji z wyników; adresy `https://`, plik do [`gif::MAX_PREVIEW`].

use std::collections::HashSet;

use base64::Engine;
use hejka_core::{contact, gif, sticker};
use hejka_xmpp::{Event, GifItem, http};
use serde_json::{Value, json};

use super::{B64, Session, url_host};

/// Najwięcej pozycji w odpowiedzi.
pub const MAX_RESULTS: usize = 50;
/// Najdłuższe szukane słowa.
pub const MAX_QUERY: usize = 100;
/// Znane pozycje wyników (można o nie pytać i dodać je do ulubionych).
const MAX_KNOWN: usize = 2000;
const MAX_NAME: usize = 100;
const LISTS: [&str; 3] = ["trending", "search", "favorites"];

#[derive(Default)]
pub(super) struct Gifs {
    /// Wtyczka ma GIF-y; wartość – czy także ulubione.
    support: Option<bool>,
    request: Option<u64>,
    known: HashSet<String>,
    pending: HashSet<String>,
}

/// `host.gifs` w wiadomości `start`.
pub(super) fn host() -> Value {
    json!({ "formats": ["gif", "webp", "png", "jpeg"], "max": gif::MAX_PREVIEW })
}

fn gif_id(v: &Value) -> Option<String> {
    let id = v.get("id")?.as_str()?;
    sticker::valid_id(id).then(|| id.to_owned())
}

fn item(v: &Value) -> Option<GifItem> {
    let url = v.get("url")?.as_str()?;
    let plain = url.chars().any(|c| c.is_whitespace() || c.is_control());
    if plain || url.len() > http::MAX_URL || !matches!(url_host(url), Ok((_, false))) {
        return None;
    }
    let side = |k: &str| {
        let n = v.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        n.clamp(0.0, 10_000.0) as u32
    };
    Some(GifItem {
        id: gif_id(v)?,
        url: url.to_owned(),
        name: contact::clean_text(v["name"].as_str().unwrap_or(""), MAX_NAME),
        width: side("width"),
        height: side("height"),
    })
}

impl Session {
    /// Akcja `gif-support` (`name`, `favorites`): konto ma wyszukiwarkę GIF-ów.
    pub(super) fn gif_support(&mut self, args: &Value) -> Result<(), String> {
        let name = args.get("name").and_then(Value::as_str).unwrap_or("");
        let favorites = args.get("favorites").and_then(Value::as_bool) == Some(true);
        self.gifs.support = Some(favorites);
        self.emit(Event::GifSupport {
            name: contact::clean_text(name, 64),
            favorites,
        });
        Ok(())
    }

    /// Prośby programu; `None` – zła prośba albo sieć bez GIF-ów.
    pub(super) fn gif_request(&mut self, name: &str, data: &Value) -> Option<Value> {
        let favorites = self.gifs.support?;
        match name {
            "gif-search" => {
                let request = data.get("request")?.as_u64()?;
                let list = data.get("list")?.as_str().filter(|l| LISTS.contains(l))?;
                if list == "favorites" && !favorites {
                    return None;
                }
                let query = data.get("query").and_then(Value::as_str).unwrap_or("");
                self.gifs.request = Some(request);
                let query = contact::clean_text(query, MAX_QUERY);
                Some(self.event(
                    name,
                    json!({ "request": request, "list": list, "query": query }),
                ))
            }
            "gif-get" => {
                let id = gif_id(data).filter(|i| self.gifs.known.contains(i))?;
                self.gifs.pending.insert(id.clone());
                Some(self.event(name, json!({ "id": id })))
            }
            "gif-favorite" if favorites => {
                let id = gif_id(data).filter(|i| self.gifs.known.contains(i))?;
                let on = data.get("on")?.as_bool()?;
                Some(self.event(name, json!({ "id": id, "on": on })))
            }
            _ => None,
        }
    }

    /// Akcja `gif-results`: `request` i `items` albo `error`. Złe i powtórzone pozycje są pomijane.
    pub(super) fn gif_results(&mut self, args: &Value) -> Result<(), String> {
        let request = args.get("request").and_then(Value::as_u64);
        if request.is_none() || request != self.gifs.request {
            // Spóźniona odpowiedź na wcześniejsze szukanie – nic złego.
            return Ok(());
        }
        let result = match args.get("error").and_then(Value::as_str) {
            Some(e) => Err(contact::clean_text(e, 200)),
            None => {
                let list = args
                    .get("items")
                    .and_then(Value::as_array)
                    .filter(|l| l.len() <= MAX_RESULTS)
                    .ok_or_else(|| format!("„items”: lista do {MAX_RESULTS} GIF-ów"))?;
                let mut seen = HashSet::new();
                let items: Vec<GifItem> = list
                    .iter()
                    .filter_map(item)
                    .filter(|g| seen.insert(g.id.clone()))
                    .collect();
                if self.gifs.known.len() + seen.len() > MAX_KNOWN {
                    self.gifs.known.clear();
                    self.gifs.pending.clear();
                }
                self.gifs.known.extend(seen);
                Ok(items)
            }
        };
        self.gifs.request = None;
        self.emit(Event::GifResults {
            request: request.unwrap_or_default(),
            result,
        });
        Ok(())
    }

    /// Akcja `gif-image` (`id`, `data` w base64 albo `null`) na prośbę programu.
    pub(super) fn gif_image(&mut self, args: &Value) -> Result<(), String> {
        let id = gif_id(args).ok_or("zły „id” GIF-a")?;
        if !self.gifs.pending.remove(&id) {
            return Err("podgląd GIF-a bez prośby programu".into());
        }
        let data = args
            .get("data")
            .and_then(Value::as_str)
            .filter(|d| d.len() <= gif::MAX_PREVIEW.div_ceil(3) * 4)
            .and_then(|d| B64.decode(d).ok())
            .filter(|d| gif::check_preview(d).is_some());
        self.emit(Event::GifFile { id, data });
        Ok(())
    }
}
