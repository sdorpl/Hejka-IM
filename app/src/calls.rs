//! Rozmowy głosowe i wideo (etap 10; wzór: okno „Rozmowa audio/video” `frmVOIP`, odbiór
//! „Odbierz/Odrzuć”, dźwięki „Przychodząca/Zakończona rozmowa głosowa”). Sygnalizacja – sesja XMPP
//! (`hejka-xmpp`, XEP-0353 + Jingle RTP) albo wtyczka sieci z funkcją `calls` (`call-*`, od 0.9.4),
//! media – WebRTC w oknie `call` (`app/ui/call.js`).
//!
//! Jedna rozmowa naraz w programie; kolejne zaproszenie w trakcie rozmowy jest odrzucane samo
//! (wzór: „Rozmowa głosowa została automatycznie odrzucona”). Zdarzenia sesji czekają w kolejce,
//! aż okno się wczyta (`call_ready`). Granice danych: numer rozmowy z tej tablicy, opis sesji do
//! 64 KiB, kandydat do 1 KiB, `mid` – krótki identyfikator (dalsze sprawdzenie w `hejka-xmpp::sdp`).

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use hejka_core::account::AccountId;
use hejka_core::settings::IceEntry;
use hejka_xmpp::{Command, Event};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::net::{Net, lock};
use crate::state::AppState;

/// Największy opis sesji z okna.
pub(crate) const MAX_SDP: usize = 64 * 1024;
/// Najdłuższy kandydat ICE.
pub(crate) const MAX_CANDIDATE: usize = 1024;
/// Najwięcej zdarzeń czekających na okno.
pub(crate) const MAX_QUEUE: usize = 256;
/// Numery rozmów wychodzących (jak transferów – bit 31).
const OUT_BASE: u32 = 0x8000_0000;
/// Jak długo dzwoni rozmowa wychodząca bez odbioru (jak w Conversations – minuta); potem koniec
/// z komunikatem i odwołanie zaproszenia u rozmówcy (jego pytanie o odbiór znika).
const RING_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);
/// Powód końca rozmowy bez odbioru.
const NO_ANSWER: &str = tr_mark!("Rozmówca nie odebrał rozmowy.");
/// Jak długo dzwoni rozmowa przychodząca bez odpowiedzi – trochę dłużej niż u dzwoniącego (on odwołuje
/// zaproszenie po minucie); potem okienko znika, a rozmowa jest odrzucona jako nieodebrana.
const INCOMING_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(70);
/// Powód końca rozmowy przychodzącej bez odpowiedzi.
const MISSED: &str = tr_mark!("Nie odebrano rozmowy.");
/// Okienko przychodzącej rozmowy (komputer; na telefonie – ekran w oknie głównym i powiadomienie).
#[cfg(desktop)]
pub const RING_WINDOW: &str = "ringing";
/// Wielkość okienka przychodzącej rozmowy.
#[cfg(desktop)]
const RING_SIZE: (f64, f64) = (300.0, 380.0);

/// Stan rozmowy (do okna).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CallState {
    /// Wychodząca: czekamy na odbiór. Przychodząca: dzwoni.
    Ringing,
    /// Odebrana, łączenie mediów.
    Connecting,
    Ended,
}

#[derive(Clone, Debug, Serialize)]
pub struct CallInfo {
    pub id: u64,
    pub account: u32,
    pub jid: String,
    pub name: String,
    pub video: bool,
    pub incoming: bool,
    pub state: CallState,
    /// Zaproszenie do rozmowy grupowej w konferencji `jid` (`group_calls.rs`) – bez łącza `call`; nazwa
    /// konferencji (`name` – kto zaprasza).
    pub group: Option<String>,
    /// Rozmowa ponowiona (po nieudanym zestawieniu) przez zapasowy serwer TURN.
    #[serde(skip)]
    relay: bool,
    #[serde(skip)]
    call: u32,
    #[serde(skip)]
    ready: bool,
    #[serde(skip)]
    queue: VecDeque<Value>,
}

#[derive(Default)]
pub struct Calls {
    current: Mutex<Option<CallInfo>>,
    next: AtomicU64,
    /// Linux: natywny obieg dźwięku (GStreamer), gdy widok nie ma WebRTC.
    #[cfg(target_os = "linux")]
    native: Mutex<Option<crate::media::Native>>,
    /// Linux: ostatnie klatki obrazu (JPEG) – rozmówcy i własny podgląd – dla [`FRAME_SCHEME`].
    #[cfg(target_os = "linux")]
    frames: Mutex<[Option<Vec<u8>>; 2]>,
    /// Numer ostatniej klatki (do adresu, żeby widok nie brał jej z pamięci podręcznej).
    #[cfg(target_os = "linux")]
    frame_seq: AtomicU64,
}

/// Schemat adresów klatek obrazu dla okna rozmowy (Linux).
#[cfg(target_os = "linux")]
pub const FRAME_SCHEME: &str = "hejkaframe";

fn name_of(app: &AppHandle, account: u32, jid: &str) -> String {
    let net = app.state::<Net>();
    let model = net.model();
    // Rozmowa z wybranym urządzeniem kontaktu („kontakt/zasób”) – nazwa kontaktu; zasób pokazuje adres.
    if let Some((bare, _)) = jid.split_once('/')
        && model.roster.get(AccountId(account), bare).is_some()
    {
        return model.roster.display_name(AccountId(account), bare);
    }
    crate::net::peer_name(&model, AccountId(account), None, jid)
}

/// Okno rozmowy (na telefonie – widok).
fn open_window(app: &AppHandle) -> Result<(), String> {
    let win = crate::platform::Win {
        label: crate::mic::CALL_WINDOW,
        title: &tr!("Rozmowa audio/video"),
        url: "call.html".into(),
        size: (420.0, 520.0),
        min_size: (340.0, 420.0),
    };
    crate::platform::open(app, win, true).map(|_| ())
}

