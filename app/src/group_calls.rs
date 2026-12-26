//! Rozmowy grupowe w konferencjach sieci wtyczek (sekcja `group_calls` opisu dodatku, od 0.9.29).
//!
//! Każdy uczestnik łączy się z każdym (najwyżej [`hejka_theme::plugin::MAX_GROUP_CALL`] osób). Wtyczka prowadzi
//! listę uczestników i podaje osobne łącze na uczestnika (`GroupCallPeer`), a łącze działa jak zwykła
//! rozmowa: opis sesji, kandydaci, serwery i koniec mają numer `call`. Media – okno `group-call`
//! (`app/ui/group-call.js`): WebRTC albo na Linuksie natywny obieg (`media.rs`) na każde łącze, ze
//! wspólną kamerą.
//!
//! Jedna rozmowa programu naraz: trwająca rozmowa z kontaktem wyklucza grupową i odwrotnie. Zaproszenie
//! dzwoni tym samym okienkiem co rozmowa z kontaktem (`calls.rs`, pole `room`).

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use hejka_core::account::AccountId;
use hejka_xmpp::{Command, Event, GroupPerson};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::calls::{IceDraft, MAX_CANDIDATE, MAX_QUEUE, MAX_SDP};
use crate::net::{Net, lock};

/// Okno rozmowy grupowej.
pub const WINDOW: &str = "group-call";

/// Rozmowa trwająca w konferencji (pasek „Trwa rozmowa grupowa”), także bez naszego udziału.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Live {
    pub video: bool,
    /// Nazwy uczestników (bez nas).
    pub people: Vec<String>,
    /// Jesteśmy w tej rozmowie.
    pub joined: bool,
}

/// Uczestnik, z którym mamy łącze.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct Link {
    call: u32,
    name: String,
    /// Adres do awatara.
    jid: String,
    /// Ofertę przygotowujemy my.
    offer: bool,
}

#[derive(Clone, Debug, Serialize)]
struct Group {
    account: u32,
    room: String,
    name: String,
    video: bool,
    #[serde(skip)]
    links: Vec<Link>,
    #[serde(skip)]
    ready: bool,
    #[serde(skip)]
    ended: bool,
    #[serde(skip)]
    queue: VecDeque<Value>,
}

/// Trwające rozmowy grupowe: (konto, konferencja) → (z obrazem, nazwy uczestników).
type LiveCalls = HashMap<(u32, String), (bool, Vec<String>)>;

#[derive(Default)]
pub struct GroupCalls {
    live: Mutex<LiveCalls>,
    current: Mutex<Option<Group>>,
    #[cfg(target_os = "linux")]
    native: Mutex<Natives>,
    /// Ostatnie klatki obrazu (JPEG): numer łącza, własna kamera – 0.
    #[cfg(target_os = "linux")]
    frames: Mutex<HashMap<u32, Vec<u8>>>,
    #[cfg(target_os = "linux")]
    frame_seq: std::sync::atomic::AtomicU64,
}

/// Natywny obieg (Linux): wspólna kamera i osobne połączenie z każdym uczestnikiem.
#[cfg(target_os = "linux")]
#[derive(Default)]
struct Natives {
    camera: Option<crate::media::SharedCamera>,
    links: HashMap<u32, crate::media::Native>,
    mute: bool,
    camera_off: bool,
    volume: Option<f64>,
}

/// Trwa nasza rozmowa grupowa.
pub fn active(app: &AppHandle) -> bool {
    lock(&app.state::<GroupCalls>().current)
        .as_ref()
        .is_some_and(|g| !g.ended)
}

/// Zdarzenie do okna: od razu, gdy okno gotowe, inaczej do kolejki.
fn to_window(app: &AppHandle, ev: Value) {
    let calls = app.state::<GroupCalls>();
    let mut g = lock(&calls.current);
    let Some(c) = g.as_mut() else { return };
    if c.ready {
        drop(g);
        let _ = app.emit_to(WINDOW, "group-call-event", ev);
    } else if c.queue.len() < MAX_QUEUE {
        c.queue.push_back(ev);
    }
}

