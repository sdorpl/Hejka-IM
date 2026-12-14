//! Rozmowy na Linuksie bez WebRTC w widoku (etap 10): WebKitGTK z Debiana jest zbudowany bez
//! `RTCPeerConnection`, więc dźwięk idzie natywnie przez GStreamer `webrtcbin` (ICE, DTLS-SRTP,
//! Opus; tłumienie echa `webrtcdsp`, gdy jest). Sygnalizacja zostaje ta sama: SDP i kandydaci idą do
//! sesji XMPP (`Command::CallSdp`, `Command::CallCandidate`) – przekład na Jingle robi
//! `hejka-xmpp::sdp`. Okno rozmowy tylko steruje (start, oferta, opis rozmówcy, kandydaci, wyciszenie,
//! głośność) i dostaje stan połączenia.
//!
//! Obraz: na razie tylko dźwięk (rozmowa wideo na Linuksie wysyła i odbiera sam dźwięk; obraz
//! rozmówcy – do `fakesink`). Granice danych: SDP rozmówcy już sprawdzone w rdzeniu (limity, bez
//! znaków sterujących), tu jeszcze rozbiór GStreamera; indeks treści kandydata – z listy `mid` opisu.

use std::sync::{Arc, Mutex};

use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_sdp as gst_sdp;
use gstreamer_webrtc as gst_webrtc;

/// Wynik pracy obiegu dla sesji i okna.
pub enum Out {
    /// Własny opis sesji (oferta albo odpowiedź) – do rozmówcy.
    Sdp(String),
    /// Własny kandydat ICE.
    Candidate { mid: String, line: String },
    /// Stan połączenia ICE (`connected`, `failed`, …).
    State(String),
    /// Błąd obiegu (urządzenie, kodek).
    Error(String),
}

type SinkFn = Arc<dyn Fn(Out) + Send + Sync>;

/// Serwer STUN/TURN dla `webrtcbin`.
pub struct Ice {
    pub kind: String,
    pub host: String,
    pub port: Option<u16>,
    /// `udp` albo `tcp` (TURN).
    pub transport: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
}

/// Adres serwera w URL: adres IPv6 w nawiasach, z portem, gdy podany.
fn host_port(s: &Ice) -> String {
    let host = if s.host.contains(':') && !s.host.starts_with('[') {
        format!("[{}]", s.host)
    } else {
        s.host.clone()
    };
    match s.port {
        Some(p) => format!("{host}:{p}"),
        None => host,
    }
}

/// Serwer STUN dla `webrtcbin` (przyjmuje jeden): pierwszy z nazwą albo adresem IPv4 – IPv6 działa
/// tylko w części sieci.
fn stun_url(servers: &[Ice]) -> Option<String> {
    let stun = servers.iter().filter(|s| s.kind == "stun");
    let best = stun
        .clone()
        .find(|s| !s.host.contains(':'))
        .or_else(|| stun.clone().next())?;
    Some(format!("stun://{}", host_port(best)))
}

/// Serwery TURN dla `webrtcbin` (`turn[s]://użytkownik:hasło@adres:port?transport=…`).
fn turn_urls(servers: &[Ice]) -> Vec<String> {
    servers
        .iter()
        .filter(|s| s.kind == "turn" || s.kind == "turns")
        .map(|s| {
            let auth = match (&s.username, &s.password) {
                (Some(u), Some(p)) => format!("{}:{}@", enc(u), enc(p)),
                _ => String::new(),
            };
            let transport = match s.transport.as_deref() {
                Some(t @ ("udp" | "tcp")) => format!("?transport={t}"),
                _ => String::new(),
            };
            format!("{}://{auth}{}{transport}", s.kind, host_port(s))
        })
        .collect()
}

pub struct Native {
    pipeline: gst::Pipeline,
    webrtc: gst::Element,
    sink: SinkFn,
    local_mids: Arc<Mutex<Vec<String>>>,
    remote_mids: Arc<Mutex<Vec<String>>>,
    /// Bufory dźwięku rozmówcy po zdekodowaniu (czy dźwięk dochodzi).
    received: Arc<std::sync::atomic::AtomicU64>,
}