/// Zdarzenie do okna: od razu, gdy okno gotowe, inaczej do kolejki.
fn to_window(app: &AppHandle, ev: Value) {
    let calls = app.state::<Calls>();
    let mut g = lock(&calls.current);
    let Some(c) = g.as_mut() else { return };
    if c.ready {
        let _ = app.emit_to(crate::mic::CALL_WINDOW, "call-event", ev);
    } else if c.queue.len() < MAX_QUEUE {
        c.queue.push_back(ev);
    }
}

fn current_of(app: &AppHandle, account: u32, call: u32) -> bool {
    lock(&app.state::<Calls>().current)
        .as_ref()
        .is_some_and(|c| c.group.is_none() && c.account == account && c.call == call)
}

/// Zdarzenia rozmów z sesji konta.
pub fn on_event(app: &AppHandle, account: u32, ev: Event) {
    if crate::group_calls::on_event(app, account, &ev) {
        return;
    }
    match ev {
        Event::CallIncoming { call, from, video } => {
            let calls = app.state::<Calls>();
            let mut g = lock(&calls.current);
            if g.as_ref().is_some_and(|c| c.state != CallState::Ended)
                || crate::group_calls::active(app)
            {
                drop(g);
                // Trwa inna rozmowa – odrzucenie bez pytania.
                let _ = app.state::<Net>().send(
                    AccountId(account),
                    Command::CallHangup { call, reject: true },
                );
                let _ = app.emit(
                    "notice",
                    tr!("Rozmowa głosowa z {from} została automatycznie odrzucona (trwa inna rozmowa).", from = from),
                );
                return;
            }
            let id = calls.next.fetch_add(1, Ordering::Relaxed) + 1;
            let name = name_of(app, account, &from);
            *g = Some(CallInfo {
                id,
                account,
                jid: from.clone(),
                name: name.clone(),
                video,
                incoming: true,
                state: CallState::Ringing,
                group: None,
                relay: false,
                call,
                ready: false,
                queue: VecDeque::new(),
            });
            drop(g);
            ring(app, id, &from, &name, video);
        }
        Event::CallProceed { call } if current_of(app, account, call) => {
            set_state(app, CallState::Connecting);
            to_window(app, json!({ "kind": "proceed" }));
        }
        Event::CallRemoteSdp { call, sdp, offer } if current_of(app, account, call) => {
            to_window(app, json!({ "kind": "sdp", "sdp": sdp, "offer": offer }));
        }
        Event::CallCandidate {
            call,
            mid,
            candidate,
        } if current_of(app, account, call) => {
            to_window(
                app,
                json!({ "kind": "candidate", "mid": mid, "candidate": candidate }),
            );
        }
        Event::CallServers { call, servers } if current_of(app, account, call) => {
            let media = app.state::<AppState>().settings().media;
            let relay = lock(&app.state::<Calls>().current)
                .as_ref()
                .is_some_and(|c| c.relay);
            if !relay {
                // Zapasowy TURN do ponowienia po nieudanej rozmowie (nazwa serwera albo dostawcy).
                let fallback = fallback_name(app, &media);
                send_servers(
                    app,
                    merge_servers(&media, servers, &[]),
                    false,
                    fallback,
                    None,
                );
                return;
            }
            // Rozmowa ponowiona: zapasowy TURN na początku – od dostawcy pobierany teraz (świeże dane).
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let (extra, error) = match fallback_servers(&app, &media).await {
                    Ok(l) => (l, None),
                    Err(e) => (Vec::new(), Some(e)),
                };
                if current_of(&app, account, call) {
                    send_servers(
                        &app,
                        merge_servers(&media, servers, &extra),
                        true,
                        None,
                        error,
                    );
                }
            });
        }
        Event::CallEnded { call, reason } if current_of(app, account, call) => {
            ended(app, &reason);
        }
        _ => {}
    }
}

/// Dzwonek, okienko przychodzącej rozmowy i koniec dzwonienia po czasie.
fn ring(app: &AppHandle, id: u64, jid: &str, name: &str, video: bool) {
    crate::addons::play(app, "call_in");
    // Przed powiadomieniem: jego pełnoekranowe otwarcie pokaże program już nad blokadą ekranu.
    crate::platform::call_on_lock_screen(app, true);
    show_ringing(app, id, jid, name, video);
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(INCOMING_TIMEOUT);
        missed(&app, id);
    });
}

/// Zaproszenie do rozmowy grupowej w konferencji `room` od `from` – dzwoni jak rozmowa z kontaktem.
/// W czasie innej rozmowy bez dzwonka: pasek w pokoju pokazuje, że rozmowa trwa.
pub fn ring_group(app: &AppHandle, account: u32, room: &str, from: &str, video: bool) {
    if in_call(app) {
        return;
    }
    let calls = app.state::<Calls>();
    let id = calls.next.fetch_add(1, Ordering::Relaxed) + 1;
    let title = {
        let net = app.state::<Net>();
        let model = net.model();
        crate::net::room_title(&model, AccountId(account), room)
    };
    // Powiadomienie systemu (telefon) ma jeden wiersz na osobę i konferencję.
    let notice = tr!(
        "{from} – rozmowa grupowa „{room}”",
        from = from,
        room = title
    );
    *lock(&calls.current) = Some(CallInfo {
        id,
        account,
        jid: room.to_owned(),
        name: from.to_owned(),
        video,
        incoming: true,
        state: CallState::Ringing,
        group: Some(title),
        relay: false,
        call: 0,
        ready: false,
        queue: VecDeque::new(),
    });
    ring(app, id, room, &notice, video);
}