fn changed(app: &AppHandle, account: u32, room: &str) {
    crate::platform::call_on_lock_screen(app, crate::calls::in_call(app));
    let _ = app.emit(
        "group-call-changed",
        json!({ "account": account, "jid": room }),
    );
}

/// Nazwa uczestnika: z listy kontaktów, a spoza listy – pseudonim z konferencji.
fn name_of(app: &AppHandle, account: u32, who: &GroupPerson) -> String {
    let net = app.state::<Net>();
    let model = net.model();
    if model.roster.get(AccountId(account), &who.jid).is_some() {
        model.roster.display_name(AccountId(account), &who.jid)
    } else {
        who.nick.clone()
    }
}

/// Zdarzenia rozmów z sesji; `true` – zdarzenie dotyczyło rozmowy grupowej.
pub fn on_event(app: &AppHandle, account: u32, ev: &Event) -> bool {
    match ev {
        Event::GroupCall { room, state } => {
            let calls = app.state::<GroupCalls>();
            let key = (account, room.clone());
            match state {
                Some(s) => {
                    let people = s.people.iter().map(|p| name_of(app, account, p)).collect();
                    lock(&calls.live).insert(key, (s.video, people));
                    if let Some(who) = &s.ring {
                        let from = name_of(app, account, who);
                        crate::calls::ring_group(app, account, room, &from, s.video);
                    }
                }
                None => {
                    lock(&calls.live).remove(&key);
                    crate::calls::group_ring_over(app, account, room);
                }
            }
            changed(app, account, room);
            true
        }
        Event::GroupCallPeer {
            room,
            call,
            who,
            offer,
        } => {
            let link = Link {
                call: *call,
                name: name_of(app, account, who),
                jid: who.jid.clone(),
                offer: *offer,
            };
            let ours = {
                let calls = app.state::<GroupCalls>();
                let mut g = lock(&calls.current);
                match g.as_mut() {
                    Some(g) if !g.ended && g.account == account && g.room == *room => {
                        g.links.push(link.clone());
                        true
                    }
                    _ => false,
                }
            };
            let send = |cmd| {
                let _ = app.state::<Net>().send(AccountId(account), cmd);
            };
            if ours {
                to_window(app, json!({ "kind": "peer", "peer": link }));
                send(Command::CallServers { call: *call });
            } else {
                send(Command::CallHangup {
                    call: *call,
                    reject: false,
                });
            }
            true
        }
        Event::GroupCallEnded { room, reason } => {
            let ours = lock(&app.state::<GroupCalls>().current)
                .as_ref()
                .is_some_and(|g| !g.ended && g.account == account && g.room == *room);
            if ours {
                over(app, reason);
            }
            true
        }
        Event::CallRemoteSdp { call, sdp, offer } if has_link(app, account, *call) => {
            to_window(
                app,
                json!({ "kind": "sdp", "call": call, "sdp": sdp, "offer": offer }),
            );
            true
        }
        Event::CallCandidate {
            call,
            mid,
            candidate,
        } if has_link(app, account, *call) => {
            to_window(
                app,
                json!({ "kind": "candidate", "call": call, "mid": mid, "candidate": candidate }),
            );
            true
        }
        Event::CallServers { call, servers } if has_link(app, account, *call) => {
            let media = app.state::<crate::state::AppState>().settings().media;
            let servers = crate::calls::merge_servers(&media, servers.clone(), &[]);
            to_window(
                app,
                json!({ "kind": "servers", "call": call, "servers": servers }),
            );
            true
        }
        Event::CallProceed { call } => has_link(app, account, *call),
        Event::CallEnded { call, reason } if has_link(app, account, *call) => {
            drop_link(app, *call);
            to_window(
                app,
                json!({ "kind": "gone", "call": call, "reason": reason }),
            );
            true
        }
        _ => false,
    }
}

fn has_link(app: &AppHandle, account: u32, call: u32) -> bool {
    lock(&app.state::<GroupCalls>().current)
        .as_ref()
        .is_some_and(|g| g.account == account && g.links.iter().any(|l| l.call == call))
}

