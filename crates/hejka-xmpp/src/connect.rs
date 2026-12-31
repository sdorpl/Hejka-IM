//! Nawiązywanie połączenia i ponawianie z informacją o przyczynie.
//!
//! `StanzaStream` z `tokio-xmpp` przy każdej utracie połączenia woła „łącznik”. Domyślny łącznik
//! ponawia w nieskończoność i tylko zapisuje błąd w logu. Ten zgłasza każdą próbę do sesji
//! ([`Status`]), czeka coraz dłużej (1 s … 60 s), ogranicza czas jednej próby, a po odrzuceniu
//! hasła przestaje próbować – porzucenie kanału `slot` kończy strumień.

use hejka_core::tr;
use std::borrow::Cow;
use std::time::Duration;

use futures::FutureExt;
use futures::future::BoxFuture;
use sasl::common::Credentials;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use tokio::sync::{mpsc, watch};

use tokio_xmpp::connect::{DnsConfig, ServerConnector};
use tokio_xmpp::error::Error as XError;
use tokio_xmpp::jid::{BareJid, FullJid, Jid};
use tokio_xmpp::parsers::ns;
use tokio_xmpp::parsers::sm;
use tokio_xmpp::stanzastream::{Connection, Reconnector, StanzaStream};
use tokio_xmpp::xmlstream::{StreamHeader, Timeouts};

use crate::sasl2_login::{self, Attempt, Store};
use crate::tap::{NetworkState, TapShared};
use crate::transport::{CertInfo, PlainServerConnector, TlsServerConnector};
use crate::{Config, ConfigError, Security, Server};

/// Najdłuższa jedna próba (DNS, TCP, TLS, logowanie).
pub(crate) const ATTEMPT_TIMEOUT: Duration = Duration::from_secs(30);
const FIRST_DELAY: Duration = Duration::from_secs(1);
const MAX_DELAY: Duration = Duration::from_secs(60);
/// Odstęp prób, gdy system zgłasza brak sieci (telefon); powrót sieci przerywa czekanie. Próby nie
/// ustają całkiem – zgłoszenie systemu może się nie zgadzać z prawdą.
const OFFLINE_DELAY: Duration = Duration::from_secs(300);
/// Długość kolejek strumienia (stanzy przychodzące i wychodzące).
const QUEUE_DEPTH: usize = 64;
/// Cisza na łączu, po której `tokio-xmpp` sprawdza połączenie: prośbą o potwierdzenie
/// (Stream Management, XEP-0198) albo pingiem (XEP-0199). Domyślne 5 min biblioteki to za długo
/// – zerwane łącze telefonu wychodziło na jaw po 10 min.
pub(crate) const KEEPALIVE: Duration = Duration::from_secs(90);
/// Czas na odpowiedź na to sprawdzenie; po nim połączenie uznajemy za zerwane i łączymy od nowa.
pub(crate) const KEEPALIVE_ANSWER: Duration = Duration::from_secs(30);

/// Wynik próby połączenia – dla sesji.
#[derive(Debug)]
pub(crate) enum Status {
    Connecting,
    Retrying {
        reason: String,
        retry_in: Duration,
    },
    AuthFailed(String),
    Untrusted(Box<CertInfo>),
    /// Serwer zakończył połączenie, bo inne połączenie konta użyło tego samego zasobu; tekst
    /// serwera z błędu (może być pusty).
    Conflict(String),
    /// Zmienione zapamiętane logowanie (XEP-0484).
    Login(Box<hejka_core::account::SavedLogin>),
}

/// Strumień połączenia i kanał stanu prób.
pub(crate) struct Link {
    pub stream: StanzaStream,
    pub status: mpsc::UnboundedReceiver<Status>,
    /// Podsłuch strumienia: CSI (XEP-0352) i konflikt zasobów.
    pub tap: Arc<TapShared>,
}