/// Rozmowa grupowa w `room` skończyła się, zanim ktoś odebrał zaproszenie.
pub fn group_ring_over(app: &AppHandle, account: u32, room: &str) {
    let ringing = lock(&app.state::<Calls>().current)
        .as_ref()
        .is_some_and(|c| {
            c.group.is_some()
                && c.account == account
                && c.jid == room
                && c.state == CallState::Ringing
        });
    if ringing {
        ended(app, "");
    }
}

/// Serwery do okna rozmowy; `error` – nieudane pobranie danych zapasowego TURN (okno pokaże powód).
fn send_servers(
    app: &AppHandle,
    servers: Vec<hejka_xmpp::IceServer>,
    relay: bool,
    fallback: Option<String>,
    error: Option<String>,
) {
    let reachable = hejka_xmpp::has_stun(&servers);
    to_window(
        app,
        json!({ "kind": "servers", "servers": servers, "reachable": reachable,
                "fallback": fallback, "relay": relay, "fallback_error": error }),
    );
}

/// Nazwa zapasowego TURN, gdy jest ustawiony: host własnego serwera albo nazwa dostawcy (z kluczem
/// i sekretem).
fn fallback_name(app: &AppHandle, media: &hejka_core::settings::MediaSettings) -> Option<String> {
    use hejka_core::turn::Provider;
    match Provider::from_id(&media.fallback_provider)? {
        Provider::Custom => {
            hejka_core::settings::parse_ice_url(&media.fallback_turn.url).map(|u| u.host)
        }
        p => (!media.fallback_key.is_empty() && app.state::<AppState>().turn_secret().is_some())
            .then(|| p.info().name.to_owned()),
    }
}

/// Limit czasu pobrania danych od dostawcy TURN.
const TURN_FETCH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// Zapasowy TURN rozmowy ponowionej: własny z ustawień albo świeże dane od dostawcy
/// ([`hejka_core::turn`]); sekret tylko w nagłówku (albo w adresie – Metered), nie w komunikatach.
async fn fallback_servers(
    app: &AppHandle,
    media: &hejka_core::settings::MediaSettings,
) -> Result<Vec<IceEntry>, String> {
    use hejka_core::turn::{self, Auth, Provider};
    let p = Provider::from_id(&media.fallback_provider).unwrap_or(Provider::Custom);
    if p == Provider::Custom {
        return Ok(vec![media.fallback_turn.clone()]);
    }
    let secret = app.state::<AppState>().turn_secret().ok_or_else(|| {
        tr!(
            "{provider}: brak zapisanego sekretu",
            provider = p.info().name
        )
    })?;
    let req = turn::request(p, &media.fallback_key, secret.expose())?;
    let mut headers = vec![("Accept".to_owned(), "application/json".to_owned())];
    match &req.auth {
        Auth::None => {}
        Auth::Bearer(t) => headers.push(("Authorization".into(), format!("Bearer {t}"))),
        Auth::Basic(u, pw) => {
            use base64::Engine;
            let b = base64::engine::general_purpose::STANDARD.encode(format!("{u}:{pw}"));
            headers.push(("Authorization".into(), format!("Basic {b}")));
        }
    }
    if let Some(t) = req.content_type {
        headers.push(("Content-Type".into(), t.into()));
    }
    let opts = hejka_xmpp::http::Options {
        proxy: crate::services::network(app).proxy,
        allow_local: false,
        no_redirects: true,
        connect_to: None,
    };
    let fut = hejka_xmpp::http::request(
        req.method,
        &req.url,
        &headers,
        &req.body,
        turn::MAX_RESPONSE,
        &opts,
    );
    let name = p.info().name;
    // Błąd połączenia bez szczegółów: komunikat mógłby zawierać adres z kluczem (Metered).
    let resp = match tokio::time::timeout(TURN_FETCH_TIMEOUT, fut).await {
        Err(_) => return Err(tr!("{name}: brak odpowiedzi", name = name)),
        Ok(Err(_)) => {
            return Err(tr!(
                "{name}: brak połączenia z serwerem dostawcy",
                name = name
            ));
        }
        Ok(Ok(r)) => r,
    };
    turn::parse(p, resp.status, &resp.data)
}

/// Sprawdzenie dostawcy z ustawień (przycisk „Sprawdź” w ustawieniach): adresy otrzymanych serwerów.
#[tauri::command]
pub async fn turn_check(app: AppHandle) -> Result<Vec<String>, String> {
    let media = app.state::<AppState>().settings().media;
    if media.fallback_provider == "custom" {
        return Err(tr!("Sprawdzenie dotyczy dostawcy z kluczem"));
    }
    fallback_servers(&app, &media)
        .await
        .map(|l| l.into_iter().map(|e| e.url).collect())
}

/// Dostawcy zapasowego TURN i czy sekret jest zapisany.
#[tauri::command]
pub fn turn_providers(state: State<'_, AppState>) -> Value {
    json!({ "providers": hejka_core::turn::PROVIDERS, "has_secret": state.turn_secret().is_some() })
}

/// Sekret dostawcy zapasowego TURN (pusty – usuwa).
#[tauri::command]
pub fn turn_secret_set(state: State<'_, AppState>, secret: String) -> Result<(), String> {
    if secret.chars().count() > 512 || secret.chars().any(char::is_control) {
        return Err(tr!("Nieprawidłowy sekret"));
    }
    state.set_turn_secret(secret.trim().to_owned())
}