fn drop_link(app: &AppHandle, call: u32) {
    let calls = app.state::<GroupCalls>();
    if let Some(g) = lock(&calls.current).as_mut() {
        g.links.retain(|l| l.call != call);
    }
    #[cfg(target_os = "linux")]
    {
        // Zamknięcie obiegu poza blokadą – jego wątki mogą właśnie oddawać klatkę.
        let old = lock(&calls.native).links.remove(&call);
        drop(old);
        lock(&calls.frames).remove(&call);
    }
}

/// Zwalnia urządzenia i połączenia natywne.
fn release(app: &AppHandle) {
    #[cfg(target_os = "linux")]
    {
        let calls = app.state::<GroupCalls>();
        let old = std::mem::take(&mut *lock(&calls.native));
        drop(old);
        lock(&calls.frames).clear();
    }
    #[cfg(not(target_os = "linux"))]
    let _ = app;
}

/// Koniec naszego udziału: okno pokazuje powód.
fn over(app: &AppHandle, reason: &str) {
    to_window(app, json!({ "kind": "ended", "reason": reason }));
    let who = {
        let calls = app.state::<GroupCalls>();
        let mut g = lock(&calls.current);
        let Some(g) = g.as_mut().filter(|g| !g.ended) else {
            return;
        };
        g.ended = true;
        g.links.clear();
        (g.account, g.room.clone())
    };
    release(app);
    crate::addons::play(app, "call_end");
    changed(app, who.0, &who.1);
}

/// Wejście do rozmowy grupowej w konferencji `room` (nowej albo trwającej) i jej okno.
pub fn enter(app: &AppHandle, account: u32, room: &str, video: bool) -> Result<(), String> {
    let max = crate::protocols::protocol_of(app, account).map_or(0, |(_, p)| p.group_calls);
    if max == 0 {
        return Err(tr!("Ta sieć nie ma rozmów grupowych."));
    }
    let name = {
        let net = app.state::<Net>();
        let model = net.model();
        crate::net::room_title(&model, AccountId(account), room)
    };
    let calls = app.state::<GroupCalls>();
    let join = lock(&calls.live).contains_key(&(account, room.to_owned()));
    if crate::calls::in_call(app) {
        return Err(tr!("Trwa już inna rozmowa."));
    }
    *lock(&calls.current) = Some(Group {
        account,
        room: room.to_owned(),
        name,
        video,
        links: Vec::new(),
        ready: false,
        ended: false,
        queue: VecDeque::new(),
    });
    // Najpierw okno, potem polecenie – jak w `call_start` (zakleszczenie zdarzeń przy tworzeniu okna).
    // Okno poprzedniej, zakończonej rozmowy wczytuje się od nowa („group-call-reload”).
    let win = crate::platform::Win {
        label: WINDOW,
        title: &tr!("Rozmowa grupowa"),
        url: "group-call.html".into(),
        size: (640.0, 520.0),
        min_size: (340.0, 420.0),
    };
    if let Err(e) = crate::platform::open(app, win, true) {
        *lock(&calls.current) = None;
        return Err(e);
    }
    let _ = app.emit("group-call-reload", ());
    if let Err(e) = app.state::<Net>().send(
        AccountId(account),
        Command::GroupCallJoin {
            room: room.to_owned(),
            video,
            join,
        },
    ) {
        over(app, &e);
        return Err(e);
    }
    changed(app, account, room);
    Ok(())
}

/// Zamknięcie okna – wyjście z rozmowy.
pub fn window_closed(app: &AppHandle) {
    leave(app);
    *lock(&app.state::<GroupCalls>().current) = None;
}

fn leave(app: &AppHandle) {
    let who = lock(&app.state::<GroupCalls>().current)
        .as_ref()
        .filter(|g| !g.ended)
        .map(|g| (g.account, g.room.clone()));
    if let Some((account, room)) = who {
        let _ = app
            .state::<Net>()
            .send(AccountId(account), Command::GroupCallLeave { room });
        over(app, &tr!("Rozmowa grupowa została zakończona."));
    }
}

