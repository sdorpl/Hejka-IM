//! Rozszerzona wizytówka sieci wtyczki (akcja `vcard`, API 3, od 0.9.21): pola własne sieci
//! (`extra`) i galeria zdjęć profilu (`gallery`) – tylko do oglądania.
//!
//! Granica danych: do [`vcard::MAX_EXTRA`] pól i [`MAX_PHOTOS`] zdjęć; zdjęcie to adres `https://`
//! z hostów `plugin.http`, pobierany przez program bez przekierowań i adresów lokalnych,
//! z nagłówkami jak w `http-request`, do [`MAX_PHOTO`] bajtów; rodzaj obrazka rozpoznaje program
//! po zawartości. Błąd jednego zdjęcia – wpis w dzienniku, reszta zostaje.

use hejka_core::vcard::{self, Extra};
use hejka_core::{contact, media};
use hejka_xmpp::{Event, http};
use serde_json::Value;

use super::{Session, SocketEvent, host_matches, url_host};

/// Najwięcej zdjęć galerii w wizytówce.
pub const MAX_PHOTOS: usize = 16;
/// Największe zdjęcie (bajty).
pub const MAX_PHOTO: usize = 4 * 1024 * 1024;
/// Najdłuższy podpis zdjęcia (znaki).
const MAX_LABEL: usize = 300;

/// Zdjęcie do pobrania.
pub(super) struct Photo {
    url: String,
    label: String,
    headers: Vec<(String, String)>,
}

/// Pola `extra` akcji `vcard`: `[{id, label, value, editable}]`.
pub(super) fn extra(args: &Value) -> Result<Vec<Extra>, String> {
    let list = match args.get("extra") {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(a)) if a.len() <= vcard::MAX_EXTRA => a,
        Some(_) => return Err(format!("„extra”: lista do {} pól", vcard::MAX_EXTRA)),
    };
    let mut out: Vec<Extra> = Vec::new();
    for v in list {
        let e: Extra =
            serde_json::from_value(v.clone()).map_err(|e| format!("złe pole „extra”: {e}"))?;
        if !Extra::id_ok(&e.id) || out.iter().any(|x| x.id == e.id) {
            return Err("„extra”: zły albo powtórzony „id”".into());
        }
        out.push(e);
    }
    Ok(out)
}

impl Session {
    /// Zdjęcia `gallery` akcji `vcard`: `[{url, label, headers}]`.
    pub(super) fn gallery(&self, args: &Value) -> Result<Vec<Photo>, String> {
        let list = match args.get("gallery") {
            None | Some(Value::Null) => return Ok(Vec::new()),
            Some(Value::Array(a)) if a.len() <= MAX_PHOTOS => a,
            Some(_) => return Err(format!("„gallery”: lista do {MAX_PHOTOS} zdjęć")),
        };
        list.iter()
            .map(|p| {
                let url = p
                    .get("url")
                    .and_then(Value::as_str)
                    .filter(|u| u.len() <= http::MAX_URL)
                    .ok_or("„gallery”: zły „url”")?;
                let (host, plain) = url_host(url)?;
                if plain {
                    return Err("„gallery”: tylko https://".into());
                }
                if !self.cfg.http.iter().any(|h| host_matches(h, &host)) {
                    return Err(format!("serwer „{host}” nie jest na liście „http” wtyczki"));
                }
                let label = p.get("label").and_then(Value::as_str).unwrap_or_default();
                Ok(Photo {
                    url: url.to_owned(),
                    label: contact::clean_text(label, MAX_LABEL),
                    headers: self.request_headers(p, false)?,
                })
            })
            .collect()
    }

    /// Pobranie zdjęć w tle (kolejno); nowa wizytówka przerywa pobieranie poprzedniej.
    pub(super) fn fetch_gallery(&mut self, jid: Option<String>, photos: Vec<Photo>) {
        if let Some(t) = self.gallery_task.take() {
            t.abort();
        }
        if photos.is_empty() {
            return;
        }
        let opts = http::Options {
            proxy: self.cfg.network.proxy.clone(),
            allow_local: false,
            no_redirects: true,
            connect_to: self.cfg.http_test,
        };
        let (tx, plugin) = (self.sock_tx.clone(), self.cfg.plugin.clone());
        let task = tokio::spawn(async move {
            for (index, p) in photos.into_iter().enumerate() {
                let r = http::request("GET", &p.url, &p.headers, &[], MAX_PHOTO, &opts).await;
                let data = match r {
                    Ok(r) if r.status == 200 && media::sniff(&r.data).is_some() => r.data,
                    Ok(r) if r.status == 200 => {
                        eprintln!("wtyczka {plugin}: zdjęcie profilu to nie obrazek");
                        continue;
                    }
                    Ok(r) => {
                        eprintln!("wtyczka {plugin}: zdjęcie profilu – kod {}", r.status);
                        continue;
                    }
                    Err(e) => {
                        eprintln!("wtyczka {plugin}: zdjęcie profilu nie pobrane: {e}");
                        continue;
                    }
                };
                let ev = Event::VCardPhoto {
                    jid: jid.clone(),
                    index,
                    label: p.label,
                    data,
                };
                if tx.send(SocketEvent::Photo(Box::new(ev))).await.is_err() {
                    return;
                }
            }
        });
        self.gallery_task = Some(task.abort_handle());
    }
}