/// Serwery rozmowy: (w rozmowie ponowionej po nieudanym zestawieniu najpierw zapasowy TURN – `extra`),
/// własne z ustawień, potem z serwera konta albo DNS; gdy żadne nie jest STUN/TURN
/// ([`hejka_xmpp::has_stun`]) i zapas jest włączony – publiczny STUN.
pub(crate) fn merge_servers(
    media: &hejka_core::settings::MediaSettings,
    found: Vec<hejka_xmpp::IceServer>,
    extra: &[IceEntry],
) -> Vec<hejka_xmpp::IceServer> {
    use hejka_core::settings::{FALLBACK_STUN, parse_ice_url};
    let to_ice = |url: &str, user: &str, pass: &str| {
        parse_ice_url(url).map(|u| {
            let turn = u.kind != "stun";
            let opt = |v: &str| (turn && !v.is_empty()).then(|| v.to_owned());
            hejka_xmpp::IceServer {
                kind: u.kind,
                host: u.host,
                port: u.port,
                transport: u.transport,
                username: opt(user),
                password: opt(pass),
            }
        })
    };
    let mut out: Vec<hejka_xmpp::IceServer> = extra
        .iter()
        .filter_map(|e| to_ice(&e.url, &e.username, &e.password))
        .chain(
            media
                .ice_servers
                .iter()
                .filter_map(|e| to_ice(&e.url, &e.username, &e.password)),
        )
        .collect();
    for s in found {
        if !out.contains(&s) {
            out.push(s);
        }
    }
    if media.fallback_stun && !hejka_xmpp::has_stun(&out) {
        out.extend(to_ice(FALLBACK_STUN, "", ""));
    }
    out
}

fn set_state(app: &AppHandle, state: CallState) {
    let calls = app.state::<Calls>();
    let was_ringing = {
        let mut g = lock(&calls.current);
        let Some(c) = g.as_mut() else { return };
        let was = c.incoming && c.state == CallState::Ringing;
        c.state = state;
        was
    };
    if was_ringing && state != CallState::Ringing {
        hide_ringing(app);
    }
    changed(app);
}

/// Zmiana rozmowy: okna czytają ją od nowa; telefon pokazuje program na zablokowanym ekranie,
/// dopóki rozmowa trwa.
fn changed(app: &AppHandle) {
    crate::platform::call_on_lock_screen(app, in_call(app));
    let _ = app.emit("call-changed", ());
}

/// Przychodząca rozmowa: okienko z „Odbierz” i „Odrzuć” (komputer) albo ekran w oknie głównym
/// i powiadomienie systemu z tymi akcjami (telefon). Okienko samo czyta rozmowę (`call_current`).
fn show_ringing(app: &AppHandle, id: u64, jid: &str, name: &str, video: bool) {
    #[cfg(desktop)]
    {
        let _ = (id, jid, name, video);
        if app.get_webview_window(RING_WINDOW).is_some() {
            // Okienko po poprzedniej rozmowie jeszcze się zamyka – niech wczyta nową.
            let _ = app.emit_to(RING_WINDOW, "call-changed", ());
        } else {
            crate::services::corner_window(
                app,
                RING_WINDOW,
                "ringing.html",
                &tr!("Przychodząca rozmowa"),
                RING_SIZE,
                0.0,
            );
        }
    }
    #[cfg(mobile)]
    {
        let _ = app.emit_to(
            "main",
            "call-incoming",
            json!({ "id": id, "jid": jid, "name": name, "video": video }),
        );
        // Program na ekranie – sam ekran rozmowy (bez drugiego dzwonka z powiadomienia).
        if crate::platform::in_background() {
            crate::platform::notify_call(app, name, video, crate::files::avatar_path(app, jid));
        }
    }
}

/// Telefon: program zszedł z ekranu albo na niego wrócił w czasie dzwonienia – powiadomienie z „Odbierz”
/// i „Odrzuć” w tle, sam ekran przychodzącej rozmowy na ekranie.
#[cfg(mobile)]
pub fn visibility_changed(app: &AppHandle, visible: bool) {
    let ringing = lock(&app.state::<Calls>().current)
        .as_ref()
        .filter(|c| c.incoming && c.state == CallState::Ringing)
        .map(|c| (c.jid.clone(), c.name.clone(), c.video));
    let Some((jid, name, video)) = ringing else {
        return;
    };
    if visible {
        crate::platform::cancel_call(app);
    } else {
        crate::platform::notify_call(app, &name, video, crate::files::avatar_path(app, &jid));
    }
}

/// Koniec dzwonienia (odebrana, odrzucona, rozłączona przez dzwoniącego, nieodebrana).
fn hide_ringing(app: &AppHandle) {
    #[cfg(desktop)]
    crate::platform::close(app, RING_WINDOW);
    #[cfg(mobile)]
    crate::platform::cancel_call(app);
}

/// Przychodząca `id` nadal dzwoni po [`INCOMING_TIMEOUT`]: odrzucenie, komunikat o nieodebranej.
fn missed(app: &AppHandle, id: u64) {
    let calls = app.state::<Calls>();
    let c = {
        let g = lock(&calls.current);
        if !still_ringing(g.as_ref(), id, true) {
            return;
        }
        g.clone()
    };
    if let Some(c) = c {
        let _ = send(
            app,
            &c,
            Command::CallHangup {
                call: c.call,
                reject: true,
            },
        );
        ended(app, &hejka_core::i18n::tr(MISSED));
        let _ = app.emit(
            "notice",
            tr!("Nieodebrana rozmowa od {name}.", name = c.name),
        );
    }
}

/// Odpowiedź na dzwoniącą rozmowę spoza okien (akcje powiadomienia na telefonie).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn answer_ringing(app: &AppHandle, accept: bool) {
    let id = lock(&app.state::<Calls>().current)
        .as_ref()
        .filter(|c| c.incoming && c.state == CallState::Ringing)
        .map(|c| c.id);
    let Some(id) = id else { return };
    let r = if accept {
        accept_call(app, id)
    } else {
        call_hangup(app.clone(), app.state::<Calls>(), id)
    };
    if let Err(e) = r {
        let _ = app.emit("notice", e);
    }
}

