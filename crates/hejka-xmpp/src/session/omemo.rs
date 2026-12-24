//! OMEMO 0.3 w sesji (XEP-0384 `eu.siacs.conversations.axolotl`, jak Conversations, Gajim, Dino):
//! lista urządzeń i pakiet kluczy w PEP, pobieranie cudzych, szyfrowanie wysyłanych wiadomości
//! rozmówcom z włączonym szyfrowaniem ([`Command::SetOmemo`]) i odszyfrowanie odebranych
//! (na żywo, kopie z innych połączeń, archiwum serwera). Kryptografia – `hejka-omemo`.
//!
//! Wiadomość do rozmówcy z szyfrowaniem czeka w kolejce, aż przyjdą listy urządzeń (jego
//! i własna) oraz pakiety kluczy urządzeń bez sesji. Gdy żadne urządzenie rozmówcy nie ma sesji –
//! błąd i wiadomość **nie wychodzi** (nigdy jawnie). Pakiety, listy i zaszyfrowane strofy to obce
//! dane: limity urządzeń i rozmiarów, numery urządzeń 1…2³¹−1.
//!
//! [`Command::SetOmemo`]: crate::Command::SetOmemo

use hejka_core::{i18n, tr};
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use hejka_omemo::{Bundle, Encrypted, Error as OmemoError, Key, MAX_DEVICES, Omemo};
use tokio_xmpp::jid::{BareJid, Jid};
use tokio_xmpp::minidom::Element;
use tokio_xmpp::parsers::data_forms::{DataForm, DataFormType, Field};
use tokio_xmpp::parsers::iq::Iq;
use tokio_xmpp::parsers::legacy_omemo as x;
use tokio_xmpp::parsers::message::{Lang, Message};
use tokio_xmpp::parsers::pubsub::event::{Event as PubSubEvent, Payload};
use tokio_xmpp::parsers::pubsub::pubsub::{Item, Items, Publish, PublishOptions};
use tokio_xmpp::parsers::pubsub::{ItemId, NodeName, PubSub};

use super::{Pending, Session};
use crate::{Event, OmemoDevice, OmemoTrust};

pub(crate) const NS: &str = "eu.siacs.conversations.axolotl";
const NODE_DEVICES: &str = "eu.siacs.conversations.axolotl.devicelist";
const NODE_BUNDLES: &str = "eu.siacs.conversations.axolotl.bundles:";
const NS_EME: &str = "urn:xmpp:eme:0";
const NS_HINTS: &str = "urn:xmpp:hints";
const NS_OOB: &str = "jabber:x:oob";
const NS_PUBLISH_OPTIONS: &str = "http://jabber.org/protocol/pubsub#publish-options";
/// Treść zastępcza dla programów bez OMEMO.
const FALLBACK: &str = "Ta wiadomość jest zaszyfrowana OMEMO – Twój program jej nie odczyta.";
/// Najwięcej wiadomości czekających na klucze i najdłuższe czekanie.
const MAX_QUEUE: usize = 64;
const QUEUE_TIMEOUT: Duration = Duration::from_secs(30);
/// Pytania o klucze idą, dopóki sesja czeka na mniej odpowiedzi (jej limit to 256 zapytań).
const MAX_ASKED: usize = 128;
/// Najwięcej rozmówców z włączonym szyfrowaniem.
const MAX_PEERS: usize = 4096;

/// Wiadomość (albo samo pytanie o urządzenia) czekająca na listy urządzeń i pakiety kluczy.
struct Queued {
    peer: BareJid,
    /// `None` – tylko pobranie urządzeń dla [`Event::OmemoDevices`].
    msg: Option<Message>,
    since: Instant,
}

/// Stan OMEMO sesji.
pub(super) struct State {
    dev: Omemo,
    /// Rozmówcy z włączonym szyfrowaniem.
    peers: HashSet<BareJid>,
    /// Listy urządzeń (własna i kontaktów) z tego połączenia.
    lists: HashMap<BareJid, Vec<u32>>,
    asked_lists: HashSet<BareJid>,
    asked_bundles: HashSet<(BareJid, u32)>,
    /// Pakiety, których w tym połączeniu nie udało się pobrać albo użyć.
    failed: HashSet<(BareJid, u32)>,
    queue: VecDeque<Queued>,
    /// Stan do zapisania ([`Event::OmemoState`]); pakiet do ponownej publikacji.
    dirty: bool,
    republish: bool,
    /// Urządzenia, którym trzeba odpowiedzieć pustą wiadomością: ich wiadomość wstępna założyła sesję,
    /// a do naszej odpowiedzi wysyłałyby kolejne wstępne (XEP-0384 0.3 §4.6).
    answer: HashSet<(BareJid, u32)>,
    /// Urządzenia z zepsutą sesją: do pobrania nowy pakiet kluczy; `repaired` – już raz naprawiane w tym
    /// połączeniu (bez pętli, gdy to nie pomaga).
    repair: HashSet<(BareJid, u32)>,
    repairing: HashSet<(BareJid, u32)>,
    repaired: HashSet<(BareJid, u32)>,
}