// ---------------------------------------------------------------- komendy

/// Rozpoczęcie rozmowy grupowej albo dołączenie do trwającej (asynchronicznie – otwiera okno).
#[tauri::command]
pub async fn group_call_start(
    app: AppHandle,
    account: u32,
    jid: String,
    video: bool,
) -> Result<(), String> {
    crate::net::account_id(&app.state::<crate::state::AppState>(), account)?;
    let jid = crate::net::peer_jid(&jid)?;
    enter(&app, account, &jid, video)
}

/// Rozmowa trwająca w konferencji (pasek w oknie rozmów).
#[tauri::command]
pub fn group_call_state(calls: State<'_, GroupCalls>, account: u32, jid: String) -> Option<Live> {
    let (video, people) = lock(&calls.live).get(&(account, jid.clone())).cloned()?;
    let joined = lock(&calls.current)
        .as_ref()
        .is_some_and(|g| !g.ended && g.account == account && g.room == jid);
    Some(Live {
        video,
        people,
        joined,
    })
}

/// Okno wczytane: rozmowa i zdarzenia, które przyszły wcześniej.
#[tauri::command]
pub fn group_call_ready(calls: State<'_, GroupCalls>) -> Result<Value, String> {
    let mut g = lock(&calls.current);
    let g = g.as_mut().ok_or_else(|| tr!("Nie ma rozmowy"))?;
    g.ready = true;
    let events: Vec<Value> = g.queue.drain(..).collect();
    Ok(json!({ "call": g, "native": cfg!(target_os = "linux"), "events": events }))
}

/// Wyjście z rozmowy.
#[tauri::command]
pub fn group_call_leave(app: AppHandle) {
    leave(&app);
}

/// Czynność okna na łączu z uczestnikiem.
#[derive(Debug, Deserialize)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum LinkAction {
    /// Własny opis sesji (WebRTC okna).
    Sdp { sdp: String },
    /// Własny kandydat ICE (WebRTC okna).
    Candidate { mid: String, candidate: String },
    /// Koniec łącza (nie udało się połączyć).
    Drop,
    /// Natywny obieg: start z serwerami; łącze z naszą ofertą od razu ją przygotowuje.
    NativeStart { servers: Vec<IceDraft> },
    /// Natywny obieg: opis sesji uczestnika.
    NativeRemote { sdp: String, offer: bool },
    /// Natywny obieg: kandydat uczestnika.
    NativeCandidate { mid: String, candidate: String },
}

fn check(action: &LinkAction) -> Result<(), String> {
    let sdp_ok = |s: &str| s.len() <= MAX_SDP && s.starts_with("v=0");
    let cand_ok = |m: &str, c: &str| c.len() <= MAX_CANDIDATE && !m.is_empty() && m.len() <= 64;
    match action {
        LinkAction::Sdp { sdp } | LinkAction::NativeRemote { sdp, .. } if !sdp_ok(sdp) => {
            Err(tr!("Nieprawidłowy opis sesji"))
        }
        LinkAction::Candidate { mid, candidate }
        | LinkAction::NativeCandidate { mid, candidate }
            if !cand_ok(mid, candidate) =>
        {
            Err(tr!("Nieprawidłowy kandydat"))
        }
        _ => Ok(()),
    }
}