/// Koniec rozmowy: okno pokazuje powód (wzór: „Zakończono.”), okienko przychodzącej rozmowy znika.
fn ended(app: &AppHandle, reason: &str) {
    let was = lock(&app.state::<Calls>().current)
        .as_ref()
        .is_some_and(|c| c.state != CallState::Ended);
    if !was {
        return;
    }
    to_window(app, json!({ "kind": "ended", "reason": reason }));
    #[cfg(target_os = "linux")]
    {
        lock(&app.state::<Calls>().native).take();
        *lock(&app.state::<Calls>().frames) = [None, None];
    }
    set_state(app, CallState::Ended);
    crate::addons::play(app, "call_end");
}

fn current(calls: &Calls, id: u64) -> Result<CallInfo, String> {
    lock(&calls.current)
        .as_ref()
        .filter(|c| c.id == id)
        .cloned()
        .ok_or_else(|| tr!("Nie ma takiej rozmowy"))
}

fn send(app: &AppHandle, c: &CallInfo, cmd: Command) -> Result<(), String> {
    // Zaproszenie do rozmowy grupowej nie ma łącza – odmowa zostaje u nas.
    if c.group.is_some() {
        return Ok(());
    }
    app.state::<Net>().send(AccountId(c.account), cmd)
}

// ---------------------------------------------------------------- komendy

/// Rozpoczęcie rozmowy z kontaktem (okno rozmów, menu kontaktu).
///
/// Komenda asynchroniczna, jak każda otwierająca okno: synchroniczna działa w wątku głównym, a na
/// Windows WebView2 tworzone stamtąd się zakleszcza (okno zostaje białym prostokątem bez ramki).
#[tauri::command]
pub async fn call_start(
    app: AppHandle,
    account: u32,
    jid: String,
    video: bool,
    relay: Option<bool>,
) -> Result<u64, String> {
    let relay = relay.unwrap_or(false);
    let state = app.state::<AppState>();
    let account_id = crate::net::account_id(&state, account)?;
    // Sieć wtyczki – tylko z funkcją `calls` (sygnalizację przenosi wtyczka, media – to okno).
    if crate::protocols::features_of(&app, account).is_some_and(|f| !f.iter().any(|x| x == "calls"))
    {
        return Err(tr!("Ta sieć nie ma rozmów głosowych."));
    }
    let jid = crate::net::peer_jid(&jid)?;
    let calls = app.state::<Calls>();
    let id = {
        let mut g = lock(&calls.current);
        if g.as_ref().is_some_and(|c| c.state != CallState::Ended)
            || crate::group_calls::active(&app)
        {
            return Err(tr!("Trwa już inna rozmowa."));
        }
        let id = calls.next.fetch_add(1, Ordering::Relaxed) + 1;
        *g = Some(CallInfo {
            id,
            account,
            jid: jid.clone(),
            name: name_of(&app, account, &jid),
            video,
            incoming: false,
            state: CallState::Ringing,
            group: None,
            relay,
            call: OUT_BASE | (id as u32 & 0x7fff_ffff),
            ready: false,
            queue: VecDeque::new(),
        });
        id
    };
    let call = OUT_BASE | (id as u32 & 0x7fff_ffff);
    // Najpierw okno, potem zaproszenie: odpowiedź rozmówcy (zdarzenie do okien) w trakcie tworzenia
    // okna zakleszczała Tauri (wątek główny czeka na listę widoków, `emit` – na tworzone okno).
    if let Err(e) = open_window(&app) {
        *lock(&calls.current) = None;
        return Err(e);
    }
    if let Err(e) = app.state::<Net>().send(
        account_id,
        Command::CallStart {
            call,
            to: jid,
            video,
        },
    ) {
        ended(&app, &e);
        return Err(e);
    }
    changed(&app);
    let app2 = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(RING_TIMEOUT);
        ring_timeout(&app2, id);
    });
    Ok(id)
}

/// Rozmowa `id` (wychodząca albo przychodząca – `incoming`) nadal dzwoni (koniec czasu dzwonienia).
fn still_ringing(c: Option<&CallInfo>, id: u64, incoming: bool) -> bool {
    c.is_some_and(|c| c.id == id && c.incoming == incoming && c.state == CallState::Ringing)
}

/// Koniec czasu dzwonienia: odwołanie zaproszenia i koniec rozmowy z komunikatem.
fn ring_timeout(app: &AppHandle, id: u64) {
    let calls = app.state::<Calls>();
    let c = {
        let g = lock(&calls.current);
        if !still_ringing(g.as_ref(), id, false) {
            return;
        }
        g.clone()
    };
    if let Some(c) = c {
        let _ = send(
            app,
            &c,
            Command::CallHangup {
                call: c.call,
                reject: false,
            },
        );
        ended(app, &hejka_core::i18n::tr(NO_ANSWER));
    }
}

/// Odebranie rozmowy przychodzącej – okno rozmowy (asynchronicznie, jak [`call_start`]).
#[tauri::command]
pub async fn call_accept(app: AppHandle, id: u64) -> Result<(), String> {
    accept_call(&app, id)
}

/// Odebranie rozmowy `id`: stan „łączenie” i okno rozmowy.
fn accept_call(app: &AppHandle, id: u64) -> Result<(), String> {
    let c = current(&app.state::<Calls>(), id)?;
    if !c.incoming || c.state != CallState::Ringing {
        return Err(tr!("Tej rozmowy nie można już odebrać"));
    }
    if c.group.is_some() {
        set_state(app, CallState::Ended);
        return crate::group_calls::enter(app, c.account, &c.jid, c.video);
    }
    set_state(app, CallState::Connecting);
    open_window(app)
}