/// Wynik odszyfrowania wiadomości.
pub(super) enum Opened {
    /// Bez `<encrypted>` – zwykła wiadomość.
    Plain,
    /// Odszyfrowana; treść już w wiadomości.
    Decrypted { trusted: bool },
    /// Nie udało się odszyfrować – w treści komunikat o błędzie (wiadomość nie jest szyfrowana).
    Failed,
    /// Do pominięcia (duplikat z archiwum, wymiana kluczy bez treści, własna wysłana).
    Drop,
}

impl Opened {
    /// Oznaczenie wiadomości: (zaszyfrowana, niezaufana).
    pub(super) fn marks(&self) -> (bool, bool) {
        match self {
            Opened::Decrypted { trusted } => (true, !trusted),
            _ => (false, false),
        }
    }
}

/// Poprawny numer urządzenia (XEP-0384 0.3: 31 bitów, bez zera).
fn valid_device(id: u32) -> bool {
    (1..=i32::MAX as u32).contains(&id)
}

/// Lista urządzeń z pozycji PEP (bez powtórzeń, z limitem).
fn device_list(payload: Option<&Element>) -> Vec<u32> {
    let Some(list) = payload.and_then(|p| x::DeviceList::try_from(p.clone()).ok()) else {
        return Vec::new();
    };
    let mut out: Vec<u32> = Vec::new();
    for d in list.devices {
        if valid_device(d.id) && !out.contains(&d.id) && out.len() < MAX_DEVICES {
            out.push(d.id);
        }
    }
    out
}

/// Pakiet kluczy z pozycji PEP (wszystkie części obowiązkowe; klucze 33 B, podpis 64 B).
fn bundle_of(payload: Option<&Element>) -> Option<Bundle> {
    let b = x::Bundle::try_from(payload?.clone()).ok()?;
    let spk = b.signed_pre_key_public?;
    let sig = b.signed_pre_key_signature?;
    let ik = b.identity_key?;
    let ok = |k: &[u8]| k.len() == 33;
    if !ok(&spk.data) || !ok(&ik.data) || sig.data.len() != 64 {
        return None;
    }
    let pre_keys: Vec<(u32, Vec<u8>)> = b
        .prekeys
        .map(|p| p.keys)
        .unwrap_or_default()
        .into_iter()
        .filter(|k| ok(&k.data))
        .take(256)
        .map(|k| (k.pre_key_id, k.data))
        .collect();
    Some(Bundle {
        signed_pre_key_id: spk.signed_pre_key_id.unwrap_or(0),
        signed_pre_key: spk.data,
        signature: sig.data,
        identity_key: ik.data,
        pre_keys,
    })
}

fn bundle_element(b: &Bundle) -> Element {
    x::Bundle {
        signed_pre_key_public: Some(x::SignedPreKeyPublic {
            signed_pre_key_id: Some(b.signed_pre_key_id),
            data: b.signed_pre_key.clone(),
        }),
        signed_pre_key_signature: Some(x::SignedPreKeySignature {
            data: b.signature.clone(),
        }),
        identity_key: Some(x::IdentityKey {
            data: b.identity_key.clone(),
        }),
        prekeys: Some(x::Prekeys {
            keys: b
                .pre_keys
                .iter()
                .map(|(id, k)| x::PreKeyPublic {
                    pre_key_id: *id,
                    data: k.clone(),
                })
                .collect(),
        }),
    }
    .into()
}

/// `<encrypted>` z wiadomości (z limitem kluczy).
pub(super) fn encrypted_of(m: &Message) -> Option<Encrypted> {
    let el = m.payloads.iter().find(|p| p.is("encrypted", NS))?;
    let e = x::Encrypted::try_from(el.clone()).ok()?;
    if !valid_device(e.header.sid) {
        return None;
    }
    Some(Encrypted {
        sid: e.header.sid,
        keys: e
            .header
            .keys
            .into_iter()
            .take(MAX_DEVICES * 4)
            .map(|k| Key {
                rid: k.rid,
                prekey: k.prekey,
                data: k.data,
            })
            .collect(),
        iv: e.header.iv.data,
        payload: e.payload.map(|p| p.data),
    })
}

/// Odszyfrowana treść (albo komunikat) w miejsce zaszyfrowanej.
pub(super) fn set_body(m: &mut Message, text: String) {
    m.bodies.clear();
    m.bodies.insert(Lang(String::new()), text);
    m.payloads.retain(|p| !p.is("encrypted", NS));
}

fn encrypted_element(e: Encrypted) -> Element {
    x::Encrypted {
        header: x::Header {
            sid: e.sid,
            keys: e
                .keys
                .into_iter()
                .map(|k| x::Key {
                    rid: k.rid,
                    prekey: k.prekey,
                    data: k.data,
                })
                .collect(),
            iv: x::IV { data: e.iv },
        },
        payload: e.payload.map(|data| x::Payload { data }),
    }
    .into()
}