/// Instaluje dostawcę kryptografii rustls (ring). Wielokrotne wywołanie jest nieszkodliwe.
/// Jawnie, bo samoczynny wybór w rustls kończy się paniką, gdy w drzewie zależności pojawi się
/// drugi dostawca. `ring` nie ma algorytmów postkwantowych (stąd ostrzeżenie), ale nie wymaga
/// cmake/nasm jak `aws-lc-rs` – ważne przy budowie na Windows i Androida.
#[allow(deprecated)]
pub(crate) fn install_crypto_provider() {
    let _ = tokio_xmpp::rustls::crypto::ring::default_provider().install_default();
}

/// Tworzy strumień stanz z własnym łącznikiem dla danej konfiguracji (po walidacji).
pub(crate) fn stanza_stream(cfg: &Config) -> Result<Link, ConfigError> {
    let bare: BareJid = cfg.jid.parse().map_err(|e: tokio_xmpp::jid::Error| {
        ConfigError(tr!("Nieprawidłowy identyfikator: {error}", error = e))
    })?;
    let full = bare
        .with_resource_str(&cfg.resource)
        .map_err(|e| ConfigError(tr!("Nieprawidłowy zasób: {error}", error = e)))?;
    let keepalive = cfg.network.keepalive.unwrap_or(KEEPALIVE);
    let timeouts = Timeouts {
        read_timeout: keepalive,
        response_timeout: KEEPALIVE_ANSWER.min(keepalive),
    };
    let tap = Arc::new(TapShared::default());
    let (tx, rx) = mpsc::unbounded_channel();
    let store = Arc::new(Store::new(
        &bare,
        cfg.password.clone(),
        cfg.login.clone(),
        tx.clone(),
    ));
    let jid = full;
    let untrusted: Arc<Mutex<Option<CertInfo>>> = Arc::default();
    let tls = |direct: bool| tls_connector(cfg, direct, &untrusted, &tap);
    let stream = match cfg.security {
        Security::StartTls => StanzaStream::new(
            reconnector(
                tls(false),
                jid,
                timeouts,
                store,
                tx,
                untrusted.clone(),
                tap.clone(),
            ),
            QUEUE_DEPTH,
        ),
        Security::DirectTls => StanzaStream::new(
            reconnector(
                tls(true),
                jid,
                timeouts,
                store,
                tx,
                untrusted.clone(),
                tap.clone(),
            ),
            QUEUE_DEPTH,
        ),
        // Tylko serwer na tym komputerze – bez pośrednika; `localhost` jako adres – bez resolvera (na Androidzie może być jeszcze niedostępny).
        Security::PlainLocal => {
            let c = plain_connector(cfg, &tap);
            StanzaStream::new(
                reconnector(c, jid, timeouts, store, tx, untrusted.clone(), tap.clone()),
                QUEUE_DEPTH,
            )
        }
    };
    Ok(Link {
        stream,
        status: rx,
        tap,
    })
}

fn dns_of(cfg: &Config, srv_xmpps: bool) -> DnsConfig {
    let domain = cfg.jid.rsplit('@').next().unwrap_or_default();
    match &cfg.server {
        Server::Auto if srv_xmpps => DnsConfig::srv_xmpps(domain),
        Server::Auto => DnsConfig::srv_default_client(domain),
        Server::Host { host, port } => DnsConfig::no_srv(host, *port),
    }
}

/// Łącznik TLS konfiguracji `cfg` (po walidacji): od razu TLS (`direct`) albo STARTTLS; serwer z DNS bez
/// `direct` – to, co wskażą rekordy SRV obu rodzajów (XEP-0368).
fn tls_connector(
    cfg: &Config,
    direct: bool,
    untrusted: &Arc<Mutex<Option<CertInfo>>>,
    tap: &Arc<TapShared>,
) -> TlsServerConnector {
    let domain = cfg.jid.rsplit('@').next().unwrap_or_default().to_owned();
    let target = match &cfg.server {
        Server::Host { host, port } => (host.clone(), *port),
        Server::Auto => (domain, if direct { 5223 } else { crate::DEFAULT_PORT }),
    };
    TlsServerConnector {
        dns: dns_of(cfg, direct),
        target,
        direct,
        mixed: !direct && cfg.server == Server::Auto,
        proxy: cfg.network.proxy.clone(),
        trusted: Arc::new(
            cfg.network
                .trusted_certs
                .iter()
                .cloned()
                .collect::<HashSet<_>>(),
        ),
        untrusted: untrusted.clone(),
        tap: tap.clone(),
    }
}