/// Odrzucenie albo zakończenie rozmowy.
#[tauri::command]
pub fn call_hangup(app: AppHandle, calls: State<'_, Calls>, id: u64) -> Result<(), String> {
    let c = current(&calls, id)?;
    if c.state == CallState::Ended {
        return Ok(());
    }
    let reject = c.incoming && c.state == CallState::Ringing;
    let _ = send(
        &app,
        &c,
        Command::CallHangup {
            call: c.call,
            reject,
        },
    );
    ended(
        &app,
        &if reject {
            tr!("Rozmowa głosowa została odrzucona.")
        } else {
            tr!("Rozmowa głosowa została zakończona.")
        },
    );
    Ok(())
}

/// Okno rozmowy wczytane: dane rozmowy i zdarzenia, które przyszły wcześniej. Okno przychodzącej
/// rozmowy dopiero tu wysyła odebranie (WebRTC jest gotowe na ofertę).
#[tauri::command]
pub fn call_ready(app: AppHandle, calls: State<'_, Calls>) -> Result<Value, String> {
    let (info, queued) = {
        let mut g = lock(&calls.current);
        let c = g
            .as_mut()
            .filter(|c| c.group.is_none())
            .ok_or_else(|| tr!("Nie ma rozmowy"))?;
        c.ready = true;
        (c.clone(), c.queue.drain(..).collect::<Vec<_>>())
    };
    if info.incoming && info.state == CallState::Connecting {
        send(&app, &info, Command::CallAccept { call: info.call })?;
    }
    send(&app, &info, Command::CallServers { call: info.call })?;
    Ok(json!({ "call": info, "events": queued }))
}

/// Opis sesji z WebRTC (oferta albo odpowiedź).
#[tauri::command]
pub fn call_sdp(
    app: AppHandle,
    calls: State<'_, Calls>,
    id: u64,
    sdp: String,
) -> Result<(), String> {
    if sdp.len() > MAX_SDP || !sdp.starts_with("v=0") {
        return Err(tr!("Nieprawidłowy opis sesji"));
    }
    let c = current(&calls, id)?;
    send(&app, &c, Command::CallSdp { call: c.call, sdp })
}

/// Kandydat ICE z WebRTC.
#[tauri::command]
pub fn call_candidate(
    app: AppHandle,
    calls: State<'_, Calls>,
    id: u64,
    mid: String,
    candidate: String,
) -> Result<(), String> {
    if candidate.len() > MAX_CANDIDATE || mid.is_empty() || mid.len() > 64 {
        return Err(tr!("Nieprawidłowy kandydat"));
    }
    let c = current(&calls, id)?;
    send(
        &app,
        &c,
        Command::CallCandidate {
            call: c.call,
            mid,
            candidate,
        },
    )
}

/// Kolejny dzwonek w czasie pytania o odbiór (dźwięk według ustawień).
#[tauri::command]
pub fn call_ring(app: AppHandle, calls: State<'_, Calls>) {
    let ringing = lock(&calls.current)
        .as_ref()
        .is_some_and(|c| c.incoming && c.state == CallState::Ringing);
    if ringing {
        crate::addons::play(&app, "call_in");
    }
}

/// Bieżąca rozmowa (okienko przychodzącej rozmowy, ekran przychodzącej rozmowy telefonu po ponownym wczytaniu).
#[tauri::command]
pub fn call_current(calls: State<'_, Calls>) -> Option<CallInfo> {
    lock(&calls.current).clone()
}

// ---------------------------------------------------------------- natywny obieg (Linux)

/// Okno ma użyć natywnego obiegu dźwięku (Linux: WebKitGTK bez WebRTC).
#[tauri::command]
pub fn call_native_available() -> bool {
    cfg!(target_os = "linux")
}

/// Serwer STUN/TURN od okna (z `CallServers`, sprawdzony w rdzeniu – tu jeszcze raz pobieżnie).
#[derive(Debug, serde::Deserialize)]
pub struct IceDraft {
    pub kind: String,
    pub host: String,
    pub port: Option<u16>,
    /// `udp` albo `tcp`; inna wartość – pominięta.
    #[serde(default)]
    pub transport: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
}

#[cfg(target_os = "linux")]
fn native_do(
    calls: &Calls,
    id: u64,
    f: impl FnOnce(&crate::media::Native) -> Result<(), String>,
) -> Result<(), String> {
    current(calls, id)?;
    let g = lock(&calls.native);
    let n = g
        .as_ref()
        .ok_or_else(|| tr!("Rozmowa nie ma uruchomionego dźwięku"))?;
    f(n)
}

/// Serwery z okna dla natywnego obiegu; zły rodzaj albo host – pominięty.
#[cfg(target_os = "linux")]
pub(crate) fn ice_of(servers: Vec<IceDraft>) -> Vec<crate::media::Ice> {
    servers
        .into_iter()
        .filter(|s| {
            matches!(s.kind.as_str(), "stun" | "turn" | "turns")
                && !s.host.is_empty()
                && s.host.len() <= 255
                && s.host
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ".-:[]".contains(ch))
        })
        .take(8)
        .map(|s| crate::media::Ice {
            kind: s.kind,
            host: s.host,
            port: s.port,
            transport: s.transport.filter(|t| t == "udp" || t == "tcp"),
            username: s.username,
            password: s.password,
        })
        .collect()
}