#[tauri::command]
pub async fn group_call_link(app: AppHandle, call: u32, action: LinkAction) -> Result<(), String> {
    check(&action)?;
    let (account, link, video) = lock(&app.state::<GroupCalls>().current)
        .as_ref()
        .and_then(|g| {
            let l = g.links.iter().find(|l| l.call == call)?;
            Some((g.account, l.clone(), g.video))
        })
        .ok_or_else(|| tr!("Nie ma takiej rozmowy"))?;
    let send = |cmd| app.state::<Net>().send(AccountId(account), cmd);
    match action {
        LinkAction::Sdp { sdp } => send(Command::CallSdp { call, sdp }),
        LinkAction::Candidate { mid, candidate } => send(Command::CallCandidate {
            call,
            mid,
            candidate,
        }),
        LinkAction::Drop => {
            drop_link(&app, call);
            send(Command::CallHangup {
                call,
                reject: false,
            })
        }
        #[cfg(target_os = "linux")]
        LinkAction::NativeStart { servers } => {
            native_start(&app, account, &link, video, crate::calls::ice_of(servers))
        }
        #[cfg(target_os = "linux")]
        LinkAction::NativeRemote { sdp, offer } => native_do(&app, call, |n| n.remote(&sdp, offer)),
        #[cfg(target_os = "linux")]
        LinkAction::NativeCandidate { mid, candidate } => native_do(&app, call, |n| {
            n.candidate(&mid, &candidate);
            Ok(())
        }),
        #[cfg(not(target_os = "linux"))]
        _ => {
            let _ = (link, video);
            Err(tr!("Brak natywnego dźwięku na tym systemie"))
        }
    }
}

/// Mikrofon, kamera i głośność (0–100) natywnego obiegu; pierwsze wywołanie w rozmowie wideo włącza kamerę.
/// `true` – kamera działa.
#[tauri::command]
pub async fn group_call_controls(
    app: AppHandle,
    mute: bool,
    camera_off: bool,
    volume: u8,
) -> Result<bool, String> {
    #[cfg(target_os = "linux")]
    {
        let video = lock(&app.state::<GroupCalls>().current)
            .as_ref()
            .filter(|g| !g.ended)
            .map(|g| g.video)
            .ok_or_else(|| tr!("Nie ma rozmowy"))?;
        let calls = app.state::<GroupCalls>();
        if video {
            camera_on(&app);
        }
        let mut n = lock(&calls.native);
        n.mute = mute;
        n.camera_off = camera_off;
        n.volume = Some(f64::from(volume.min(100)) / 100.0);
        if let Some(c) = &n.camera {
            c.off(camera_off);
        }
        for l in n.links.values() {
            apply(&n, l);
        }
        Ok(n.camera.is_some())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (app, mute, camera_off, volume);
        Err(tr!("Brak natywnego dźwięku na tym systemie"))
    }
}

// ---------------------------------------------------------------- natywny obieg (Linux)

#[cfg(target_os = "linux")]
fn apply(n: &Natives, link: &crate::media::Native) {
    link.mute(n.mute);
    link.camera_off(n.camera_off);
    link.set_volume(n.volume.unwrap_or(1.0));
}

/// Wspólna kamera (raz na rozmowę); brak kamery – rozmowa bez naszego obrazu, z komunikatem w oknie.
#[cfg(target_os = "linux")]
fn camera_on(app: &AppHandle) {
    // Łącza startują równolegle – kamerę otwiera pierwsze z nich, następne czeka i zastaje ją gotową.
    static STARTING: Mutex<()> = Mutex::new(());
    let _one = lock(&STARTING);
    let calls = app.state::<GroupCalls>();
    if lock(&calls.native).camera.is_some() {
        return;
    }
    crate::devices::release(app);
    let devices = crate::devices::chosen(app);
    let handle = app.clone();
    let sink = std::sync::Arc::new(move |jpeg| frame(&handle, 0, jpeg));
    match crate::media::SharedCamera::start(&devices.camera, sink) {
        Ok(c) => lock(&calls.native).camera = Some(c),
        Err(e) => to_window(app, json!({ "kind": "notice", "text": e })),
    }
}

#[cfg(target_os = "linux")]
fn native_do(
    app: &AppHandle,
    call: u32,
    f: impl FnOnce(&crate::media::Native) -> Result<(), String>,
) -> Result<(), String> {
    let calls = app.state::<GroupCalls>();
    let n = lock(&calls.native);
    f(n.links
        .get(&call)
        .ok_or_else(|| tr!("Rozmowa nie ma uruchomionego dźwięku"))?)
}

