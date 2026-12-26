//! Obrazki i nagrania z odnośników w wiadomości (API 3, `media`, program 0.8.7): sieć podaje
//! bezpośredni odnośnik do pliku (np. załącznik Dysku GG), sesja pobiera go sama, a program pokazuje
//! obrazek albo odtwarzacz w oknie rozmowy ([`super::PluginHost::chat_media`]).
//!
//! Granica danych: tylko w sieci z funkcją `files`, najwyżej [`MAX_MEDIA_LINKS`] odnośników na
//! wiadomość, adres `https://` z hostów `plugin.http`, bez przekierowań i adresów lokalnych,
//! z nagłówków – tylko `User-Agent` i `Cookie` (jedna para `nazwa=wartość`, np. Dysk GG wydaje
//! plik tylko z ciasteczkiem odwiedzonej strony pliku); treść do [`hejka_core::media::MAX_CHAT_MEDIA`], rodzaj
//! rozpoznaje program po zawartości. Błąd pobrania – wpis w dzienniku, wiadomość zostaje.
//!
//! Od 0.9.24 (`host.media` w `start`) także `room-message` i pozycje `history-page`, z tymi samymi
//! ograniczeniami. Wiadomość niesie wtedy znaczniki [`MediaMark`]: plik, który program już ma, od
//! razu, a pozostałe jako oczekujące. Wiadomość bieżącą sesja pobiera sama (archiwum), a zaległą
//! i ze strony historii dopiero na prośbę okna (`media-load`, gdy wiersz widać) – strona do 100
//! pozycji nie pobiera więc setek plików. Naraz najwyżej [`MAX_FETCHES`] pobrań sesji; koniec
//! każdego to [`Event::MediaReady`]. Tak samo działa `message` bez treści i własna z innego klienta
//! (`host.message_media`), ale jej pliki sesja pobiera od razu także z `time` – zaległych wiadomości
//! prywatnych jest mało, a bez pobrania nie trafiłyby do archiwum.
//!
//! Od 0.9.29 (`host.media_data`) zamiast `url` można podać treść pliku (`data`, base64) – sieci
//! z szyfrowanymi plikami odszyfrowuje je wtyczka, więc program sam by ich nie pobrał.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use base64::Engine;
use hejka_core::media::{self, MediaMark};
use hejka_xmpp::{Event, http};
use serde_json::Value;
use tokio::sync::Semaphore;

use super::{B64, PluginHost, Session, host_matches, url_host};

/// Najwięcej odnośników `media` w jednej wiadomości.
pub const MAX_MEDIA_LINKS: usize = 4;

/// Największy plik `media` podany treścią (bajty) – mieści się w akcji wtyczki.
pub const MAX_MEDIA_DATA: usize = 4 * 1024 * 1024;

/// Pobrania naraz w jednej sesji (konferencje i historia).
pub const MAX_FETCHES: usize = 3;
/// Odnośniki czekające na prośbę okna; najstarsze wypadają (napis zamiast obrazka).
const MAX_WAITING: usize = 2000;
/// Bieżące wiadomości w kolejce pobrań; następne czekają na prośbę okna.
const MAX_QUEUED: usize = 200;
/// Najdłuższe pobieranie jednego pliku.
const FETCH_TIMEOUT: Duration = Duration::from_secs(120);

/// Odnośniki konferencji i historii: czekające i pobierane.
pub(super) struct Media {
    /// Skrót adresu → odnośnik, od najstarszego.
    waiting: VecDeque<(String, MediaLink)>,
    /// Pobierane: znacznik → rozmowy, które na niego czekają.
    running: Running,
    turns: Arc<Semaphore>,
}

type Running = Arc<Mutex<BTreeMap<String, BTreeSet<String>>>>;