/// Start dźwięku (i obrazu w rozmowie wideo): mikrofon, kamera, `webrtcbin`; własny opis
/// i kandydaci idą prosto do sesji. `true` – obraz z kamery idzie do rozmówcy.
#[tauri::command]
pub fn call_native_start(
    app: AppHandle,
    calls: State<'_, Calls>,
    id: u64,
    servers: Vec<IceDraft>,
) -> Result<bool, String> {
    #[cfg(target_os = "linux")]
    {
        let c = current(&calls, id)?;
        let servers = ice_of(servers);
        let handle = app.clone();
        let (account, call) = (c.account, c.call);
        let sink: std::sync::Arc<dyn Fn(crate::media::Out) + Send + Sync> =
            std::sync::Arc::new(move |out| {
                use crate::media::Out;
                let net = handle.state::<Net>();
                match out {
                    Out::Sdp(sdp) => {
                        let _ = net.send(AccountId(account), Command::CallSdp { call, sdp });
                    }
                    Out::Candidate { mid, line } => {
                        let _ = net.send(
                            AccountId(account),
                            Command::CallCandidate {
                                call,
                                mid,
                                candidate: line,
                            },
                        );
                    }
                    Out::State(state) => {
                        to_window(&handle, json!({ "kind": "native-state", "state": state }))
                    }
                    Out::Error(e) => {
                        to_window(&handle, json!({ "kind": "native-error", "error": e }))
                    }
                    Out::Notice(text) => {
                        to_window(&handle, json!({ "kind": "native-notice", "text": text }))
                    }
                    Out::Frame { remote, jpeg } => frame_to_window(&handle, remote, jpeg),
                }
            });
        // Próba urządzeń w ustawieniach zwalnia mikrofon i kamerę; rozmowa – na urządzeniach z ustawień.
        crate::devices::release(&app);
        let devices = crate::devices::chosen(&app);
        let native = crate::media::Native::start_on(&servers, c.video, &devices, sink)?;
        let camera = native.has_camera();
        *lock(&calls.native) = Some(native);
        Ok(camera)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (app, calls, id, servers);
        Err(tr!("Brak natywnego dźwięku na tym systemie"))
    }
}

/// Klatka obrazu: zapamiętana dla [`frame_response`]; gotowe okno dostaje tylko krótkie zdarzenie
/// z numerem (duże dane przez zdarzenia – kod JS w wątku głównym – zatykały okno). Bez kolejki:
/// stare klatki nie mają znaczenia.
#[cfg(target_os = "linux")]
fn frame_to_window(app: &AppHandle, remote: bool, jpeg: Vec<u8>) {
    if jpeg.len() > crate::media::MAX_FRAME || !jpeg.starts_with(&[0xff, 0xd8]) {
        return;
    }
    let calls = app.state::<Calls>();
    let ready = lock(&calls.current)
        .as_ref()
        .is_some_and(|c| c.ready && c.state != CallState::Ended);
    if !ready {
        return;
    }
    lock(&calls.frames)[usize::from(remote)] = Some(jpeg);
    let seq = calls.frame_seq.fetch_add(1, Ordering::Relaxed) + 1;
    let _ = app.emit_to(
        crate::mic::CALL_WINDOW,
        "call-event",
        json!({ "kind": "native-frame", "remote": remote, "seq": seq }),
    );
}

/// Odpowiedź na `hejkaframe://localhost/remote` albo `/local` – tylko dla okna rozmowy, tylko
/// gdy jest klatka; inaczej 404.
#[cfg(target_os = "linux")]
pub fn frame_response(app: &AppHandle, label: &str, path: &str) -> tauri::http::Response<Vec<u8>> {
    // Podgląd kamery: strona ustawień „Kamera i mikrofon” i zdjęcie w oknie rozmów.
    if matches!(path, "/test" | "/photo") {
        let frame = match (path, label) {
            ("/test", crate::devices::SETTINGS_WINDOW) => crate::devices::test_frame(app),
            ("/photo", crate::devices::PHOTO_WINDOW) => crate::devices::photo_frame(app),
            _ => None,
        };
        let builder = tauri::http::Response::builder().header("Cache-Control", "no-store");
        return match frame {
            Some(jpeg) => builder.header("Content-Type", "image/jpeg").body(jpeg),
            None => builder.status(404).body(Vec::new()),
        }
        .unwrap_or_default();
    }
    let slot = match path {
        "/remote" => Some(1),
        "/local" => Some(0),
        _ => None,
    };
    let frame = slot
        .filter(|_| label == crate::mic::CALL_WINDOW)
        .and_then(|i| lock(&app.state::<Calls>().frames)[i].clone())
        .or_else(|| crate::group_calls::frame_at(app, label, path));
    let builder = tauri::http::Response::builder().header("Cache-Control", "no-store");
    match frame {
        Some(jpeg) => builder.header("Content-Type", "image/jpeg").body(jpeg),
        None => builder.status(404).body(Vec::new()),
    }
    .unwrap_or_default()
}

/// Oferta (rozmówca odebrał).
#[tauri::command]
pub fn call_native_offer(calls: State<'_, Calls>, id: u64) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    return native_do(&calls, id, |n| {
        n.offer();
        Ok(())
    });
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (calls, id);
        Err(tr!("Brak natywnego dźwięku"))
    }
}

/// Opis sesji rozmówcy (na ofertę – odpowiedź idzie sama).
#[tauri::command]
pub fn call_native_remote(
    calls: State<'_, Calls>,
    id: u64,
    sdp: String,
    offer: bool,
) -> Result<(), String> {
    if sdp.len() > MAX_SDP {
        return Err(tr!("Nieprawidłowy opis sesji"));
    }
    #[cfg(target_os = "linux")]
    return native_do(&calls, id, |n| n.remote(&sdp, offer));
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (calls, id, offer);
        Err(tr!("Brak natywnego dźwięku"))
    }
}