/// Łącznik bez szyfrowania (tylko serwer na tym komputerze); `localhost` jako adres – bez
/// resolvera (na Androidzie może być jeszcze niedostępny).
fn plain_connector(cfg: &Config, tap: &Arc<TapShared>) -> PlainServerConnector {
    PlainServerConnector {
        dns: match &cfg.server {
            Server::Host { host, port } if host == "localhost" => {
                DnsConfig::addr(&format!("127.0.0.1:{port}"))
            }
            _ => dns_of(cfg, false),
        },
        tap: tap.clone(),
    }
}

/// Strumień bez logowania (rejestracja konta): elementy jako drzewa XML.
pub(crate) type RawStream = tokio_xmpp::xmlstream::XmlStream<
    Box<dyn tokio_xmpp::connect::AsyncReadAndWrite + Send + 'static>,
    tokio_xmpp::minidom::Element,
>;

async fn open_with<C: ServerConnector>(
    c: C,
    jid: &Jid,
    timeouts: Timeouts,
) -> Result<
    (
        tokio_xmpp::parsers::stream_features::StreamFeatures,
        RawStream,
    ),
    XError,
> {
    let (stream, _) = c.connect(jid, ns::JABBER_CLIENT, timeouts).await?;
    let (features, stream) = stream.recv_features().await?;
    Ok((features, stream.box_stream()))
}

/// Otwiera szyfrowany strumień do serwera konfiguracji `cfg` (po walidacji) bez logowania –
/// do rejestracji nowego konta. Błąd – tekst dla użytkownika.
pub(crate) async fn open_unauthenticated(
    cfg: &Config,
    timeouts: Timeouts,
) -> Result<
    (
        tokio_xmpp::parsers::stream_features::StreamFeatures,
        RawStream,
    ),
    String,
> {
    let jid: Jid = cfg
        .jid
        .parse::<BareJid>()
        .map_err(|e| tr!("Nieprawidłowy serwer: {error}", error = e))?
        .into();
    let untrusted: Arc<Mutex<Option<CertInfo>>> = Arc::default();
    let tap = Arc::new(TapShared::default());
    let attempt = async {
        match cfg.security {
            Security::StartTls => {
                open_with(tls_connector(cfg, false, &untrusted, &tap), &jid, timeouts).await
            }
            Security::DirectTls => {
                open_with(tls_connector(cfg, true, &untrusted, &tap), &jid, timeouts).await
            }
            Security::PlainLocal => open_with(plain_connector(cfg, &tap), &jid, timeouts).await,
        }
    };
    match tokio::time::timeout(ATTEMPT_TIMEOUT, attempt).await {
        Ok(Ok(x)) => Ok(x),
        Ok(Err(e)) => {
            let cert = untrusted.lock().unwrap_or_else(|p| p.into_inner()).take();
            Err(match cert {
                Some(c) => tr!(
                    "Certyfikat serwera nie jest zaufany ({reason}). Odcisk SHA-256: {hash}",
                    reason = c.reason,
                    hash = c.sha256
                ),
                None => tr!(
                    "Nie udało się połączyć z serwerem: {error}",
                    error = describe(&e)
                ),
            })
        }
        Err(_) => Err(tr!("Nie udało się połączyć z serwerem: brak odpowiedzi")),
    }
}

