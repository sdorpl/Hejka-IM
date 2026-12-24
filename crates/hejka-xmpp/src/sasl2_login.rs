//! Szybkie logowanie: SASL2 (XEP-0388) z wiązaniem zasobu (Bind 2, XEP-0386), wznowieniem sesji
//! (XEP-0198 §9) i tokenem zamiast hasła (FAST, XEP-0484) w jednej wymianie.
//!
//! Zwykłe logowanie to restart strumienia i osobne zapytania o zasób i Stream Management – kilka
//! przebiegów w obie strony. Tu wszystko idzie razem z `<authenticate/>`; z tokenem wystarcza jeden
//! przebieg. Czego serwer nie ogłasza, tego nie prosimy – resztę robi `StanzaStream` po staremu.

use std::collections::BTreeSet;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use futures::{SinkExt, StreamExt};
use hejka_core::account::{SavedLogin, Secret};
use hejka_core::tr;
use sasl::common::{ChannelBinding, Credentials};
use tokio::io::{AsyncBufRead, AsyncWrite};
use tokio::sync::mpsc;
use tokio_xmpp::error::{AuthError, Error as XError};
use tokio_xmpp::jid::{BareJid, FullJid};
use tokio_xmpp::minidom::Element;
use tokio_xmpp::parsers::sasl::DefinedCondition;
use tokio_xmpp::parsers::sasl2::{Authenticate, Authentication, Response, Success, UserAgent};
use tokio_xmpp::parsers::stream_features::StreamFeatures;
use tokio_xmpp::parsers::{bind2, fast, ns, sm};
use tokio_xmpp::stanzastream::Established;
use tokio_xmpp::xmlstream::{ReadError, XmppStream, XmppStreamElement};

use crate::connect::Status;
use crate::sasl_login::{choose, mechanism};

/// Mechanizm tokenu z wiązaniem kanału `tls-exporter` i bez wiązania.
const HT_EXPR: &str = "HT-SHA-256-EXPR";
const HT_NONE: &str = "HT-SHA-256-NONE";

/// Zapamiętane logowanie wspólne dla kolejnych połączeń konta; zmiany zgłasza sesji.
pub(crate) struct Store {
    password: Secret,
    saved: Mutex<SavedLogin>,
    status: mpsc::UnboundedSender<Status>,
    /// Poprzednia próba SASL2 skończyła się błędem innym niż odmowa – następna zwykłym SASL.
    classic_next: AtomicBool,
    /// Nowy identyfikator programu, jeszcze niezapisany.
    fresh: AtomicBool,
}

impl Store {
    /// Zapis spoza granic albo innego konta zastępuje nowy, bez tokenu.
    pub fn new(
        jid: &BareJid,
        password: Secret,
        saved: Option<SavedLogin>,
        status: mpsc::UnboundedSender<Status>,
    ) -> Self {
        let jid = jid.to_string();
        let saved = saved
            .filter(|s| s.is_valid() && s.jid.eq_ignore_ascii_case(&jid))
            .filter(|s| uuid::Uuid::parse_str(&s.client_id).is_ok());
        let fresh = saved.is_none();
        let saved = saved.unwrap_or_else(|| SavedLogin {
            jid,
            client_id: random_uuid().to_string(),
            ..Default::default()
        });
        Self {
            password,
            saved: Mutex::new(saved),
            status,
            classic_next: AtomicBool::new(false),
            fresh: AtomicBool::new(fresh),
        }
    }

    pub fn password(&self) -> &str {
        self.password.expose()
    }

    fn get(&self) -> SavedLogin {
        self.saved
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn edit(&self, f: impl FnOnce(&mut SavedLogin)) {
        let mut saved = self.saved.lock().unwrap_or_else(PoisonError::into_inner);
        let old = saved.clone();
        f(&mut saved);
        if *saved != old {
            let _ = self.status.send(Status::Login(Box::new(saved.clone())));
        }
    }

    /// Czy ta próba ma pominąć SASL2 (jednorazowo).
    pub fn take_classic(&self) -> bool {
        self.classic_next.swap(false, Ordering::Relaxed)
    }
}

fn random_uuid() -> uuid::Uuid {
    use ring::rand::SecureRandom;
    let mut b = [0u8; 16];
    // Błąd generatora systemu praktycznie nie występuje; identyfikator nie jest tajny.
    let _ = ring::rand::SystemRandom::new().fill(&mut b);
    uuid::Builder::from_random_bytes(b).into_uuid()
}

/// Dane jednej próby logowania.
pub(crate) struct Attempt<'a> {
    pub jid: &'a FullJid,
    pub cb: ChannelBinding,
    pub resume: Option<&'a sm::Resume>,
    pub store: &'a Store,
}