/// `mid` treści w kolejności linii `m=` opisu.
fn mids(sdp: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_media = false;
    for l in sdp.lines() {
        let l = l.trim_end_matches('\r');
        if l.starts_with("m=") {
            in_media = true;
            out.push(String::new());
        } else if in_media
            && let Some(m) = l.strip_prefix("a=mid:")
            && let Some(last) = out.last_mut()
        {
            *last = m.to_owned();
        }
    }
    for (i, m) in out.iter_mut().enumerate() {
        if m.is_empty() {
            *m = i.to_string();
        }
    }
    out
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// Testy okna (osobny katalog danych i `HEJKA_TEST_CALL_AUDIO`): ton zamiast mikrofonu, bez głośnika.
fn test_audio() -> bool {
    std::env::var_os("HEJKA_TEST_CALL_AUDIO").is_some()
        && std::env::var_os(crate::DATA_DIR_ENV).is_some()
}

/// Wysyłanie: mikrofon (z tłumieniem echa, gdy `echo`) → Opus → RTP.
fn send_bin(echo: bool) -> Result<gst::Bin, String> {
    let tail = "audioconvert ! audioresample ! volume name=mic ! audioconvert ! opusenc ! \
                rtpopuspay pt=111 ! capsfilter caps=\"application/x-rtp,media=audio,encoding-name=OPUS,payload=111\"";
    let src = if test_audio() {
        "audiotestsrc is-live=true wave=sine freq=440"
    } else {
        "autoaudiosrc"
    };
    let desc = if echo {
        format!("{src} ! audioconvert ! audioresample ! webrtcdsp probe=hkprobe ! {tail}")
    } else {
        format!("{src} ! {tail}")
    };
    gst::parse::bin_from_description(&desc, true)
        .map_err(|e| format!("Nie wykryto mikrofonu albo kodeka Opus ({e})"))
}

/// Odtwarzanie: mikser strumieni rozmówcy → głośność → sonda echa → głośnik. Składane od startu
/// (`webrtcdsp` wymaga sondy już przy uruchomieniu).
fn play_bin(echo: bool) -> Result<gst::Bin, String> {
    let sink = if test_audio() {
        "fakesink sync=false"
    } else {
        "autoaudiosink"
    };
    let probe = if echo {
        "webrtcechoprobe name=hkprobe ! audioconvert ! "
    } else {
        ""
    };
    let desc = format!(
        "audiomixer name=hkmix ! audioconvert ! audioresample ! volume name=speaker ! {probe}{sink}"
    );
    gst::parse::bin_from_description(&desc, false)
        .map_err(|e| format!("Brak urządzenia dźwięku ({e})"))
}

/// Tłumienie echa dostępne (`webrtcdsp`, `webrtcechoprobe`).
fn echo_available() -> bool {
    gst::ElementFactory::find("webrtcdsp").is_some()
        && gst::ElementFactory::find("webrtcechoprobe").is_some()
}

impl Native {
    /// Obieg z mikrofonem; serwery STUN/TURN z serwera konta.
    pub fn start(servers: &[Ice], sink: SinkFn) -> Result<Self, String> {
        gst::init().map_err(|e| format!("GStreamer niedostępny: {e}"))?;
        let pipeline = gst::Pipeline::new();
        let webrtc = gst::ElementFactory::make("webrtcbin")
            .name("webrtc")
            .build()
            .map_err(|_| "Brak elementu webrtcbin (GStreamer, pakiet plugins-bad)".to_owned())?;
        webrtc.set_property_from_str("bundle-policy", "max-bundle");
        if let Some(url) = stun_url(servers) {
            webrtc.set_property("stun-server", url);
        }
        for url in turn_urls(servers) {
            let _ = webrtc.emit_by_name::<bool>("add-turn-server", &[&url]);
        }
        let echo = echo_available();
        let play = play_bin(echo)?;
        let src = send_bin(echo)?;
        pipeline
            .add_many([src.upcast_ref::<gst::Element>(), play.upcast_ref(), &webrtc])
            .map_err(|e| e.to_string())?;
        src.link(&webrtc).map_err(|e| e.to_string())?;

        let local_mids = Arc::new(Mutex::new(Vec::new()));
        let received = Arc::new(std::sync::atomic::AtomicU64::new(0));
        {
            let sink = sink.clone();
            let mids = local_mids.clone();
            webrtc.connect("on-ice-candidate", false, move |vals| {
                let mline = vals[1].get::<u32>().unwrap_or(0) as usize;
                let line = vals[2].get::<String>().unwrap_or_default();
                let mid = mids
                    .lock()
                    .ok()
                    .and_then(|m| m.get(mline).cloned())
                    .unwrap_or_else(|| mline.to_string());
                sink(Out::Candidate { mid, line });
                None
            });
        }
        {
            let sink = sink.clone();
            webrtc.connect_notify(Some("ice-connection-state"), move |w, _| {
                let st = w.property::<gst_webrtc::WebRTCICEConnectionState>("ice-connection-state");
                let s = match st {
                    gst_webrtc::WebRTCICEConnectionState::Connected
                    | gst_webrtc::WebRTCICEConnectionState::Completed => "connected",
                    gst_webrtc::WebRTCICEConnectionState::Failed => "failed",
                    gst_webrtc::WebRTCICEConnectionState::Disconnected => "disconnected",
                    gst_webrtc::WebRTCICEConnectionState::Checking => "checking",
                    _ => "new",
                };
                sink(Out::State(s.into()));
            });
        }
        {
            // Strumienie rozmówcy: dźwięk do głośnika, reszta (obraz) do `fakesink`.
            let pipe = pipeline.downgrade();
            let sink = sink.clone();
            let received = received.clone();
            webrtc.connect_pad_added(move |_, pad| {
                if pad.direction() != gst::PadDirection::Src {
                    return;
                }
                let Some(pipe) = pipe.upgrade() else { return };
                let Ok(decode) = gst::ElementFactory::make("decodebin").build() else {
                    return;
                };
                let pipe2 = pipe.downgrade();
                let sink2 = sink.clone();
                let received = received.clone();
                decode.connect_pad_added(move |_, dpad| {
                    let Some(pipe) = pipe2.upgrade() else { return };
                    let audio = dpad
                        .current_caps()
                        .and_then(|c| c.structure(0).map(|s| s.name().starts_with("audio/")))
                        .unwrap_or(false);
                    // Dźwięk – do miksera odtwarzania, reszta (obraz) – do `fakesink`.
                    let out: Result<(gst::Element, Option<gst::Pad>), String> = if audio {
                        gst::parse::bin_from_description("audioconvert ! audioresample", true)
                            .map_err(|e| e.to_string())
                            .and_then(|conv| {
                                let mix = pipe
                                    .by_name("hkmix")
                                    .ok_or_else(|| "brak miksera".to_owned())?;
                                let mixpad = mix
                                    .request_pad_simple("sink_%u")
                                    .ok_or_else(|| "brak wejścia miksera".to_owned())?;
                                Ok((conv.upcast(), Some(mixpad)))
                            })
                    } else {
                        gst::ElementFactory::make("fakesink")
                            .build()
                            .map(|e| (e, None))
                            .map_err(|e| e.to_string())
                    };
                    if audio {
                        let received = received.clone();
                        dpad.add_probe(gst::PadProbeType::BUFFER, move |_, _| {
                            received.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            gst::PadProbeReturn::Ok
                        });
                    }
                    match out {
                        Ok((el, mixpad)) => {
                            let _ = pipe.add(&el);
                            if let (Some(mp), Some(src)) = (mixpad, el.static_pad("src")) {
                                let _ = src.link(&mp);
                            }
                            let _ = el.sync_state_with_parent();
                            if let Some(sinkpad) = el.static_pad("sink") {
                                let _ = dpad.link(&sinkpad);
                            }
                        }
                        Err(e) => sink2(Out::Error(e)),
                    }
                });
                let _ = pipe.add(&decode);
                let _ = decode.sync_state_with_parent();
                if let Some(sinkpad) = decode.static_pad("sink") {
                    let _ = pad.link(&sinkpad);
                }
            });
        }
        pipeline
            .set_state(gst::State::Playing)
            .map_err(|_| "Nie udało się uruchomić mikrofonu".to_owned())?;
        Ok(Self {
            pipeline,
            webrtc,
            sink,
            local_mids,
            remote_mids: Arc::new(Mutex::new(Vec::new())),
            received,
        })
    }

    fn describe(&self, kind: &'static str) {
        let webrtc = self.webrtc.clone();
        let sink = self.sink.clone();
        let mids = self.local_mids.clone();
        let promise = gst::Promise::with_change_func(move |reply| {
            let desc = reply
                .ok()
                .flatten()
                .and_then(|r| r.value(kind).ok())
                .and_then(|v| v.get::<gst_webrtc::WebRTCSessionDescription>().ok());
            let Some(desc) = desc else {
                sink(Out::Error("Nie udało się przygotować opisu rozmowy".into()));
                return;
            };
            webrtc.emit_by_name::<()>("set-local-description", &[&desc, &None::<gst::Promise>]);
            match desc.sdp().as_text() {
                Ok(text) => {
                    if let Ok(mut m) = mids.lock() {
                        *m = self::mids(&text);
                    }
                    sink(Out::Sdp(text));
                }
                Err(e) => sink(Out::Error(e.to_string())),
            }
        });
        let signal = if kind == "offer" {
            "create-offer"
        } else {
            "create-answer"
        };
        self.webrtc
            .emit_by_name::<()>(signal, &[&None::<gst::Structure>, &promise]);
    }

    /// Liczba odebranych (zdekodowanych) buforów dźwięku rozmówcy.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn received_audio(&self) -> u64 {
        self.received.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Oferta (rozmowa wychodząca, po odebraniu przez rozmówcę).
    pub fn offer(&self) {
        self.describe("offer");
    }

    /// Opis rozmówcy; na ofertę – odpowiedź.
    pub fn remote(&self, sdp: &str, offer: bool) -> Result<(), String> {
        let msg = gst_sdp::SDPMessage::parse_buffer(sdp.as_bytes())
            .map_err(|_| "Nieprawidłowy opis rozmowy rozmówcy".to_owned())?;
        if let Ok(mut m) = self.remote_mids.lock() {
            *m = mids(sdp);
        }
        let ty = if offer {
            gst_webrtc::WebRTCSDPType::Offer
        } else {
            gst_webrtc::WebRTCSDPType::Answer
        };
        let desc = gst_webrtc::WebRTCSessionDescription::new(ty, msg);
        if offer {
            let me = (
                self.webrtc.clone(),
                self.sink.clone(),
                self.local_mids.clone(),
            );
            let promise = gst::Promise::with_change_func(move |_| {
                Native::answer_only(me.0, me.1, me.2);
            });
            self.webrtc
                .emit_by_name::<()>("set-remote-description", &[&desc, &promise]);
        } else {
            self.webrtc
                .emit_by_name::<()>("set-remote-description", &[&desc, &None::<gst::Promise>]);
        }
        Ok(())
    }

    /// Odpowiedź po ustawieniu oferty rozmówcy (wołane z wątku GStreamera).
    fn answer_only(webrtc: gst::Element, sink: SinkFn, mids: Arc<Mutex<Vec<String>>>) {
        let w = webrtc.clone();
        let promise = gst::Promise::with_change_func(move |reply| {
            let desc = reply
                .ok()
                .flatten()
                .and_then(|r| r.value("answer").ok())
                .and_then(|v| v.get::<gst_webrtc::WebRTCSessionDescription>().ok());
            let Some(desc) = desc else {
                sink(Out::Error("Nie udało się przygotować odpowiedzi".into()));
                return;
            };
            w.emit_by_name::<()>("set-local-description", &[&desc, &None::<gst::Promise>]);
            match desc.sdp().as_text() {
                Ok(text) => {
                    if let Ok(mut m) = mids.lock() {
                        *m = self::mids(&text);
                    }
                    sink(Out::Sdp(text));
                }
                Err(e) => sink(Out::Error(e.to_string())),
            }
        });
        webrtc.emit_by_name::<()>("create-answer", &[&None::<gst::Structure>, &promise]);
    }

    /// Kandydat rozmówcy.
    pub fn candidate(&self, mid: &str, line: &str) {
        let index = self
            .remote_mids
            .lock()
            .ok()
            .and_then(|m| m.iter().position(|x| x == mid))
            .unwrap_or(0) as u32;
        let line = line.strip_prefix("a=").unwrap_or(line);
        self.webrtc
            .emit_by_name::<()>("add-ice-candidate", &[&index, &line]);
    }

    fn volume(&self, name: &str) -> Vec<gst::Element> {
        self.pipeline
            .iterate_recurse()
            .into_iter()
            .flatten()
            .filter(|e| e.name() == name)
            .collect()
    }

    /// Wyciszenie mikrofonu.
    pub fn mute(&self, on: bool) {
        for v in self.volume("mic") {
            v.set_property("mute", on);
        }
    }

    /// Głośność rozmówcy (0–1).
    pub fn set_volume(&self, v: f64) {
        for e in self.volume("speaker") {
            e.set_property("volume", v.clamp(0.0, 1.0));
        }
    }
}

impl Drop for Native {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mids_follow_media_order() {
        let sdp =
            "v=0\r\nm=audio 9 X 111\r\na=mid:a0\r\nm=video 9 X 96\r\nm=audio 9 X 0\r\na=mid:x\r\n";
        assert_eq!(mids(sdp), vec!["a0", "1", "x"]);
    }

    /// Dwa obiegi w jednym procesie (ton zamiast mikrofonu): oferta, odpowiedź i kandydaci prosto
    /// między nimi – oba dochodzą do „connected”.
    #[test]
    fn two_native_peers_connect() {
        use std::sync::mpsc;
        // SAFETY: test jednowątkowy do chwili startu GStreamera; zmienne czyta tylko `test_audio`.
        unsafe {
            std::env::set_var("HEJKA_TEST_CALL_AUDIO", "1");
            std::env::set_var(crate::DATA_DIR_ENV, std::env::temp_dir());
        }
        let (atx, arx) = mpsc::channel::<(char, Out)>();
        let btx = atx.clone();
        let a = Native::start(
            &[],
            Arc::new(move |o| {
                let _ = atx.send(('a', o));
            }),
        )
        .expect("obieg A");
        let b = Native::start(
            &[],
            Arc::new(move |o| {
                let _ = btx.send(('b', o));
            }),
        )
        .expect("obieg B");
        a.offer();
        let (mut a_ok, mut b_ok) = (false, false);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while !(a_ok && b_ok) {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            let (who, out) = arx.recv_timeout(left).expect("obiegi się nie połączyły");
            let other = if who == 'a' { &b } else { &a };
            match out {
                // Jak przez XMPP: SDP → treść Jingle → SDP (rdzeń, `hejka-xmpp::sdp`).
                Out::Sdp(sdp) => {
                    use hejka_xmpp::sdp::{Role, jingle_to_sdp, sdp_to_jingle};
                    let role = if who == 'a' {
                        Role::Initiator
                    } else {
                        Role::Responder
                    };
                    let (contents, group) = sdp_to_jingle(&sdp, role).expect("SDP → Jingle");
                    let j = tokio_xmpp_el(contents, group);
                    let back = jingle_to_sdp(&j, role).expect("Jingle → SDP");
                    other.remote(&back, who == 'a').unwrap()
                }
                Out::Candidate { mid, line } => {
                    let el = hejka_xmpp::sdp::candidate_to_jingle(&line, "c")
                        .expect("kandydat → Jingle");
                    let back = hejka_xmpp::sdp::candidate_to_sdp(&el).expect("Jingle → kandydat");
                    other.candidate(&mid, &back)
                }
                Out::State(s) if s == "connected" => {
                    if who == 'a' {
                        a_ok = true;
                    } else {
                        b_ok = true;
                    }
                }
                Out::Error(e) => panic!("{who}: {e}"),
                Out::State(_) => {}
            }
        }
        // Dźwięk (ton) dochodzi w obie strony.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while (a.received_audio() == 0 || b.received_audio() == 0)
            && std::time::Instant::now() < deadline
        {
            // Kandydaci i stany po połączeniu – bez znaczenia.
            let _ = arx.recv_timeout(std::time::Duration::from_millis(100));
        }
        assert!(a.received_audio() > 0, "A nie słyszy B");
        assert!(b.received_audio() > 0, "B nie słyszy A");
        a.mute(true);
        b.set_volume(0.5);
    }

    fn tokio_xmpp_el(
        contents: Vec<hejka_xmpp::sdp::JingleElement>,
        group: Option<hejka_xmpp::sdp::JingleElement>,
    ) -> hejka_xmpp::sdp::JingleElement {
        hejka_xmpp::sdp::jingle_element("session-initiate", "s", group, contents)
    }

    #[test]
    fn turn_credentials_are_encoded() {
        assert_eq!(enc("a b@c:d"), "a%20b%40c%3Ad");
    }

    fn ice(kind: &str, host: &str, port: u16, transport: &str) -> Ice {
        Ice {
            kind: kind.into(),
            host: host.into(),
            port: Some(port),
            transport: Some(transport.into()),
            username: Some("u:1".into()),
            password: Some("p=".into()),
        }
    }

    /// Serwery jak z jix.im (XEP-0215): STUN i TURN po IPv4 i IPv6, TURNS po TCP.
    #[test]
    fn servers_become_webrtcbin_urls() {
        let list = [
            ice("stun", "2001:db8::1", 3478, "udp"),
            ice("stun", "192.0.2.1", 3478, "udp"),
            ice("turn", "2001:db8::1", 3478, "udp"),
            ice("turns", "192.0.2.1", 443, "tcp"),
        ];
        assert_eq!(stun_url(&list).unwrap(), "stun://192.0.2.1:3478");
        assert_eq!(stun_url(&list[..1]).unwrap(), "stun://[2001:db8::1]:3478");
        assert_eq!(stun_url(&list[2..]), None);
        assert_eq!(
            turn_urls(&list),
            [
                "turn://u%3A1:p%3D@[2001:db8::1]:3478?transport=udp",
                "turns://u%3A1:p%3D@192.0.2.1:443?transport=tcp"
            ]
        );
    }
    /// Rozmowa między dwoma prawdziwymi kontami (np. na różnych serwerach): sygnalizacja przez XMPP,
    /// dźwięk przez GStreamer (ton), A dzwoni do B. Tylko ręcznie, na kontach testowych:
    /// `HEJKA_CALL_A=jid:hasło HEJKA_CALL_B=jid:hasło HEJKA_CALL_LOG=/tmp/x.log
    /// cargo test -p hejka-app --lib real_accounts_call -- --ignored --nocapture`. Dwie sieci za
    /// routerami udaje `HEJKA_CALL_NOHOST=1` (bez kandydatów z adresami lokalnymi); do tego
    /// `HEJKA_CALL_RELAY=a|b|ab` – tylko przez TURN, `HEJKA_CALL_NOSTUN_B=1` – B bez STUN/TURN.
    #[test]
    #[ignore]
    fn real_accounts_call() {
        use hejka_xmpp::{Command, Config, Event, Security, Server, spawn};
        use std::io::Write;
        unsafe {
            std::env::set_var("HEJKA_TEST_CALL_AUDIO", "1");
            std::env::set_var(crate::DATA_DIR_ENV, std::env::temp_dir());
        }
        let acc = |v: &str| {
            let s = std::env::var(v).expect(v);
            let (j, p) = s.split_once(':').unwrap();
            (j.to_owned(), p.to_owned())
        };
        let (aj, ap) = acc("HEJKA_CALL_A");
        let (bj, bp) = acc("HEJKA_CALL_B");
        let log = Arc::new(Mutex::new(
            std::fs::File::create(
                std::env::var("HEJKA_CALL_LOG").unwrap_or("/tmp/call.log".into()),
            )
            .unwrap(),
        ));
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async move {
            let cfg = |j: &str, p: &str| Config {
                jid: j.into(),
                password: hejka_core::account::Secret::new(p.into()).unwrap(),
                resource: "HejkaTest".into(),
                priority: 0,
                server: Server::Auto,
                security: Security::StartTls,
                network: Default::default(),
                roster: None,
            };
            let (ha, mut ra) = spawn(cfg(&aj, &ap)).unwrap();
            let (hb, mut rb) = spawn(cfg(&bj, &bp)).unwrap();
            for h in [&ha, &hb] {
                h.send(Command::SetConsole(true));
            }
            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(char, Out)>();
            let mk = |who: char, servers: &[hejka_xmpp::IceServer]| {
                let tx = tx.clone();
                let ice: Vec<Ice> = servers
                    .iter()
                    .map(|s| Ice {
                        kind: s.kind.clone(),
                        host: s.host.clone(),
                        port: s.port,
                        transport: s.transport.clone(),
                        username: s.username.clone(),
                        password: s.password.clone(),
                    })
                    .collect();
                let n = Native::start(&ice, Arc::new(move |o| {
                    let _ = tx.send((who, o));
                }))
                .unwrap();
                if std::env::var("HEJKA_CALL_RELAY").is_ok_and(|v| v.contains(who)) {
                    n.webrtc.set_property_from_str("ice-transport-policy", "relay");
                }
                n
            };
            let w = |s: String| {
                let mut f = log.lock().unwrap();
                let _ = writeln!(f, "{s}");
                println!("{}", s.chars().take(300).collect::<String>());
            };
            let (mut a_on, mut b_on, mut started) = (false, false, false);
            let (mut na, mut nb): (Option<Native>, Option<Native>) = (None, None);
            let mut b_call = 0u32;
            let mut b_offer: Option<String> = None;
            let mut b_servers: Option<Vec<hejka_xmpp::IceServer>> = None;
            const CALL: u32 = 0x8000_0001;
            let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(90);
            let (mut a_ok, mut b_ok, mut done) = (false, false, false);
            loop {
                if a_ok && b_ok {
                    let n = (na.as_ref().unwrap().received_audio(), nb.as_ref().unwrap().received_audio());
                    w(format!("### audio a={} b={}", n.0, n.1));
                    if n.0 > 0 && n.1 > 0 { done = true; break; }
                }
                tokio::select! {
                    _ = tokio::time::sleep_until(deadline) => { w("### TIMEOUT".into()); break; }
                    _ = tokio::time::sleep(std::time::Duration::from_millis(500)), if a_ok && b_ok => {}
                    Some(ev) = ra.recv() => match ev {
                        Event::Xml { incoming, xml } => w(format!("A {} {xml}", if incoming {"<<"} else {">>"})),
                        Event::Online { .. } => { a_on = true; ha.send(Command::SetPresence { availability: hejka_core::contact::Availability::Available, status: String::new() }); }
                        Event::CallProceed { .. } => { w("### A proceed".into()); ha.send(Command::CallServers { call: CALL }); }
                        Event::CallServers { servers, .. } => {
                            w(format!("### A servers {:?}", servers.iter().map(|s| format!("{}:{}:{:?}", s.kind, s.host, s.port)).collect::<Vec<_>>()));
                            let n = mk('a', &servers); n.offer(); na = Some(n);
                        }
                        Event::CallRemoteSdp { sdp, offer, .. } => { w(format!("### A remote sdp\n{sdp}")); na.as_ref().unwrap().remote(&sdp, offer).unwrap(); }
                        Event::CallCandidate { mid, candidate, .. } => { w(format!("### A remote cand {mid} {candidate}")); if let Some(n) = &na { n.candidate(&mid, &candidate) } }
                        Event::CallEnded { reason, .. } => { w(format!("### A ended {reason}")); break; }
                        Event::Error(e) => w(format!("### A error {e}")),
                        _ => {}
                    },
                    Some(ev) = rb.recv() => match ev {
                        Event::Xml { incoming, xml } => w(format!("B {} {xml}", if incoming {"<<"} else {">>"})),
                        Event::Online { .. } => { b_on = true; hb.send(Command::SetPresence { availability: hejka_core::contact::Availability::Available, status: String::new() }); }
                        Event::CallIncoming { call, from, .. } => { w(format!("### B incoming from {from}")); b_call = call; hb.send(Command::CallAccept { call }); hb.send(Command::CallServers { call }); }
                        Event::CallServers { servers, .. } => {
                            w(format!("### B servers {:?}", servers.iter().map(|s| format!("{}:{}:{:?}", s.kind, s.host, s.port)).collect::<Vec<_>>()));
                            b_servers = Some(if std::env::var_os("HEJKA_CALL_NOSTUN_B").is_some() { Vec::new() } else { servers });
                            if let Some(o) = b_offer.take() { let n = mk('b', b_servers.as_ref().unwrap()); n.remote(&o, true).unwrap(); nb = Some(n); }
                        }
                        Event::CallRemoteSdp { sdp, .. } => {
                            w(format!("### B remote sdp\n{sdp}"));
                            if let Some(s) = &b_servers { let n = mk('b', s); n.remote(&sdp, true).unwrap(); nb = Some(n); } else { b_offer = Some(sdp); }
                        }
                        Event::CallCandidate { mid, candidate, .. } => { w(format!("### B remote cand {mid} {candidate}")); if let Some(n) = &nb { n.candidate(&mid, &candidate) } }
                        Event::CallEnded { reason, .. } => { w(format!("### B ended {reason}")); break; }
                        Event::Error(e) => w(format!("### B error {e}")),
                        _ => {}
                    },
                    Some((who, out)) = rx.recv() => {
                        let (h, call) = if who == 'a' { (&ha, CALL) } else { (&hb, b_call) };
                        match out {
                            Out::Sdp(sdp) => { w(format!("### {who} local sdp\n{sdp}")); h.send(Command::CallSdp { call, sdp }); }
                            Out::Candidate { line, .. } if std::env::var_os("HEJKA_CALL_NOHOST").is_some() && line.contains(" typ host") => { w(format!("### {who} dropped host cand {line}")); }
                            Out::Candidate { mid, line } => { w(format!("### {who} local cand {mid} {line}")); h.send(Command::CallCandidate { call, mid, candidate: line }); }
                            Out::State(s) => { w(format!("### {who} state {s}")); if s == "connected" { if who == 'a' { a_ok = true } else { b_ok = true } } }
                            Out::Error(e) => w(format!("### {who} ERROR {e}")),
                        }
                    }
                }
                if a_on && b_on && !started {
                    started = true;
                    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                    w("### A calls B".into());
                    ha.send(Command::CallStart { call: CALL, to: bj.clone(), video: false });
                }
            }
            ha.send(Command::CallHangup { call: CALL, reject: false });
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            assert!(done, "rozmowa się nie zestawiła (dziennik: HEJKA_CALL_LOG)");
        });
    }
}