/// Węzły OMEMO publiczne (XEP-0384 0.3 §4.3 – inni pobierają je bez subskrypcji).
fn open_access() -> PublishOptions {
    PublishOptions {
        form: Some(DataForm::new(
            DataFormType::Submit,
            NS_PUBLISH_OPTIONS,
            vec![Field::text_single("pubsub#access_model", "open")],
        )),
    }
}

impl State {
    /// Stan z zapisu; brak albo uszkodzony – nowe urządzenie (`true` – trzeba je zapisać).
    pub(super) fn new(saved: Option<&[u8]>) -> (Self, Option<String>) {
        let (dev, note) = match saved.map(Omemo::load) {
            Some(Ok(d)) => (d, None),
            Some(Err(e)) => (
                Omemo::generate(),
                Some(tr!(
                    "Zapis kluczy OMEMO jest nieczytelny ({error}) – utworzono nowe urządzenie OMEMO",
                    error = i18n::tr(&e.to_string())
                )),
            ),
            None => (Omemo::generate(), None),
        };
        let fresh = saved.is_none() || note.is_some();
        (
            State {
                dev,
                peers: HashSet::new(),
                lists: HashMap::new(),
                asked_lists: HashSet::new(),
                asked_bundles: HashSet::new(),
                failed: HashSet::new(),
                queue: VecDeque::new(),
                dirty: fresh,
                republish: false,
                answer: HashSet::new(),
                repair: HashSet::new(),
                repairing: HashSet::new(),
                repaired: HashSet::new(),
            },
            note,
        )
    }

    pub(super) fn enabled_for(&self, jid: &BareJid) -> bool {
        self.peers.contains(jid)
    }

    pub(super) fn is_mine(&self, device: u32) -> bool {
        self.dev.device_id() == device
    }

    /// Jedyny z `members`, który ma urządzenie `device`.
    pub(super) fn owner_of(&self, device: u32, members: &HashSet<BareJid>) -> Option<BareJid> {
        let mut found = members
            .iter()
            .filter(|j| self.lists.get(*j).is_some_and(|l| l.contains(&device)));
        found.next().filter(|_| found.next().is_none()).cloned()
    }

    /// Wiadomość z urządzenia `device`: nieznane na liście – lista jest nieaktualna, następna wiadomość
    /// pobierze nową (o zmianach list osób spoza kontaktów serwer nie powiadamia).
    pub(super) fn seen_device(&mut self, jid: &BareJid, device: u32) {
        if self.lists.get(jid).is_some_and(|l| !l.contains(&device)) {
            self.forget_list(jid);
        }
    }

    fn forget_list(&mut self, jid: &BareJid) {
        self.lists.remove(jid);
        self.asked_lists.remove(jid);
    }
}

impl Session {
    /// Po zalogowaniu: własna lista urządzeń (dopisanie tego urządzenia) i pakiet kluczy.
    pub(super) async fn omemo_online(&mut self) {
        let o = &mut self.omemo;
        o.lists.clear();
        o.asked_lists.clear();
        o.asked_bundles.clear();
        o.failed.clear();
        o.repairing.clear();
        o.repaired.clear();
        let me = self.me.clone();
        self.omemo_fetch_list(&me).await;
        self.omemo_publish_bundle().await;
        // Rozmówcy z szyfrowaniem – listy od razu (pierwsza wiadomość nie czeka).
        let peers: Vec<BareJid> = self.omemo.peers.iter().cloned().collect();
        for p in peers {
            self.omemo_fetch_list(&p).await;
        }
    }

    async fn omemo_fetch_list(&mut self, jid: &BareJid) {
        if !self.omemo.asked_lists.insert(jid.clone()) {
            return;
        }
        let to = (*jid != self.me).then(|| Jid::from(jid.clone()));
        let id = self.track(Pending::OmemoList(jid.clone()), to.clone());
        let q = PubSub::Items(Items::new(NODE_DEVICES));
        let mut iq = Iq::from_get(id, q);
        if let Some(t) = to {
            iq = iq.with_to(t);
        }
        self.send(iq).await;
    }

    async fn omemo_fetch_bundle(&mut self, jid: &BareJid, device: u32) {
        if !self.omemo.asked_bundles.insert((jid.clone(), device)) {
            return;
        }
        let to = (*jid != self.me).then(|| Jid::from(jid.clone()));
        let id = self.track(Pending::OmemoBundle(jid.clone(), device), to.clone());
        let q = PubSub::Items(Items::new(&format!("{NODE_BUNDLES}{device}")));
        let mut iq = Iq::from_get(id, q);
        if let Some(t) = to {
            iq = iq.with_to(t);
        }
        self.send(iq).await;
    }

    pub(super) async fn omemo_publish_bundle(&mut self) {
        let b = self.omemo.dev.bundle();
        let node = format!("{NODE_BUNDLES}{}", self.omemo.dev.device_id());
        self.omemo.republish = false;
        self.omemo_publish(node, bundle_element(&b), true).await;
    }