/// Czy logować przez SASL2: serwer ma znany mechanizm, nie słabszy niż w zwykłym SASL
/// (SCRAM zamiast PLAIN).
pub(crate) fn usable(features: &StreamFeatures, have_exporter: bool) -> bool {
    let Some(offer) = &features.sasl2 else {
        return false;
    };
    let cb = features.sasl_cb.as_ref();
    match choose(&names(offer), have_exporter, cb) {
        None => false,
        Some(c) if c.name == "PLAIN" => {
            choose(&features.sasl_mechanisms, have_exporter, cb).is_none_or(|c| c.name == "PLAIN")
        }
        Some(_) => true,
    }
}

fn names(offer: &Authentication) -> BTreeSet<String> {
    offer.mechanisms.iter().cloned().collect()
}

/// Co serwer pozwala zrobić razem z logowaniem.
#[derive(Debug, Default, PartialEq, Eq)]
struct Inline {
    bind: bool,
    /// Włączenie Stream Management razem z wiązaniem zasobu.
    bind_sm: bool,
    resume: bool,
    /// Mechanizm tokenu, który umie i serwer, i to połączenie.
    token: Option<&'static str>,
}

impl Inline {
    fn of(offer: &Authentication, have_exporter: bool) -> Self {
        let Some(inline) = &offer.inline else {
            return Self::default();
        };
        let bind = inline.bind2.as_ref();
        let fast = inline
            .payloads
            .iter()
            .find(|e| e.is("fast", ns::FAST))
            .map(|e| {
                e.children()
                    .filter(|c| c.is("mechanism", ns::FAST))
                    .map(Element::text)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let has = |name: &str| fast.iter().any(|m| m == name);
        Self {
            bind: bind.is_some(),
            bind_sm: bind.is_some_and(|b| b.inline_features.iter().any(|f| f == ns::SM)),
            resume: inline.sm.is_some(),
            token: if have_exporter && has(HT_EXPR) {
                Some(HT_EXPR)
            } else if has(HT_NONE) {
                Some(HT_NONE)
            } else {
                None
            },
        }
    }
}

/// Mechanizm HT-SHA-256-* (draft-schmaus-kitten-sasl-ht): skrót tokenu związany z kanałem.
struct Ht {
    key: ring::hmac::Key,
    cb: Vec<u8>,
}

impl Ht {
    fn new(mechanism: &str, token: &Secret, cb: &ChannelBinding) -> Option<Self> {
        let cb = match (mechanism, cb) {
            (HT_EXPR, ChannelBinding::TlsExporter(data)) => data.clone(),
            (HT_NONE, _) => Vec::new(),
            _ => return None,
        };
        let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, token.expose().as_bytes());
        Some(Self { key, cb })
    }

    fn data(&self, role: &str) -> Vec<u8> {
        [role.as_bytes(), &self.cb].concat()
    }

    fn initial(&self, user: &str) -> Vec<u8> {
        let hash = ring::hmac::sign(&self.key, &self.data("Initiator"));
        [user.as_bytes(), b"\0", hash.as_ref()].concat()
    }

    /// Odpowiedź serwera – dowód, że zna token.
    fn verify(&self, answer: &[u8]) -> bool {
        ring::hmac::verify(&self.key, &self.data("Responder"), answer).is_ok()
    }
}

fn invalid(text: String) -> XError {
    io::Error::new(io::ErrorKind::InvalidData, text).into()
}

async fn next<S: AsyncBufRead + AsyncWrite + Unpin>(
    stream: &mut XmppStream<S>,
) -> Result<XmppStreamElement, XError> {
    loop {
        return match stream
            .next()
            .await
            .map(|v| v.and_then(|v| v.into_read_error()))
        {
            Some(Ok(el)) => Ok(el),
            Some(Err(ReadError::SoftTimeout)) => continue,
            Some(Err(ReadError::HardError(e))) => Err(e.into()),
            Some(Err(ReadError::ParseError(e))) => {
                Err(io::Error::new(io::ErrorKind::InvalidData, e).into())
            }
            Some(Err(ReadError::StreamFooterReceived)) | None => Err(XError::Disconnected),
        };
    }
}

/// Nazwa elementu do komunikatu – bez treści (mogą w niej być dane logowania).
fn unexpected(what: &str) -> XError {
    invalid(tr!(
        "nieoczekiwany element w czasie logowania: {element}",
        element = what
    ))
}

/// Logowanie na strumieniu po otrzymaniu cech (zob. [`usable`]). Zwraca cechy po zalogowaniu
/// i to, co serwer już ustalił (`None` – zasób wiąże `StanzaStream`).
pub(crate) async fn authenticate<S: AsyncBufRead + AsyncWrite + Unpin>(
    stream: &mut XmppStream<S>,
    features: &StreamFeatures,
    attempt: Attempt<'_>,
) -> Result<(StreamFeatures, Option<Established>), XError> {
    // Zerwanie, przekroczony czas albo błąd protokołu w środku – następna próba po staremu.
    let store = attempt.store;
    store.classic_next.store(true, Ordering::Relaxed);
    let result = exchange(stream, features, attempt).await;
    if matches!(result, Ok(_) | Err(XError::Auth(_))) {
        store.classic_next.store(false, Ordering::Relaxed);
    }
    result
}

async fn exchange<S: AsyncBufRead + AsyncWrite + Unpin>(
    stream: &mut XmppStream<S>,
    features: &StreamFeatures,
    a: Attempt<'_>,
) -> Result<(StreamFeatures, Option<Established>), XError> {
    let offer = features.sasl2.as_ref().ok_or(AuthError::NoMechanism)?;
    let have_exporter = matches!(a.cb, ChannelBinding::TlsExporter(_));
    let inline = Inline::of(offer, have_exporter);
    let user = a.jid.node().map(|n| n.as_str()).unwrap_or_default();
    let saved = a.store.get();
    let user_agent = UserAgent {
        id: uuid::Uuid::parse_str(&saved.client_id).map_err(|e| invalid(e.to_string()))?,
        software: Some("Hejka IM".to_owned()),
        device: None,
    };
    let session = session_payloads(&inline, a.jid, a.resume);

    // Najpierw token; odrzucony – hasło w tym samym strumieniu.
    let now = chrono::Utc::now().timestamp();
    if let Some(name) = inline.token
        && let Some((mechanism, token)) = saved.token(now)
        && mechanism == name
        && let Some(ht) = Ht::new(name, token, &a.cb)
    {
        let mut payloads = session.clone();
        // Bez `count` – potrzebny tylko przy TLS 0-RTT, którego nie używamy.
        payloads.push(Element::builder("fast", ns::FAST).build());
        stream
            .send(&XmppStreamElement::Sasl2Authenticate(Authenticate {
                mechanism: name.to_owned(),
                initial_response: Some(ht.initial(user)),
                user_agent: user_agent.clone(),
                payloads,
            }))
            .await?;
        match next(stream).await? {
            XmppStreamElement::Sasl2Success(s) => {
                if !s.additional_data.as_deref().is_some_and(|d| ht.verify(d)) {
                    a.store.edit(SavedLogin::forget_token);
                    return Err(invalid(tr!("serwer nie potwierdził tokenu logowania")));
                }
                return finish(stream, s, &a, name).await;
            }
            XmppStreamElement::Sasl2Failure(_) => a.store.edit(SavedLogin::forget_token),
            _ => return Err(unexpected("sasl2")),
        }
    }

    let choice = choose(&names(offer), have_exporter, features.sasl_cb.as_ref())
        .ok_or(AuthError::NoMechanism)?;
    let creds = Credentials::default()
        .with_username(user)
        .with_password(a.store.password());
    let mut mech = mechanism(&choice, creds, a.cb.clone())?;
    let mut payloads = session;
    if let Some(name) = inline.token {
        payloads.push(
            fast::RequestToken {
                mechanism: name.to_owned(),
            }
            .into(),
        );
    }
    stream
        .send(&XmppStreamElement::Sasl2Authenticate(Authenticate {
            mechanism: mech.name().to_owned(),
            initial_response: Some(mech.initial()),
            user_agent,
            payloads,
        }))
        .await?;
    loop {
        match next(stream).await? {
            XmppStreamElement::Sasl2Challenge(c) => {
                let sasl_data = mech.response(&c.sasl_data).map_err(AuthError::Sasl)?;
                stream
                    .send(&XmppStreamElement::Sasl2Response(Response { sasl_data }))
                    .await?;
            }
            XmppStreamElement::Sasl2Success(s) => {
                // SCRAM: podpis serwera – serwer zna hasło.
                match &s.additional_data {
                    Some(d) => mech.success(d).map_err(AuthError::Sasl)?,
                    None if choice.name == "PLAIN" => {}
                    None => return Err(invalid(tr!("serwer nie potwierdził, że zna hasło"))),
                }
                return finish(stream, s, &a, inline.token.unwrap_or_default()).await;
            }
            XmppStreamElement::Sasl2Failure(f) => {
                let condition = f
                    .payloads
                    .into_iter()
                    .find_map(|e| DefinedCondition::try_from(e).ok())
                    .unwrap_or(DefinedCondition::NotAuthorized);
                return Err(AuthError::Fail(condition).into());
            }
            XmppStreamElement::Sasl2Continue(_) => {
                return Err(invalid(tr!(
                    "serwer wymaga dodatkowego kroku logowania, którego program nie obsługuje"
                )));
            }
            _ => return Err(unexpected("sasl2")),
        }
    }
}

/// Prośby o sesję wysyłane razem z logowaniem.
fn session_payloads(inline: &Inline, jid: &FullJid, resume: Option<&sm::Resume>) -> Vec<Element> {
    let mut out = Vec::new();
    match resume {
        Some(r) if inline.resume => out.push(r.clone().into()),
        // Wznowienie zwykłą drogą – zasobu nie wolno teraz wiązać.
        Some(_) => return out,
        None => {}
    }
    if inline.bind {
        let mut payloads = Vec::new();
        if inline.bind_sm {
            payloads.push(sm::Enable::new().with_resume().into());
        }
        out.push(
            bind2::BindQuery {
                tag: Some(jid.resource().as_str().to_owned()),
                payloads,
            }
            .into(),
        );
    }
    out
}

/// Po sukcesie: token do zapamiętania, wynik sesji i cechy strumienia.
async fn finish<S: AsyncBufRead + AsyncWrite + Unpin>(
    stream: &mut XmppStream<S>,
    success: Success,
    a: &Attempt<'_>,
    mechanism: &str,
) -> Result<(StreamFeatures, Option<Established>), XError> {
    let established = session_result(&success, a.jid, a.resume).map_err(invalid)?;
    if let Some((token, expiry)) = token_of(&success, mechanism) {
        a.store.edit(|s| {
            s.mechanism = mechanism.to_owned();
            s.token = token;
            s.expiry = expiry;
        });
    } else if a.store.fresh.swap(false, Ordering::Relaxed) {
        // Sam identyfikator programu też zapamiętujemy: serwer rozpoznaje po nim to urządzenie.
        let _ = a.store.status.send(Status::Login(Box::new(a.store.get())));
    }
    if matches!(established, Some(Established::Resumed { .. })) {
        // Po wznowieniu cech nie ma (XEP-0198 §9) – od razu strofy.
        return Ok((StreamFeatures::default(), established));
    }
    match next(stream).await? {
        XmppStreamElement::Features(f) => {
            let resumable = a.resume.is_some() && f.stream_management.is_some();
            if established.is_none() && !f.can_bind() && !resumable {
                return Err(invalid(tr!("serwer nie pozwala rozpocząć sesji")));
            }
            Ok((f, established))
        }
        _ => Err(unexpected("features")),
    }
}

/// Co serwer ustalił razem z logowaniem; błąd – odpowiedź sprzeczna z prośbą.
fn session_result(
    success: &Success,
    jid: &FullJid,
    resume: Option<&sm::Resume>,
) -> Result<Option<Established>, String> {
    let find = |name: &str, ns: &str| success.payloads.iter().find(|e| e.is(name, ns));
    let id = &success.authorization_identifier;
    if id.to_bare() != jid.to_bare() {
        return Err(tr!("serwer zalogował inne konto"));
    }
    let h = |e: &Element| e.attr("h").and_then(|h| h.parse::<u32>().ok());
    if let Some(e) = find("resumed", ns::SM) {
        let known = resume.is_some_and(|r| e.attr("previd") == Some(r.previd.0.as_str()));
        return match h(e) {
            Some(h) if known => Ok(Some(Established::Resumed { h })),
            _ => Err(tr!("serwer wznowił nieznaną sesję")),
        };
    }
    let Some(bound) = find("bound", ns::BIND2) else {
        return Ok(None);
    };
    let full = id
        .try_as_full()
        .map_err(|_| tr!("serwer nie podał zasobu sesji"))?;
    Ok(Some(Established::Bound {
        jid: full.clone(),
        enabled: bound
            .children()
            .find(|e| e.is("enabled", ns::SM))
            .and_then(|e| sm::Enabled::try_from(e.clone()).ok()),
        previous_h: find("failed", ns::SM).and_then(h),
    }))
}

/// Token z odpowiedzi serwera i jego ważność; nieprawidłowy – pomijany (zostaje hasło).
fn token_of(success: &Success, mechanism: &str) -> Option<(Secret, i64)> {
    let e = success
        .payloads
        .iter()
        .find(|e| e.is("token", ns::FAST))
        .filter(|_| !mechanism.is_empty())?;
    let token = e
        .attr("token")
        .filter(|t| !t.is_empty() && !t.chars().any(char::is_control))?;
    let expiry = chrono::DateTime::parse_from_rfc3339(e.attr("expiry")?).ok()?;
    Some((Secret::new(token.to_owned()).ok()?, expiry.timestamp()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(xml: &str) -> Authentication {
        Authentication::try_from(
            format!("<authentication xmlns='urn:xmpp:sasl:2'>{xml}</authentication>")
                .parse::<Element>()
                .unwrap(),
        )
        .unwrap()
    }

    fn success(id: &str, xml: &str) -> Success {
        Success::try_from(
            format!(
                "<success xmlns='urn:xmpp:sasl:2'>\
                 <authorization-identifier>{id}</authorization-identifier>{xml}</success>"
            )
            .parse::<Element>()
            .unwrap(),
        )
        .unwrap()
    }

    const FULL: &str = "<mechanism>SCRAM-SHA-256</mechanism><inline>\
        <bind xmlns='urn:xmpp:bind:0'><inline><feature var='urn:xmpp:sm:3'/></inline></bind>\
        <sm xmlns='urn:xmpp:sm:3'/><fast xmlns='urn:xmpp:fast:0'>\
        <mechanism>HT-SHA-256-NONE</mechanism><mechanism>HT-SHA-256-EXPR</mechanism></fast></inline>";

    fn me() -> FullJid {
        "jan@hejka.test/Test".parse().unwrap()
    }

    fn resume() -> sm::Resume {
        sm::Resume {
            h: 3,
            previd: sm::StreamId("s1".into()),
        }
    }

    #[test]
    fn asks_only_for_what_the_server_offers() {
        let all = Inline::of(&offer(FULL), true);
        assert!(all.bind && all.bind_sm && all.resume);
        assert_eq!(all.token, Some(HT_EXPR));
        // TLS 1.2 – bez wiązania kanału.
        assert_eq!(Inline::of(&offer(FULL), false).token, Some(HT_NONE));
        assert_eq!(
            Inline::of(&offer("<mechanism>PLAIN</mechanism>"), true),
            Inline::default()
        );
        let r = resume();
        let names = |i: &Inline, r: Option<&sm::Resume>| {
            session_payloads(i, &me(), r)
                .iter()
                .map(|e| e.name().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&all, None), ["bind"]);
        assert_eq!(names(&all, Some(&r)), ["resume", "bind"]);
        // Bez wznowienia w logowaniu – zasób zostaje niezwiązany, sesję wznawia `StanzaStream`.
        let no_sm = Inline {
            resume: false,
            ..all
        };
        assert!(names(&no_sm, Some(&r)).is_empty());
    }

    #[test]
    fn plain_over_sasl2_does_not_replace_scram() {
        let mut f = StreamFeatures {
            sasl2: Some(offer("<mechanism>PLAIN</mechanism>")),
            ..Default::default()
        };
        assert!(usable(&f, true));
        f.sasl_mechanisms.insert("SCRAM-SHA-1".into());
        assert!(!usable(&f, true));
        f.sasl2 = Some(offer("<mechanism>X-NOWY</mechanism>"));
        assert!(!usable(&f, true));
        f.sasl2 = Some(offer(FULL));
        assert!(usable(&f, true));
        assert!(!usable(&StreamFeatures::default(), true));
    }

    #[test]
    fn token_hash_is_bound_to_the_channel() {
        let token = Secret::new("t0k3n".into()).unwrap();
        let exporter = ChannelBinding::TlsExporter(vec![7; 32]);
        let ht = Ht::new(HT_EXPR, &token, &exporter).unwrap();
        let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, b"t0k3n");
        let sign = |role: &[u8]| {
            let mut m = role.to_vec();
            m.extend([7; 32]);
            ring::hmac::sign(&key, &m).as_ref().to_vec()
        };
        assert_eq!(ht.initial("jan"), [b"jan\0", &*sign(b"Initiator")].concat());
        assert!(ht.verify(&sign(b"Responder")));
        // Odbita wiadomość klienta i obcięta odpowiedź – odrzucone.
        assert!(!ht.verify(&sign(b"Initiator")));
        assert!(!ht.verify(&sign(b"Responder")[..16]));
        assert!(!ht.verify(b""));
        // Token z wiązaniem nie działa bez TLS 1.3.
        assert!(Ht::new(HT_EXPR, &token, &ChannelBinding::None).is_none());
        assert!(Ht::new("HT-SHA-512-NONE", &token, &exporter).is_none());
    }

    #[test]
    fn session_from_success() {
        let r = resume();
        let bound = "<bound xmlns='urn:xmpp:bind:0'><enabled xmlns='urn:xmpp:sm:3' id='s2' resume='true'/></bound>";
        let ok = |id: &str, xml: &str, r| session_result(&success(id, xml), &me(), r);
        match ok("jan@hejka.test/Test/ab", bound, None).unwrap() {
            Some(Established::Bound {
                jid,
                enabled,
                previous_h: None,
            }) => {
                assert_eq!(jid.to_string(), "jan@hejka.test/Test/ab");
                assert_eq!(enabled.unwrap().id.unwrap().0, "s2");
            }
            x => panic!("{x:?}"),
        }
        // Nieudane wznowienie bez atrybutu `h` i z nim.
        for (h, want) in [("", None), (" h='4'", Some(4)), (" h='-1'", None)] {
            let xml = format!("<failed xmlns='urn:xmpp:sm:3'{h}/>{bound}");
            match ok("jan@hejka.test/T", &xml, Some(&r)).unwrap() {
                Some(Established::Bound { previous_h, .. }) => assert_eq!(previous_h, want),
                x => panic!("{x:?}"),
            }
        }
        let resumed = "<resumed xmlns='urn:xmpp:sm:3' h='5' previd='s1'/>";
        assert!(matches!(
            ok("jan@hejka.test/T", resumed, Some(&r)),
            Ok(Some(Established::Resumed { h: 5 }))
        ));
        assert!(ok("jan@hejka.test", "", None).unwrap().is_none());
        // Błędne odpowiedzi.
        assert!(ok("jan@hejka.test/T", resumed, None).is_err());
        assert!(ok("jan@hejka.test/T", &resumed.replace("s1", "s9"), Some(&r)).is_err());
        assert!(ok("jan@hejka.test/T", &resumed.replace("'5'", "'x'"), Some(&r)).is_err());
        assert!(ok("jan@hejka.test", bound, None).is_err());
        assert!(ok("ola@hejka.test/T", bound, None).is_err());
    }

    #[test]
    fn only_valid_tokens_are_kept() {
        let t = |attrs: &str, mech: &str| {
            token_of(
                &success(
                    "jan@hejka.test",
                    &format!("<token xmlns='urn:xmpp:fast:0' {attrs}/>"),
                ),
                mech,
            )
        };
        let (token, expiry) = t("token='abc' expiry='2030-01-01T00:00:00Z'", HT_NONE).unwrap();
        assert_eq!((token.expose(), expiry), ("abc", 1893456000));
        assert!(t("token='abc' expiry='2030-01-01T00:00:00Z'", "").is_none());
        assert!(t("token='' expiry='2030-01-01T00:00:00Z'", HT_NONE).is_none());
        assert!(t("token='abc' expiry='kiedyś'", HT_NONE).is_none());
        assert!(t("token='abc'", HT_NONE).is_none());
        let long = format!("token='{}' expiry='2030-01-01T00:00:00Z'", "x".repeat(2000));
        assert!(t(&long, HT_NONE).is_none());
    }

    #[test]
    fn foreign_or_broken_saved_login_is_replaced() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let jid: BareJid = "jan@hejka.test".parse().unwrap();
        let good = SavedLogin {
            jid: "jan@hejka.test".into(),
            client_id: random_uuid().to_string(),
            mechanism: HT_NONE.into(),
            token: Secret::new("t".into()).unwrap(),
            expiry: 1,
        };
        let get = |s| Store::new(&jid, Secret::default(), Some(s), tx.clone()).get();
        assert_eq!(get(good.clone()), good);
        for bad in [
            SavedLogin {
                jid: "ola@hejka.test".into(),
                ..good.clone()
            },
            SavedLogin {
                client_id: "-".repeat(36),
                ..good.clone()
            },
        ] {
            let s = get(bad);
            assert!(s.token.is_empty() && s.jid == "jan@hejka.test");
            assert!(s.is_valid());
        }
    }
}