impl Default for Media {
    fn default() -> Self {
        Self {
            waiting: VecDeque::new(),
            running: Running::default(),
            turns: Arc::new(Semaphore::new(MAX_FETCHES)),
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Odnośnik sprawdzony: adres albo treść pliku (`data`), nazwa z sieci (oczyszczona), opcjonalny `User-Agent` i `Cookie`.
#[derive(Debug, PartialEq)]
pub(super) struct MediaLink {
    pub url: String,
    pub name: String,
    pub agent: Option<String>,
    pub cookie: Option<String>,
    pub data: Option<Vec<u8>>,
}

impl MediaLink {
    /// Klucz kopii w pamięci programu: skrót adresu albo treści.
    fn key(&self) -> String {
        hejka_xmpp::sha1_hex(self.data.as_deref().unwrap_or(self.url.as_bytes()))
    }
}

/// Ciasteczko `nazwa=wartość`: jedna para, znaki tokenu (RFC 6265), do 256 bajtów.
fn cookie_ok(c: &str) -> bool {
    let token = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.~!#$&'*+^`|".contains(&b))
    };
    c.len() <= 256 && c.split_once('=').is_some_and(|(n, v)| token(n) && token(v))
}

/// Plik z odnośnika: tylko odpowiedź 200, bez przekierowań, do [`media::MAX_CHAT_MEDIA`].
async fn download(link: MediaLink, opts: &http::Options) -> Result<Vec<u8>, String> {
    if let Some(data) = link.data {
        return Ok(data);
    }
    let mut headers: Vec<(String, String)> = Vec::new();
    if let Some(a) = link.agent {
        headers.push(("User-Agent".to_owned(), a));
    }
    if let Some(c) = link.cookie {
        headers.push(("Cookie".to_owned(), c));
    }
    let max = media::MAX_CHAT_MEDIA;
    let r = http::request("GET", &link.url, &headers, &[], max, opts).await?;
    if r.status == 200 {
        Ok(r.data)
    } else {
        Err(format!("kod {}", r.status))
    }
}

/// Plik `key` z pamięci programu albo pobrany i zapisany; wynik – nazwa kopii.
async fn stored(
    host: Arc<dyn PluginHost>,
    key: String,
    link: MediaLink,
    opts: http::Options,
) -> Result<String, String> {
    // Ten sam adres mógł pobrać wcześniejszy wiersz.
    if let Some(file) = host.media_file(&key) {
        return Ok(file);
    }
    let name = link.name.clone();
    let data = tokio::time::timeout(FETCH_TIMEOUT, download(link, &opts))
        .await
        .map_err(|_| "przekroczony czas")??;
    tokio::task::spawn_blocking(move || host.keep_media(&key, &name, &data))
        .await
        .map_err(|e| e.to_string())?
}

impl Session {
    /// Znaczniki plików `media` z `room-message` i pozycji `history-page`. Zły odnośnik – wpis
    /// w dzienniku; wiadomość bez treści (`empty`) dostaje wtedy napis, żeby nie zniknęła.
    pub(super) fn media_marks(&mut self, args: &Value, empty: bool) -> Vec<String> {
        let links = match self.media_links(args) {
            Ok(l) => l,
            Err(e) => {
                hejka_core::plugin_log::push(&self.cfg.plugin, &e);
                let text = hejka_core::i18n::tr(media::IMAGE_UNAVAILABLE);
                return if empty { vec![text] } else { Vec::new() };
            }
        };
        let mut out: Vec<String> = Vec::new();
        for link in links {
            let key = link.key();
            let kind = media::MarkKind::of_name(&link.name);
            let mut ready = self.cfg.host.as_ref().and_then(|h| h.media_file(&key));
            // Plik podany treścią nie czeka na pobranie; zły – napis zamiast wiadomości bez treści.
            if let (None, Some(data)) = (&ready, &link.data) {
                let kept = match &self.cfg.host {
                    Some(h) => h.keep_media(&key, &link.name, data),
                    None => Err("pliki niedostępne".into()),
                };
                match kept {
                    Ok(name) => ready = Some(name),
                    Err(e) => {
                        hejka_core::plugin_log::push(
                            &self.cfg.plugin,
                            &format!("plik z wiadomości odrzucony: {e}"),
                        );
                        if empty {
                            out.push(MediaMark::Wait { key: &key, kind }.unavailable());
                        }
                        continue;
                    }
                }
            }
            let mark = match &ready {
                Some(name) => MediaMark::File { name, kind }.to_string(),
                None => MediaMark::Wait { key: &key, kind }.to_string(),
            };
            if out.contains(&mark) {
                continue;
            }
            if ready.is_none() {
                self.media.waiting.retain(|(k, _)| *k != key);
                if self.media.waiting.len() >= MAX_WAITING {
                    self.media.waiting.pop_front();
                }
                self.media.waiting.push_back((key, link));
            }
            out.push(mark);
        }
        out
    }

    /// Pliki wiadomości rozmowy `peer` (konferencja – tylko bieżącej) – od razu, po wierszu wiadomości.
    pub(super) fn media_now(&mut self, peer: &str, marks: &[String]) {
        for mark in marks {
            if lock(&self.media.running).len() < MAX_QUEUED {
                self.media_load(peer, mark);
            }
        }
    }

    /// Polecenie `media-load` okna rozmowy: `jid` – rozmowa, `mark` – znacznik oczekujący.
    pub(super) fn media_request(&mut self, data: &Value) {
        let arg = |key: &str| data.get(key).and_then(Value::as_str);
        if let (Some(jid), Some(mark)) = (arg("jid"), arg("mark")) {
            self.media_load(jid, mark);
        }
    }

    /// Pobiera plik oczekującego znacznika dla rozmowy `peer`; trwające pobranie dopisuje rozmowę,
    /// a nieznany znacznik (poprzednie połączenie, nieudane pobranie) od razu dostaje odpowiedź.
    fn media_load(&mut self, peer: &str, mark: &str) {
        let Some(MediaMark::Wait { key, kind }) = MediaMark::parse(mark) else {
            return;
        };
        let missing = MediaMark::Wait { key, kind }.unavailable();
        {
            let mut running = lock(&self.media.running);
            if let Some(peers) = running.get_mut(mark) {
                peers.insert(peer.to_owned());
                return;
            }
            let at = self.media.waiting.iter().position(|(k, _)| k == key);
            let found = at.and_then(|i| self.media.waiting.remove(i));
            if let (Some((key, link)), Some(host)) = (found, self.cfg.host.clone()) {
                running.insert(mark.to_owned(), BTreeSet::from([peer.to_owned()]));
                drop(running);
                return self.media_fetch(host, mark.to_owned(), key, link, missing);
            }
        }
        let file = self.cfg.host.as_ref().and_then(|h| h.media_file(key));
        self.emit(Event::MediaReady {
            peer: peer.to_owned(),
            mark: mark.to_owned(),
            body: match &file {
                Some(name) => MediaMark::File { name, kind }.to_string(),
                None => missing,
            },
        });
    }

    fn media_fetch(
        &self,
        host: Arc<dyn PluginHost>,
        mark: String,
        key: String,
        link: MediaLink,
        missing: String,
    ) {
        let opts = self.media_options();
        let plugin = self.cfg.plugin.clone();
        let (running, turns) = (self.media.running.clone(), self.media.turns.clone());
        let events = self.events.clone();
        tokio::spawn(async move {
            let turn = turns.acquire_owned().await;
            let body = match stored(host, key, link, opts).await {
                Ok(name) => MediaMark::File {
                    name: &name,
                    kind: media::MarkKind::Image,
                }
                .to_string(),
                Err(e) => {
                    hejka_core::plugin_log::push(
                        &plugin,
                        &format!("plik z wiadomości nie pobrany: {e}"),
                    );
                    missing
                }
            };
            drop(turn);
            for peer in lock(&running).remove(&mark).unwrap_or_default() {
                let _ = events.send(Event::MediaReady {
                    peer,
                    mark: mark.clone(),
                    body: body.clone(),
                });
            }
        });
    }

    /// `message-correct` z pustym `body` i `media`: sieć dosłała obrazek odnośnika. Pierwszy plik
    /// zastępuje treść wiersza dopiero po pobraniu; nieudane pobranie zostawia dotychczasową treść.
    pub(super) fn media_filled(
        &mut self,
        peer: String,
        incoming: bool,
        id: String,
        args: &Value,
    ) -> Result<(), String> {
        let link = self.media_links(args)?.into_iter().next();
        let (Some(link), Some(host)) = (link, self.cfg.host.clone()) else {
            return Err("„media”: brak pliku".into());
        };
        // Bieżące pobrania mają wspólny limit – ponad nim zostaje sam odnośnik.
        let key = link.key();
        let slot = format!("poprawka {peer} {id}");
        {
            let mut running = lock(&self.media.running);
            if running.len() >= MAX_QUEUED || running.contains_key(&slot) {
                return Ok(());
            }
            running.insert(slot.clone(), BTreeSet::new());
        }
        let opts = self.media_options();
        let plugin = self.cfg.plugin.clone();
        let (running, turns) = (self.media.running.clone(), self.media.turns.clone());
        let events = self.events.clone();
        let kind = media::MarkKind::of_name(&link.name);
        tokio::spawn(async move {
            let turn = turns.acquire_owned().await;
            let res = stored(host, key, link, opts).await;
            drop(turn);
            lock(&running).remove(&slot);
            match res {
                Ok(name) => {
                    let mark = MediaMark::File { name: &name, kind }.to_string();
                    let _ = events.send(Event::MediaFilled {
                        peer,
                        incoming,
                        id,
                        mark,
                    });
                }
                Err(e) => hejka_core::plugin_log::push(
                    &plugin,
                    &format!("obrazek odnośnika nie pobrany: {e}"),
                ),
            }
        });
        Ok(())
    }

    fn media_options(&self) -> http::Options {
        http::Options {
            proxy: self.cfg.network.proxy.clone(),
            allow_local: false,
            no_redirects: true,
            connect_to: self.cfg.http_test,
        }
    }

    /// Odnośniki `media` z akcji; brak pola – pusta lista.
    pub(super) fn media_links(&self, args: &Value) -> Result<Vec<MediaLink>, String> {
        let list = match args.get("media") {
            None | Some(Value::Null) => return Ok(Vec::new()),
            Some(Value::Array(a)) => a,
            Some(_) => return Err("„media”: lista".into()),
        };
        if !self.files_on() {
            return Err("„media” tylko w sieci z funkcją „files”".into());
        }
        if list.len() > MAX_MEDIA_LINKS {
            return Err(format!("„media”: najwyżej {MAX_MEDIA_LINKS}"));
        }
        let mut out = Vec::new();
        for m in list {
            let name = media::safe_file_name(m.get("name").and_then(Value::as_str).unwrap_or(""));
            if let Some(data) = m.get("data").filter(|d| !d.is_null()) {
                if m.get("url").is_some_and(|u| !u.is_null()) {
                    return Err("„media”: „url” albo „data”".into());
                }
                let data = data
                    .as_str()
                    .filter(|d| d.len() <= MAX_MEDIA_DATA / 3 * 4 + 8)
                    .and_then(|d| B64.decode(d).ok())
                    .filter(|d| !d.is_empty() && d.len() <= MAX_MEDIA_DATA)
                    .ok_or_else(|| {
                        format!("„media”: zły „data” (base64, do {MAX_MEDIA_DATA} bajtów)")
                    })?;
                out.push(MediaLink {
                    url: String::new(),
                    name,
                    agent: None,
                    cookie: None,
                    data: Some(data),
                });
                continue;
            }
            let url = m
                .get("url")
                .and_then(Value::as_str)
                .filter(|u| u.len() <= http::MAX_URL)
                .ok_or("„media”: zły „url”")?;
            let (host, plain) = url_host(url)?;
            if plain {
                return Err("„media”: tylko https://".into());
            }
            if !self.cfg.http.iter().any(|p| host_matches(p, &host)) {
                return Err(format!("serwer „{host}” nie jest na liście „http” wtyczki"));
            }
            let agent = match m.get("user_agent") {
                None | Some(Value::Null) => None,
                Some(v) => Some(
                    v.as_str()
                        .filter(|a| a.len() <= 256 && http::header_value_ok(a))
                        .ok_or("„media”: zły „user_agent”")?
                        .to_owned(),
                ),
            };
            let cookie = match m.get("cookie") {
                None | Some(Value::Null) => None,
                Some(v) => Some(
                    v.as_str()
                        .filter(|c| cookie_ok(c))
                        .ok_or("„media”: złe „cookie”")?
                        .to_owned(),
                ),
            };
            out.push(MediaLink {
                url: url.to_owned(),
                name,
                agent,
                cookie,
                data: None,
            });
        }
        Ok(out)
    }

    /// Pobranie odnośników w tle; plik trafia do programu z adresem kontaktu `from`.
    pub(super) fn fetch_media(&self, from: String, links: Vec<MediaLink>) {
        let Some(host) = self.cfg.host.clone() else {
            return;
        };
        let opts = self.media_options();
        let plugin = self.cfg.plugin.clone();
        tokio::spawn(async move {
            for link in links {
                let (from, name, host) = (from.clone(), link.name.clone(), host.clone());
                let res = match download(link, &opts).await {
                    Ok(data) => {
                        tokio::task::spawn_blocking(move || host.chat_media(&from, &name, &data))
                            .await
                            .unwrap_or_else(|e| Err(e.to_string()))
                    }
                    Err(e) => Err(e),
                };
                if let Err(e) = res {
                    eprintln!("wtyczka {plugin}: plik z wiadomości nie pobrany: {e}");
                }
            }
        });
    }
}