    async fn omemo_publish_list(&mut self, devices: Vec<u32>) {
        let list = x::DeviceList {
            devices: devices.into_iter().map(|id| x::Device { id }).collect(),
        };
        self.omemo_publish(NODE_DEVICES.into(), list.into(), true)
            .await;
    }

    /// Publikacja pozycji „current” węzła; `options` – z dostępem otwartym (XEP-0384 0.3 §4.3).
    async fn omemo_publish(&mut self, node: String, payload: Element, options: bool) {
        let retry = options.then(|| (node.clone(), payload.clone()));
        let id = self.track(Pending::OmemoPublish(retry), None);
        let q = PubSub::Publish {
            publish: Publish {
                node: NodeName(node),
                items: vec![Item {
                    id: Some(ItemId("current".into())),
                    publisher: None,
                    payload: Some(payload),
                }],
            },
            publish_options: options.then(open_access),
        };
        self.send(Iq::from_set(id, q)).await;
    }

    /// Odmowa publikacji: serwery bez `publish-options` albo z innym ustawieniem istniejącego
    /// węzła odrzucają warunek – ponawiamy bez niego (węzeł PEP jest wtedy zwykle dostępny dla
    /// kontaktów, jak w starszych serwerach).
    pub(super) async fn omemo_publish_error(
        &mut self,
        retry: Option<(String, Element)>,
        error: &tokio_xmpp::parsers::stanza_error::StanzaError,
    ) {
        match retry {
            Some((node, payload)) => self.omemo_publish(node, payload, false).await,
            None => self.emit(Event::Error(tr!(
                "Serwer nie przyjął kluczy OMEMO ({error})",
                error = format!("{:?}", error.defined_condition)
            ))),
        }
    }

    /// Nowa lista urządzeń adresu (odpowiedź albo powiadomienie PEP). Własna bez tego
    /// urządzenia – dopisujemy je i publikujemy.
    async fn omemo_set_list(&mut self, jid: BareJid, devices: Vec<u32>) {
        let mine = self.omemo.dev.device_id();
        if jid == self.me && !devices.contains(&mine) {
            let mut list = devices.clone();
            list.truncate(MAX_DEVICES - 1);
            list.push(mine);
            self.omemo_publish_list(list.clone()).await;
            self.omemo.lists.insert(jid, list);
        } else {
            self.omemo.lists.insert(jid, devices);
        }
        self.omemo_progress().await;
    }