fn reconnector<C: ServerConnector>(
    connector: C,
    jid: FullJid,
    timeouts: Timeouts,
    store: Arc<Store>,
    status: mpsc::UnboundedSender<Status>,
    untrusted: Arc<Mutex<Option<CertInfo>>>,
    tap: Arc<TapShared>,
) -> Reconnector {
    Box::new(move |_location, resume, slot| {
        let (connector, jid, store, status, untrusted) = (
            connector.clone(),
            jid.clone(),
            store.clone(),
            status.clone(),
            untrusted.clone(),
        );
        // Konflikt zasobów: ponowne połączenie wyrzuciłoby tamto połączenie, a ono nas – bez
        // końca. Jak AQQ: konto rozłączone, koniec prób (`slot` porzucony kończy strumień).
        if let Some(text) = tap.take_conflict() {
            let _ = status.send(Status::Conflict(text));
            return;
        }
        let mut network = tap.network();
        tokio::spawn(async move {
            let mut delay = FIRST_DELAY;
            loop {
                // Sprzed próby: sieć, która wróci w jej trakcie, daje następną próbę od razu.
                let back = network.borrow().back;
                if status.send(Status::Connecting).is_err() {
                    return; // sesja zakończona
                }
                let attempt = guarded(login(
                    connector.clone(),
                    jid.clone(),
                    timeouts,
                    store.clone(),
                    resume.clone(),
                ));
                let reason = match tokio::time::timeout(ATTEMPT_TIMEOUT, attempt).await {
                    Err(_) => tr!("Serwer nie odpowiedział w wyznaczonym czasie"),
                    Ok(Err(panic)) => panic,
                    Ok(Ok(Ok(conn))) => {
                        let _ = slot.send(conn);
                        return;
                    }
                    Ok(Ok(Err(XError::Auth(e)))) => {
                        let _ = status.send(Status::AuthFailed(describe_auth(&e)));
                        return; // `slot` porzucony – strumień się kończy
                    }
                    Ok(Ok(Err(e))) => {
                        let cert = untrusted.lock().unwrap_or_else(|p| p.into_inner()).take();
                        if let Some(info) = cert {
                            let _ = status.send(Status::Untrusted(Box::new(info)));
                            return; // decyzja użytkownika – bez ponawiania
                        }
                        with_dns_hint(describe(&e), crate::dns::mode())
                    }
                };
                if slot.is_closed() {
                    return; // strumień zamknięty w czasie próby
                }
                let retry_in = if network.borrow().offline {
                    OFFLINE_DELAY
                } else {
                    delay
                };
                if status.send(Status::Retrying { reason, retry_in }).is_err() {
                    return;
                }
                delay = if network_returned(&mut network, back, retry_in).await {
                    FIRST_DELAY
                } else {
                    (delay * 2).min(MAX_DELAY)
                };
            }
        });
    })
}

/// Czeka `wait` albo krócej, gdy sieć wróci (licznik inny niż `back`) – wtedy `true`.
async fn network_returned(
    network: &mut watch::Receiver<NetworkState>,
    back: u64,
    wait: Duration,
) -> bool {
    let returned = async { network.wait_for(|n| n.back != back).await.is_ok() };
    tokio::time::timeout(wait, returned).await.unwrap_or(false)
}

/// Próba połączenia odporna na panikę w bibliotekach (DNS, TLS): panika staje się przyczyną
/// ponowienia zamiast końca zadania – porzucony `slot` zabiłby cały strumień `tokio-xmpp`
/// („Backend was unable to handle reconnect request”) bez słowa dla użytkownika.
async fn guarded<T>(attempt: BoxFuture<'static, T>) -> Result<T, String> {
    std::panic::AssertUnwindSafe(attempt)
        .catch_unwind()
        .await
        .map_err(|panic| {
            let what = panic
                .downcast_ref::<&str>()
                .map(|s| (*s).to_owned())
                .or_else(|| panic.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| tr!("nieznany"));
            tr!("Błąd wewnętrzny połączenia: {error}", error = what)
        })
}