#[cfg(target_os = "linux")]
fn native_start(
    app: &AppHandle,
    account: u32,
    link: &Link,
    video: bool,
    servers: Vec<crate::media::Ice>,
) -> Result<(), String> {
    use crate::media::{Native, Out};
    let call = link.call;
    let handle = app.clone();
    let sink: std::sync::Arc<dyn Fn(Out) + Send + Sync> = std::sync::Arc::new(move |out| {
        let send = |cmd| {
            let _ = handle.state::<Net>().send(AccountId(account), cmd);
        };
        match out {
            Out::Sdp(sdp) => send(Command::CallSdp { call, sdp }),
            Out::Candidate { mid, line } => send(Command::CallCandidate {
                call,
                mid,
                candidate: line,
            }),
            Out::State(state) => to_window(
                &handle,
                json!({ "kind": "state", "call": call, "state": state }),
            ),
            Out::Error(e) => to_window(
                &handle,
                json!({ "kind": "error", "call": call, "error": e }),
            ),
            // O braku kamery mówi już wspólna kamera.
            Out::Notice(_) => {}
            Out::Frame { remote: true, jpeg } => frame(&handle, call, jpeg),
            Out::Frame { remote: false, .. } => {}
        }
    });
    let devices = crate::devices::chosen(app);
    let calls = app.state::<GroupCalls>();
    if video {
        camera_on(app);
    } else {
        crate::devices::release(app);
    }
    let camera = lock(&calls.native).camera.is_some();
    let native = Native::start_shared(&servers, video, camera, &devices, sink)?;
    if link.offer {
        native.offer();
    }
    let mut n = lock(&calls.native);
    apply(&n, &native);
    n.links.insert(call, native);
    Ok(())
}

#[cfg(target_os = "linux")]
fn frame(app: &AppHandle, call: u32, jpeg: Vec<u8>) {
    if jpeg.len() > crate::media::MAX_FRAME || !jpeg.starts_with(&[0xff, 0xd8]) {
        return;
    }
    let calls = app.state::<GroupCalls>();
    let ready = lock(&calls.current).as_ref().is_some_and(|g| {
        g.ready && !g.ended && (call == 0 || g.links.iter().any(|l| l.call == call))
    });
    if !ready {
        return;
    }
    lock(&calls.frames).insert(call, jpeg);
    let seq = calls
        .frame_seq
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        + 1;
    let _ = app.emit_to(
        WINDOW,
        "group-call-event",
        json!({ "kind": "frame", "call": call, "seq": seq }),
    );
}

/// Klatka dla okna: `hejkaframe://localhost/group/<numer łącza>` (własna kamera – 0).
#[cfg(target_os = "linux")]
pub fn frame_at(app: &AppHandle, label: &str, path: &str) -> Option<Vec<u8>> {
    let call: u32 = path.strip_prefix("/group/")?.parse().ok()?;
    if label != WINDOW {
        return None;
    }
    lock(&app.state::<GroupCalls>().frames).get(&call).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_actions_are_checked() {
        let parse = |v: Value| serde_json::from_value::<LinkAction>(v);
        let ok = |v: Value| check(&parse(v).unwrap()).is_ok();
        assert!(ok(json!({ "kind": "sdp", "sdp": "v=0\r\n" })));
        assert!(!ok(json!({ "kind": "sdp", "sdp": "x" })));
        assert!(!ok(
            json!({ "kind": "native-remote", "sdp": format!("v=0{}", "a".repeat(MAX_SDP)), "offer": true })
        ));
        assert!(ok(
            json!({ "kind": "candidate", "mid": "0", "candidate": "candidate:1" })
        ));
        assert!(!ok(
            json!({ "kind": "native-candidate", "mid": "", "candidate": "candidate:1" })
        ));
        assert!(!ok(
            json!({ "kind": "candidate", "mid": "0", "candidate": "a".repeat(MAX_CANDIDATE + 1) })
        ));
        assert!(ok(json!({ "kind": "drop" })));
        assert!(parse(json!({ "kind": "inna" })).is_err());
        assert!(parse(json!({ "kind": "sdp", "sdp": "v=0", "x": 1 })).is_err());
    }
}