    pub(super) async fn omemo_list_result(&mut self, jid: BareJid, payload: Option<Element>) {
        let devices = match payload.map(PubSub::try_from) {
            Some(Ok(PubSub::Items(items))) => items
                .items
                .first()
                .map(|i| device_list(i.payload.as_ref()))
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        self.omemo_set_list(jid, devices).await;
    }

    /// Błąd pobierania listy: adres bez OMEMO (pusta lista).
    pub(super) async fn omemo_list_error(&mut self, jid: BareJid) {
        self.omemo_set_list(jid, Vec::new()).await;
    }

    pub(super) async fn omemo_bundle_result(
        &mut self,
        jid: BareJid,
        device: u32,
        payload: Option<Element>,
    ) {
        let bundle = match payload.map(PubSub::try_from) {
            Some(Ok(PubSub::Items(items))) => items
                .items
                .first()
                .and_then(|i| bundle_of(i.payload.as_ref())),
            _ => None,
        };
        let ok = bundle.is_some_and(|b| {
            self.omemo
                .dev
                .start_session(jid.as_str(), device, &b)
                .is_ok()
        });
        let repairing = self.omemo.repairing.remove(&(jid.clone(), device));
        if ok {
            self.omemo.dirty = true;
            if repairing {
                self.omemo.answer.insert((jid, device));
            }
        } else {
            self.omemo.failed.insert((jid, device));
        }
        self.omemo_progress().await;
    }

    pub(super) async fn omemo_bundle_error(&mut self, jid: BareJid, device: u32) {
        self.omemo.repairing.remove(&(jid.clone(), device));
        self.omemo.failed.insert((jid, device));
        self.omemo_progress().await;
    }

    /// Adresy, dla których szyfrujemy wiadomość do `peer` (poza własnym): rozmówca albo członkowie
    /// pokoju. `None` – listy członków jeszcze nie przyszły.
    fn omemo_recipients(&self, peer: &BareJid) -> Option<Vec<BareJid>> {
        match self.rooms.get(peer) {
            Some(r) => r.extra.recipients(&self.me),
            None => Some(vec![peer.clone()]),
        }
    }

    /// Osoba weszła do pokoju: o zmianach jej listy urządzeń serwer nie powiadamia, jeśli nie jest
    /// kontaktem – przed następną wiadomością pobieramy ją od nowa.
    pub(super) fn omemo_member_seen(&mut self, jid: &BareJid) {
        if *jid != self.me && !self.omemo.peers.contains(jid) {
            self.omemo.forget_list(jid);
        }
    }

    /// Urządzenia, dla których szyfrujemy wiadomość do `peer`: jego (bez odrzuconych) i własne
    /// inne. `None` – brak jeszcze którejś listy.
    fn omemo_targets(&self, peer: &BareJid) -> Option<Vec<(BareJid, u32)>> {
        let o = &self.omemo;
        let people = self.omemo_recipients(peer)?;
        let own = o.lists.get(&self.me)?;
        let mine = o.dev.device_id();
        let mut out = Vec::new();
        for p in people {
            for d in o.lists.get(&p)? {
                out.push((p.clone(), *d));
            }
        }
        if *peer != self.me {
            for d in own.iter().filter(|d| **d != mine) {
                out.push((self.me.clone(), *d));
            }
        }
        Some(
            out.into_iter()
                .filter(|(j, d)| o.dev.trusted(j.as_str(), *d))
                .collect(),
        )
    }

    /// Kolejka: dopytuje o brakujące listy i pakiety, wysyła gotowe wiadomości.
    pub(super) async fn omemo_progress(&mut self) {
        let mut lists = Vec::new();
        let mut bundles = Vec::new();
        let mut ready = Vec::new();
        let mut waiting = VecDeque::new();
        while let Some(q) = self.omemo.queue.pop_front() {
            let Some(targets) = self.omemo_targets(&q.peer) else {
                let mut people = self.omemo_recipients(&q.peer).unwrap_or_default();
                people.push(self.me.clone());
                people.retain(|j| !self.omemo.lists.contains_key(j));
                lists.append(&mut people);
                waiting.push_back(q);
                continue;
            };
            let missing: Vec<(BareJid, u32)> = targets
                .into_iter()
                .filter(|(j, d)| {
                    !self.omemo.dev.has_session(j.as_str(), *d)
                        && !self.omemo.failed.contains(&(j.clone(), *d))
                })
                .collect();
            if missing.is_empty() {
                ready.push(q);
            } else {
                bundles.extend(missing);
                waiting.push_back(q);
            }
        }
        self.omemo.queue = waiting;
        // Duży pokój to setki pytań: reszta idzie po odpowiedziach (każda woła tę funkcję).
        for j in lists {
            if self.pending.len() < MAX_ASKED {
                self.omemo_fetch_list(&j).await;
            }
        }
        for (j, d) in bundles {
            if self.pending.len() < MAX_ASKED {
                self.omemo_fetch_bundle(&j, d).await;
            }
        }
        for q in ready {
            match q.msg {
                Some(msg) => self.omemo_finish(q.peer, msg).await,
                None => self.omemo_emit_devices(&q.peer),
            }
        }
        self.omemo_flush().await;
    }

    /// Szyfruje i wysyła wiadomość z kolejki; bez sesji z urządzeniem rozmówcy – błąd.
    async fn omemo_finish(&mut self, peer: BareJid, mut msg: Message) {
        let targets: Vec<(String, u32)> = self
            .omemo_targets(&peer)
            .unwrap_or_default()
            .into_iter()
            .filter(|(j, d)| self.omemo.dev.has_session(j.as_str(), *d))
            .map(|(j, d)| (j.to_string(), d))
            .collect();
        let room = self.rooms.contains_key(&peer);
        if let Some(r) = self.rooms.get(&peer) {
            // Ustawienia pokoju mogły się zmienić, odkąd włączono szyfrowanie.
            let why = if !r.extra.omemo() {
                Some(tr!(
                    "pokój nie jest już nieanonimowy i tylko dla członków, więc nie wiadomo, dla kogo szyfrować"
                ))
            } else if r.extra.too_many() {
                Some(tr!("pokój ma za dużo członków"))
            } else {
                None
            };
            if let Some(why) = why {
                return self.emit(Event::Error(tr!(
                    "Wiadomość do {jid} nie została wysłana: {reason}. Wyłącz szyfrowanie OMEMO, \
                     aby wysłać ją bez szyfrowania.",
                    jid = peer,
                    reason = why
                )));
            }
        }
        if !targets.iter().any(|(j, _)| *j != self.me.as_str()) {
            let why = if room {
                tr!("nikt inny w pokoju nie ma zaufanych kluczy OMEMO")
            } else if self.omemo.lists.get(&peer).is_none_or(|l| l.is_empty()) {
                tr!("rozmówca nie ma OMEMO albo nie udostępnia kluczy")
            } else {
                tr!("brak zaufanego urządzenia rozmówcy z kluczami")
            };
            return self.emit(Event::Error(tr!(
                "Wiadomość do {jid} nie została wysłana: {reason}. Wyłącz szyfrowanie OMEMO, \
                 aby wysłać ją bez szyfrowania.",
                jid = peer,
                reason = why
            )));
        }
        let body = msg.bodies.values().next().cloned().unwrap_or_default();
        let enc = match self.omemo.dev.encrypt(&targets, Some(body.as_bytes())) {
            Ok(e) => e,
            Err(e) => {
                return self.emit(Event::Error(tr!(
                    "Wiadomość do {jid} nie została wysłana: {error}",
                    jid = peer,
                    error = i18n::tr(&e.to_string())
                )));
            }
        };
        self.omemo.dirty = true;
        msg.bodies.clear();
        msg.bodies.insert(Lang(String::new()), FALLBACK.to_owned());
        // Adres pliku tylko w zaszyfrowanej treści – bez jawnego `jabber:x:oob`.
        msg.payloads.retain(|p| !p.is("x", NS_OOB));
        msg.payloads.push(encrypted_element(enc));
        msg.payloads.push(
            Element::builder("encryption", NS_EME)
                .attr(
                    tokio_xmpp::minidom::rxml::xml_ncname!("namespace").into(),
                    NS,
                )
                .attr(
                    tokio_xmpp::minidom::rxml::xml_ncname!("name").into(),
                    "OMEMO",
                )
                .build(),
        );
        msg.payloads
            .push(Element::builder("store", NS_HINTS).build());
        if room {
            self.send(msg).await;
            let without: Vec<BareJid> = self
                .omemo_recipients(&peer)
                .unwrap_or_default()
                .into_iter()
                .filter(|p| !targets.iter().any(|(j, _)| j == p.as_str()))
                .collect();
            self.room_omemo_warn(&peer, &without);
        } else {
            self.send_tracked_raw(msg).await;
        }
        self.omemo_flush().await;
    }

    /// Wiadomości do adresu idą zaszyfrowane.
    pub(super) fn omemo_ready_for(&self, jid: &BareJid) -> bool {
        self.omemo.enabled_for(jid)
    }

    /// Wiadomość z treścią do rozmówcy z szyfrowaniem – do kolejki OMEMO. `false` – nie dotyczy
    /// (wysłać zwykle).
    pub(super) async fn omemo_send(&mut self, msg: &Message) -> bool {
        let Some(to) = msg.to.as_ref() else {
            return false;
        };
        let peer = to.to_bare();
        if msg.bodies.is_empty()
            || !self.omemo.enabled_for(&peer)
            || msg.payloads.iter().any(|p| p.is("encrypted", NS))
        {
            return false;
        }
        if self.omemo.queue.len() >= MAX_QUEUE {
            self.emit(Event::Error(tr!(
                "Za dużo wiadomości czeka na klucze OMEMO"
            )));
            return true;
        }
        self.omemo.queue.push_back(Queued {
            peer,
            msg: Some(msg.clone()),
            since: Instant::now(),
        });
        self.omemo_progress().await;
        true
    }

    /// Co okres: wiadomości czekające za długo na klucze – błąd, bez wysłania.
    pub(super) fn omemo_tick(&mut self) {
        let now = Instant::now();
        let mut keep = VecDeque::new();
        while let Some(q) = self.omemo.queue.pop_front() {
            if now.duration_since(q.since) < QUEUE_TIMEOUT {
                keep.push_back(q);
            } else if q.msg.is_some() {
                self.emit(Event::Error(tr!(
                    "Wiadomość do {jid} nie została wysłana: serwer nie podał kluczy OMEMO na czas",
                    jid = q.peer
                )));
            }
        }
        self.omemo.queue = keep;
    }

    /// Zapis stanu i ponowna publikacja pakietu (po zużyciu klucza wstępnego).
    pub(super) async fn omemo_flush(&mut self) {
        if self.online {
            let repair: Vec<_> = self.omemo.repair.drain().collect();
            for (jid, device) in repair {
                self.omemo.asked_bundles.remove(&(jid.clone(), device));
                self.omemo.repairing.insert((jid.clone(), device));
                self.omemo_fetch_bundle(&jid, device).await;
            }
            let answer: Vec<_> = self.omemo.answer.drain().collect();
            for (jid, device) in answer {
                self.omemo_key_transport(jid, device).await;
            }
        }
        if self.omemo.republish && self.online {
            self.omemo_publish_bundle().await;
        }
        if self.omemo.dirty {
            self.omemo.dirty = false;
            self.emit(Event::OmemoState(crate::OmemoBlob(self.omemo.dev.save())));
        }
    }

    /// Wiadomość bez treści (sama wymiana kluczy) do jednego urządzenia – domyka albo odnawia sesję.
    async fn omemo_key_transport(&mut self, jid: BareJid, device: u32) {
        let Ok(enc) = self.omemo.dev.encrypt(&[(jid.to_string(), device)], None) else {
            return;
        };
        self.omemo.dirty = true;
        let mut msg = Message::chat(Jid::from(jid));
        msg.payloads.push(encrypted_element(enc));
        msg.payloads
            .push(Element::builder("store", NS_HINTS).build());
        self.send(msg).await;
    }

    /// Czy wolno odpowiadać adresowi samemu z siebie (jak przy potwierdzeniach doręczenia): obcy
    /// nie dowie się w ten sposób, że konto jest połączone.
    fn omemo_may_answer(&self, jid: &BareJid) -> bool {
        *jid == self.me
            || self.subscribers.contains(jid)
            || self.omemo.peers.contains(jid)
            || self
                .rooms
                .iter()
                .any(|(room, r)| self.omemo.peers.contains(room) && r.extra.has_member(jid))
    }

    /// Nowa lista rozmówców z szyfrowaniem; nowym od razu pobieramy listy urządzeń.
    pub(super) async fn omemo_set_peers(&mut self, list: &[String]) {
        let peers: HashSet<BareJid> = list
            .iter()
            .filter_map(|j| j.trim().parse::<BareJid>().ok())
            .take(MAX_PEERS)
            .collect();
        let new: Vec<BareJid> = peers
            .iter()
            .filter(|p| !self.omemo.peers.contains(*p))
            .cloned()
            .collect();
        self.omemo.peers = peers;
        if self.online {
            for p in new {
                if !self.rooms.contains_key(&p) {
                    self.omemo_fetch_list(&p).await;
                }
            }
        }
    }

    /// Prośba o urządzenia adresu: pobranie listy i kluczy, potem [`Event::OmemoDevices`].
    pub(super) async fn omemo_devices(&mut self, jid: &str) {
        let Ok(peer) = jid.trim().parse::<BareJid>() else {
            return self.emit(Event::Error(tr!("Nieprawidłowy adres")));
        };
        if !self.online {
            return self.omemo_emit_devices(&peer);
        }
        // Świeża lista z serwera.
        let room = self.rooms.contains_key(&peer);
        for j in self.omemo_recipients(&peer).unwrap_or_default() {
            self.omemo.forget_list(&j);
        }
        if peer == self.me {
            self.omemo.forget_list(&peer);
        }
        if self.omemo.queue.len() < MAX_QUEUE {
            self.omemo.queue.push_back(Queued {
                peer: peer.clone(),
                msg: None,
                since: Instant::now(),
            });
        }
        if room {
            self.omemo_progress().await;
        } else {
            self.omemo_fetch_list(&peer).await;
        }
    }

    pub(super) fn omemo_trust(&mut self, jid: &str, device: u32, trust: OmemoTrust) {
        let Ok(peer) = jid.trim().parse::<BareJid>() else {
            return self.emit(Event::Error(tr!("Nieprawidłowy adres")));
        };
        if !self.omemo.dev.set_trust(peer.as_str(), device, trust) {
            return self.emit(Event::Error(tr!("Nieznane urządzenie OMEMO")));
        }
        self.omemo.dirty = true;
        self.omemo_emit_devices(&peer);
    }

    fn omemo_emit_devices(&self, peer: &BareJid) {
        let devices = match self.rooms.get(peer) {
            Some(r) => r
                .extra
                .recipients(&self.me)
                .unwrap_or_default()
                .iter()
                .flat_map(|j| self.omemo_devices_of(j))
                .collect(),
            None => self.omemo_devices_of(peer),
        };
        self.emit(Event::OmemoDevices {
            jid: peer.to_string(),
            devices,
        });
    }

    fn omemo_devices_of(&self, peer: &BareJid) -> Vec<OmemoDevice> {
        let o = &self.omemo;
        let active = o.lists.get(peer).cloned().unwrap_or_default();
        let mine = o.dev.device_id();
        let own = *peer == self.me;
        let mut devices: Vec<OmemoDevice> = o
            .dev
            .devices(peer.as_str())
            .into_iter()
            .map(|d| OmemoDevice {
                owner: peer.to_string(),
                device: d.device,
                fingerprint: d.fingerprint,
                trust: d.trust,
                trusted: d.trusted,
                active: active.contains(&d.device),
                own: false,
            })
            .collect();
        // Urządzenia z listy bez pobranego klucza (np. pakiet niedostępny).
        for d in &active {
            if !devices.iter().any(|x| x.device == *d) && !(own && *d == mine) {
                devices.push(OmemoDevice {
                    owner: peer.to_string(),
                    device: *d,
                    fingerprint: String::new(),
                    trust: OmemoTrust::Undecided,
                    trusted: false,
                    active: true,
                    own: false,
                });
            }
        }
        if own {
            devices.insert(
                0,
                OmemoDevice {
                    owner: peer.to_string(),
                    device: mine,
                    fingerprint: o.dev.fingerprint(),
                    trust: OmemoTrust::Verified,
                    trusted: true,
                    active: active.contains(&mine),
                    own: true,
                },
            );
        }
        devices
    }

    /// Powiadomienie PEP o liście urządzeń; `true` – obsłużone.
    pub(super) async fn omemo_message_in(&mut self, m: &Message) -> bool {
        let Some(event) = m
            .payloads
            .iter()
            .find(|p| p.is("event", super::files::NS_PUBSUB_EVENT))
            .and_then(|p| PubSubEvent::try_from(p.clone()).ok())
        else {
            return false;
        };
        let Payload::Items {
            node, published, ..
        } = event.payload
        else {
            return false;
        };
        if node.0 != NODE_DEVICES {
            return false;
        }
        // PEP przychodzi z adresu bez zasobu.
        let Some(from) = m.from.as_ref().filter(|f| f.resource().is_none()) else {
            return true;
        };
        let devices = published
            .first()
            .map(|i| device_list(i.payload.as_ref()))
            .unwrap_or_default();
        self.omemo.asked_lists.insert(from.to_bare());
        self.omemo_set_list(from.to_bare(), devices).await;
        true
    }

    /// Odszyfrowanie wiadomości z `<encrypted>` od `sender` (własne konto – kopia z innego
    /// urządzenia). Treść trafia do wiadomości; błąd – komunikat w treści. `archive` – z archiwum
    /// serwera (duplikaty i wiadomości nie dla nas są pomijane bez komunikatu).
    pub(super) fn omemo_open(
        &mut self,
        m: &mut Message,
        sender: &BareJid,
        archive: bool,
    ) -> Opened {
        if !m.payloads.iter().any(|p| p.is("encrypted", NS)) {
            return Opened::Plain;
        }
        let Some(enc) = encrypted_of(m) else {
            set_body(m, tr!("🔒 Uszkodzona wiadomość OMEMO"));
            return Opened::Failed;
        };
        // Własna wiadomość z tego urządzenia (archiwum) – nie ma klucza dla siebie samego.
        if *sender == self.me && enc.sid == self.omemo.dev.device_id() {
            return Opened::Drop;
        }
        match self.omemo.dev.decrypt(sender.as_str(), &enc) {
            Ok(d) => {
                self.omemo.dirty = true;
                if d.bundle_changed {
                    self.omemo.republish = true;
                    if self.omemo_may_answer(sender) {
                        self.omemo.answer.insert((sender.clone(), enc.sid));
                    }
                }
                match d.plaintext {
                    Some(p) => {
                        let (text, _) =
                            hejka_core::contact::clean_message(&String::from_utf8_lossy(&p));
                        set_body(m, text);
                        Opened::Decrypted { trusted: d.trusted }
                    }
                    None => Opened::Drop,
                }
            }
            Err(OmemoError::Duplicate) => Opened::Drop,
            Err(OmemoError::NotForUs) if archive || enc.payload.is_none() => Opened::Drop,
            Err(e) => {
                // Zepsuta sesja (np. rozmówca przywrócił kopię): nowa z jego pakietu kluczy – następne
                // wiadomości już się odczytają.
                let who = (sender.clone(), enc.sid);
                if !archive
                    && !matches!(e, OmemoError::NotForUs)
                    && self.omemo_may_answer(sender)
                    && self.omemo.repaired.insert(who.clone())
                {
                    self.omemo.repair.insert(who);
                }
                if enc.payload.is_none() {
                    return Opened::Drop;
                }
                set_body(
                    m,
                    tr!(
                        "🔒 Nie udało się odszyfrować wiadomości OMEMO: {error}",
                        error = i18n::tr(&e.to_string())
                    ),
                );
                Opened::Failed
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_lists_are_cleaned() {
        let el: Element = format!(
            "<list xmlns='{NS}'><device id='5'/><device id='5'/><device id='0'/>\
             <device id='4294967295'/><device id='7'/></list>"
        )
        .parse()
        .unwrap();
        assert_eq!(device_list(Some(&el)), vec![5, 7]);
        assert!(device_list(None).is_empty());
    }

    #[test]
    fn bundle_round_trip_and_validation() {
        let dev = Omemo::generate();
        let b = dev.bundle();
        let el = bundle_element(&b);
        assert_eq!(bundle_of(Some(&el)), Some(b));
        let bad: Element = format!("<bundle xmlns='{NS}'><identityKey>AAAA</identityKey></bundle>")
            .parse()
            .unwrap();
        assert!(bundle_of(Some(&bad)).is_none());
    }

    #[test]
    fn encrypted_element_round_trip() {
        let mut a = Omemo::generate();
        let b = Omemo::generate();
        a.start_session("b@x", b.device_id(), &b.bundle()).unwrap();
        let e = a
            .encrypt(&[("b@x".into(), b.device_id())], Some(b"hej"))
            .unwrap();
        let mut m = Message::chat(None);
        m.payloads.push(encrypted_element(e.clone()));
        assert_eq!(encrypted_of(&m), Some(e));
        // Conversations zapisuje „prekey='true'”, starsze programy „prekey='1'”.
        let el: Element = format!(
            "<encrypted xmlns='{NS}'><header sid='3'><key rid='4' prekey='1'>AAAA</key>\
             <iv>AAAAAAAAAAAAAAAA</iv></header></encrypted>"
        )
        .parse()
        .unwrap();
        let mut m = Message::chat(None);
        m.payloads.push(el);
        let e = encrypted_of(&m).unwrap();
        assert!(e.keys[0].prekey && e.payload.is_none());
    }
}