/// Połączenie, TLS i logowanie: SASL2 (zob. [`sasl2_login`]), gdy serwer je ma, inaczej zwykły SASL
/// bez wiązania zasobu (robi je `StanzaStream`).
fn login<C: ServerConnector>(
    connector: C,
    jid: FullJid,
    timeouts: Timeouts,
    store: Arc<Store>,
    resume: Option<sm::Resume>,
) -> BoxFuture<'static, Result<Connection, XError>> {
    Box::pin(async move {
        let full = jid;
        let jid = Jid::from(full.clone());
        let username = jid
            .node()
            .map(|n| n.as_str().to_owned())
            .unwrap_or_default();
        let (stream, binding) = connector.connect(&jid, ns::JABBER_CLIENT, timeouts).await?;
        let (features, mut stream) = stream.recv_features().await?;
        let have_exporter = matches!(binding, sasl::common::ChannelBinding::TlsExporter(_));
        if !store.take_classic() && sasl2_login::usable(&features, have_exporter) {
            let attempt = Attempt {
                jid: &full,
                cb: binding,
                resume: resume.as_ref(),
                store: &store,
            };
            let (features, established) =
                sasl2_login::authenticate(&mut stream, &features, attempt).await?;
            return Ok(Connection {
                stream: stream.box_stream(),
                features,
                identity: jid,
                established,
            });
        }
        let stream = crate::sasl_login::authenticate(
            stream,
            &features.sasl_mechanisms,
            features.sasl_cb.as_ref(),
            Credentials::default()
                .with_username(username)
                .with_password(store.password()),
            binding,
        )
        .await?;
        let header = StreamHeader {
            to: Some(Cow::Owned(jid.domain().as_str().to_owned())),
            from: None,
            id: None,
        };
        let stream = stream.send_header(header).await?;
        let (features, stream) = stream.recv_features().await?;
        Ok(Connection {
            stream: stream.box_stream(),
            features,
            identity: jid,
            established: None,
        })
    })
}

fn describe_auth(e: &tokio_xmpp::error::AuthError) -> String {
    use tokio_xmpp::error::AuthError;
    match e {
        AuthError::Fail(_) => tr!("Nieprawidłowy identyfikator lub hasło"),
        AuthError::NoMechanism => tr!("Serwer nie oferuje obsługiwanej metody logowania"),
        other => tr!("Logowanie nie powiodło się: {error}", error = other),
    }
}

/// Przy drodze zapasowej DNS (bez SRV) przyczyna mówi, skąd wziął się adres i co można zrobić.
fn with_dns_hint(reason: String, mode: crate::dns::Mode) -> String {
    if mode == crate::dns::Mode::System || reason.contains("SRV") {
        return reason;
    }
    tr!(
        "{reason} (DNS systemu niedostępny – połączenie bez rekordów SRV; \
         adres serwera można podać w ustawieniach konta)",
        reason = reason
    )
}

fn describe(e: &XError) -> String {
    match e {
        XError::Io(io) => match io.kind() {
            std::io::ErrorKind::ConnectionRefused => tr!("Serwer odrzucił połączenie"),
            std::io::ErrorKind::TimedOut => tr!("Serwer nie odpowiada"),
            _ => tr!("Błąd połączenia: {error}", error = io),
        },
        XError::Disconnected => tr!("Serwer zamknął połączenie"),
        other => tr!("Błąd połączenia: {error}", error = other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_reason_says_srv_was_skipped() {
        use crate::dns::Mode;
        let r = with_dns_hint("Serwer odrzucił połączenie".into(), Mode::Fallback);
        assert!(r.starts_with("Serwer odrzucił połączenie (DNS"), "{r}");
        assert_eq!(with_dns_hint("x".into(), Mode::System), "x");
        let srv = "nie znaleziono adresu a.b (bez odczytu SRV)".to_owned();
        assert_eq!(with_dns_hint(srv.clone(), Mode::Fallback), srv);
    }

    #[tokio::test]
    async fn panic_in_attempt_becomes_retry_reason() {
        let ok: BoxFuture<'static, u8> = Box::pin(async { 7 });
        assert_eq!(guarded(ok).await, Ok(7));
        let boom: BoxFuture<'static, u8> =
            Box::pin(async { panic!("android context was not initialized") });
        let reason = guarded(boom).await.unwrap_err();
        assert!(
            reason.contains("android context was not initialized"),
            "{reason}"
        );
        let owned: BoxFuture<'static, u8> = Box::pin(async { panic!("{}", String::from("x")) });
        assert!(guarded(owned).await.unwrap_err().ends_with(": x"));
    }
}