/// Kandydat rozmówcy.
#[tauri::command]
pub fn call_native_candidate(
    calls: State<'_, Calls>,
    id: u64,
    mid: String,
    candidate: String,
) -> Result<(), String> {
    if candidate.len() > MAX_CANDIDATE || mid.len() > 64 {
        return Err(tr!("Nieprawidłowy kandydat"));
    }
    #[cfg(target_os = "linux")]
    return native_do(&calls, id, |n| {
        n.candidate(&mid, &candidate);
        Ok(())
    });
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (calls, id);
        Err(tr!("Brak natywnego dźwięku"))
    }
}

/// Wyciszenie mikrofonu, wyłączenie kamery i głośność rozmówcy (0–100).
#[tauri::command]
pub fn call_native_controls(
    calls: State<'_, Calls>,
    id: u64,
    mute: bool,
    camera_off: Option<bool>,
    volume: u8,
) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    return native_do(&calls, id, |n| {
        n.mute(mute);
        n.camera_off(camera_off.unwrap_or(false));
        n.set_volume(f64::from(volume.min(100)) / 100.0);
        Ok(())
    });
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (calls, id, mute, camera_off, volume);
        Err(tr!("Brak natywnego dźwięku"))
    }
}

/// Trwa rozmowa (dzwoni albo połączona) – urządzeń nie sprawdzamy w ustawieniach.
pub fn in_call(app: &AppHandle) -> bool {
    lock(&app.state::<Calls>().current)
        .as_ref()
        .is_some_and(|c| c.state != CallState::Ended)
        || crate::group_calls::active(app)
}

/// Zamknięcie okna rozmowy kończy rozmowę.
pub fn window_closed(app: &AppHandle) {
    // Okno poprzedniej rozmowy zamknięte w czasie zaproszenia do grupowej – zaproszenie dzwoni dalej.
    let id = lock(&app.state::<Calls>().current)
        .as_ref()
        .filter(|c| c.group.is_none())
        .map(|c| c.id);
    if let Some(id) = id {
        let _ = call_hangup(app.clone(), app.state::<Calls>(), id);
        let calls = app.state::<Calls>();
        *lock(&calls.current) = None;
        #[cfg(target_os = "linux")]
        {
            lock(&calls.native).take();
            *lock(&calls.frames) = [None, None];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_still_ringing_call_times_out() {
        let c = CallInfo {
            id: 3,
            account: 1,
            jid: "ola@x.pl".into(),
            name: "ola".into(),
            video: false,
            incoming: false,
            state: CallState::Ringing,
            group: None,
            relay: false,
            call: OUT_BASE | 3,
            ready: true,
            queue: VecDeque::new(),
        };
        assert!(still_ringing(Some(&c), 3, false));
        // Inna (nowsza) rozmowa, brak rozmowy, odebrana, zakończona, przychodząca – bez zmian.
        assert!(!still_ringing(Some(&c), 2, false));
        assert!(!still_ringing(None, 3, false));
        for state in [CallState::Connecting, CallState::Ended] {
            assert!(!still_ringing(
                Some(&CallInfo { state, ..c.clone() }),
                3,
                false
            ));
        }
        assert!(!still_ringing(Some(&c), 3, true));
        // Przychodząca, która dzwoni – nieodebrana po czasie; odebrana albo odrzucona – nie.
        let inc = CallInfo {
            incoming: true,
            ..c
        };
        assert!(still_ringing(Some(&inc), 3, true));
        assert!(!still_ringing(Some(&inc), 3, false));
        assert!(!still_ringing(
            Some(&CallInfo {
                state: CallState::Connecting,
                ..inc
            }),
            3,
            true
        ));
    }

    #[test]
    fn outgoing_numbers_have_bit_31() {
        assert_eq!(OUT_BASE | (5u64 as u32 & 0x7fff_ffff), 0x8000_0005);
    }
}

#[cfg(test)]
mod ice_tests {
    use super::merge_servers;
    use hejka_core::settings::{IceEntry, MediaSettings};
    use hejka_xmpp::{IceServer, has_stun};

    fn server(kind: &str, host: &str) -> IceServer {
        IceServer {
            kind: kind.into(),
            host: host.into(),
            port: None,
            transport: None,
            username: None,
            password: None,
        }
    }

    #[test]
    fn own_servers_first_then_found() {
        let m = MediaSettings {
            ice_servers: vec![IceEntry {
                url: "turn:t.example.org:3478?transport=udp".into(),
                username: "u".into(),
                password: "p".into(),
            }],
            ..Default::default()
        };
        let out = merge_servers(&m, vec![server("stun", "s.example.org")], &[]);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].kind, "turn");
        assert_eq!(out[0].username.as_deref(), Some("u"));
        assert_eq!(out[1].host, "s.example.org");
    }

    #[test]
    fn fallback_only_without_stun() {
        let m = MediaSettings::default();
        let out = merge_servers(&m, Vec::new(), &[]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].host, "stun.l.google.com");
        assert!(has_stun(&out));
        let out = merge_servers(&m, vec![server("stun", "s.example.org")], &[]);
        assert_eq!(out.len(), 1);
        let m = MediaSettings {
            fallback_stun: false,
            ..Default::default()
        };
        assert!(!has_stun(&merge_servers(&m, Vec::new(), &[])));
    }

    #[test]
    fn fallback_turn_only_on_retry() {
        let m = MediaSettings {
            fallback_turn: IceEntry {
                url: "turn:relay.example.org:3478".into(),
                username: "u".into(),
                password: "p".into(),
            },
            ..Default::default()
        };
        let found = vec![server("stun", "s.example.org")];
        assert!(
            merge_servers(&m, found.clone(), &[])
                .iter()
                .all(|s| s.host != "relay.example.org")
        );
        let out = merge_servers(&m, found, std::slice::from_ref(&m.fallback_turn));
        assert_eq!(out[0].host, "relay.example.org");
        assert_eq!(out[0].password.as_deref(), Some("p"));
    }
}
