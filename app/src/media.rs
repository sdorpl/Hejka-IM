//! Rozmowy na Linuksie bez WebRTC w widoku (etap 10): WebKitGTK z Debiana jest zbudowany bez
//! `RTCPeerConnection`, więc dźwięk idzie natywnie przez GStreamer `webrtcbin` (ICE, DTLS-SRTP,
//! Opus; tłumienie echa `webrtcdsp`, gdy jest). Sygnalizacja zostaje ta sama: SDP i kandydaci idą do
//! sesji XMPP (`Command::CallSdp`, `Command::CallCandidate`) – przekład na Jingle robi
//! `hejka-xmpp::sdp`. Okno rozmowy tylko steruje (start, oferta, opis rozmówcy, kandydaci, wyciszenie,
//! głośność) i dostaje stan połączenia.
//!
//! Obraz (rozmowa wideo): kamera → VP8 → RTP; obraz rozmówcy i własny podgląd idą do okna jako
//! klatki JPEG (`appsink`, kilka–kilkanaście na sekundę – WebKitGTK nie ma `<video>` dla obiegu
//! spoza widoku). Bez kamery obraz rozmówcy tylko się odbiera. Granice danych: SDP rozmówcy już sprawdzone w rdzeniu (limity, bez
//! znaków sterujących), tu jeszcze rozbiór GStreamera; indeks treści kandydata – z listy `mid` opisu.

use std::sync::{Arc, Mutex};

use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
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
    /// Uwaga dla okna, rozmowa trwa dalej (np. brak kamery).
    Notice(String),
    /// Klatka obrazu (JPEG): rozmówcy (`remote`) albo własny podgląd.
    Frame { remote: bool, jpeg: Vec<u8> },
}

/// Numer ładunku RTP obrazu (VP8).
const VP8_PT: i32 = 96;
/// Najwięcej klatek na sekundę do okna: obraz rozmówcy i własny podgląd.
const REMOTE_FPS: i32 = 12;
const PREVIEW_FPS: i32 = 6;
/// Szerokość klatek do okna (wysokość – z proporcji obrazu).
const REMOTE_WIDTH: i32 = 640;
const PREVIEW_WIDTH: i32 = 200;
/// Największa klatka JPEG do okna (większa – pominięta).
pub const MAX_FRAME: usize = 512 * 1024;
/// Największe zdjęcie z kamery (JPEG).
const MAX_PHOTO: usize = 4 * 1024 * 1024;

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
    /// Klatki obrazu rozmówcy po zdekodowaniu.
    received_video: Arc<std::sync::atomic::AtomicU64>,
    /// Obraz z kamery idzie do rozmówcy.
    camera: bool,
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

/// Urządzenia wybrane w ustawieniach („Kamera i mikrofon”) – nazwy urządzeń GStreamera; puste albo
/// nieznalezione – urządzenie domyślne systemu (`autoaudiosrc` itd.).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Devices {
    pub microphone: String,
    pub speaker: String,
    pub camera: String,
}

/// Rodzaj urządzenia w oknie ustawień i jego klasa w GStreamerze.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeviceKind {
    Microphone,
    Speaker,
    Camera,
}

impl DeviceKind {
    fn class(self) -> &'static str {
        match self {
            DeviceKind::Microphone => "Audio/Source",
            DeviceKind::Speaker => "Audio/Sink",
            DeviceKind::Camera => "Video/Source",
        }
    }
}

/// Urządzenie do listy w ustawieniach: identyfikator to nazwa urządzenia (zapisywana w ustawieniach).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct DeviceInfo {
    pub kind: DeviceKind,
    pub id: String,
    pub name: String,
}

/// Najwięcej urządzeń jednego rodzaju na liście.
const MAX_DEVICES: usize = 32;

/// Urządzenia w systemie (GStreamer `DeviceMonitor`); bez „Monitor of …” (podsłuch wyjścia, nie
/// mikrofon) i powtórzonych nazw. W testach okna – urządzenia próbne.
pub fn devices() -> Result<Vec<DeviceInfo>, String> {
    if test_audio() {
        return Ok([
            (DeviceKind::Microphone, "Mikrofon próbny"),
            (DeviceKind::Speaker, "Głośnik próbny"),
            (DeviceKind::Camera, "Kamera próbna"),
        ]
        .into_iter()
        .map(|(kind, n)| DeviceInfo {
            kind,
            id: n.into(),
            name: n.into(),
        })
        .collect());
    }
    gst::init().map_err(|e| tr!("GStreamer niedostępny: {error}", error = e))?;
    let mut out: Vec<DeviceInfo> = Vec::new();
    for kind in [
        DeviceKind::Microphone,
        DeviceKind::Speaker,
        DeviceKind::Camera,
    ] {
        let monitor = gst::DeviceMonitor::new();
        monitor.add_filter(Some(kind.class()), None);
        if monitor.start().is_err() {
            continue;
        }
        let mut n = 0;
        for d in monitor.devices() {
            let name: String = d
                .display_name()
                .chars()
                .filter(|c| !c.is_control())
                .collect();
            let name = name.trim().to_owned();
            if name.is_empty()
                || name.starts_with("Monitor of ")
                || name.chars().count() > hejka_core::settings::MAX_DEVICE_ID
                || out.iter().any(|x| x.kind == kind && x.id == name)
                || n >= MAX_DEVICES
            {
                continue;
            }
            n += 1;
            out.push(DeviceInfo {
                kind,
                id: name.clone(),
                name,
            });
        }
        monitor.stop();
    }
    Ok(out)
}

/// Opis elementu dla wybranego urządzenia (`pulsesrc device="…"`, `v4l2src device=/dev/video1`…):
/// fabryka i właściwość wskazująca urządzenie z elementu, który tworzy GStreamer. Nieznane
/// urządzenie albo nietypowa wartość – `None` (urządzenie domyślne).
fn device_desc(kind: DeviceKind, id: &str) -> Option<String> {
    if id.is_empty() || test_audio() {
        return None;
    }
    let monitor = gst::DeviceMonitor::new();
    monitor.add_filter(Some(kind.class()), None);
    monitor.start().ok()?;
    let dev = monitor
        .devices()
        .into_iter()
        .find(|d| d.display_name().trim() == id);
    monitor.stop();
    let el = dev?.create_element(None).ok()?;
    let factory = el.factory()?.name().to_string();
    let mut desc = factory;
    for prop in ["device", "target-object", "camera-name", "device-path"] {
        if el.find_property(prop).is_none() {
            continue;
        }
        let Ok(v) = el.property_value(prop).get::<Option<String>>() else {
            continue;
        };
        let Some(v) = v.filter(|v| !v.is_empty()) else {
            continue;
        };
        if v.chars().any(|c| c == '"' || c == '\\' || c.is_control()) {
            return None;
        }
        desc.push_str(&format!(" {prop}=\"{v}\""));
    }
    Some(desc)
}

/// Wysyłanie: mikrofon (z tłumieniem echa, gdy `echo`) → Opus → RTP.
fn send_bin(echo: bool, mic: &str) -> Result<gst::Bin, String> {
    let tail = "audioconvert ! audioresample ! volume name=mic ! audioconvert ! opusenc ! \
                rtpopuspay pt=111 ! capsfilter caps=\"application/x-rtp,media=audio,encoding-name=OPUS,payload=111\"";
    let chosen = device_desc(DeviceKind::Microphone, mic);
    let src = if test_audio() {
        "audiotestsrc is-live=true wave=sine freq=440"
    } else {
        chosen.as_deref().unwrap_or("autoaudiosrc")
    };
    let desc = if echo {
        format!("{src} ! audioconvert ! audioresample ! webrtcdsp probe=hkprobe ! {tail}")
    } else {
        format!("{src} ! {tail}")
    };
    gst::parse::bin_from_description(&desc, true).map_err(|e| {
        tr!(
            "Nie wykryto mikrofonu albo kodeka Opus ({error})",
            error = e
        )
    })
}

/// Identyfikator głośnika rozmowy w systemie dźwięku.
const CALL_STREAM: &str = "pl.hejka.im.call";

/// Głośnik rozmowy jako osobny strumień w systemie. Bez tego system pamięta głośność pod nazwą programu, wspólną
/// z dźwiękami okien: jeden wyciszony film albo dźwięk z głośnością 0 wyciszał wszystkie późniejsze rozmowy.
/// PulseAudio rozróżnia strumienie po roli, WirePlumber po `application.id`. Wybrane urządzenie jest w `bin` od razu, a `autoaudiosink` tworzy
/// swój element dopiero przy starcie.
fn as_call_stream(bin: &gst::Bin) {
    let mark = |el: &gst::Element| {
        let is_sink = el
            .factory()
            .is_some_and(|f| f.has_type(gst::ElementFactoryType::SINK));
        if is_sink
            && el
                .find_property("stream-properties")
                .is_some_and(|p| p.value_type() == gst::Structure::static_type())
        {
            let role = gst::Structure::builder("props")
                .field("media.role", "phone")
                .field("application.id", CALL_STREAM)
                .build();
            el.set_property("stream-properties", role);
        }
    };
    for el in bin.iterate_recurse().into_iter().flatten() {
        mark(&el);
    }
    bin.connect_deep_element_added(move |_, _, el| mark(el));
}

/// Odtwarzanie: mikser strumieni rozmówcy → głośność → sonda echa → głośnik. Składane od startu
/// (`webrtcdsp` wymaga sondy już przy uruchomieniu).
fn play_bin(echo: bool, speaker: &str) -> Result<gst::Bin, String> {
    let chosen = device_desc(DeviceKind::Speaker, speaker);
    let sink = if test_audio() {
        "fakesink sync=false"
    } else {
        chosen.as_deref().unwrap_or("autoaudiosink")
    };
    let probe = if echo {
        "webrtcechoprobe name=hkprobe ! audioconvert ! "
    } else {
        ""
    };
    let desc = format!(
        "audiomixer name=hkmix ! audioconvert ! audioresample ! volume name=speaker ! {probe}{sink}"
    );
    let bin = gst::parse::bin_from_description(&desc, false)
        .map_err(|e| tr!("Brak urządzenia dźwięku ({error})", error = e))?;
    as_call_stream(&bin);
    Ok(bin)
}

/// Tłumienie echa dostępne (`webrtcdsp`, `webrtcechoprobe`).
fn echo_available() -> bool {
    gst::ElementFactory::find("webrtcdsp").is_some()
        && gst::ElementFactory::find("webrtcechoprobe").is_some()
}

/// Kamera w systemie (w testach – zawsze: obraz próbny zamiast kamery).
fn camera_available() -> bool {
    if test_audio() {
        return true;
    }
    let monitor = gst::DeviceMonitor::new();
    monitor.add_filter(Some("Video/Source"), None);
    if monitor.start().is_err() {
        return false;
    }
    let any = !monitor.devices().is_empty();
    monitor.stop();
    any
}

/// Obraz próbny zamiast kamery (testy, `HEJKA_TEST_AUDIO`). Stała liczba klatek: bez niej `videotestsrc`
/// negocjuje 0/1 (klatki bez czasu trwania), a `videorate` GStreamera 1.24 (Ubuntu 24.04) przerywa wtedy proces
/// asercją `GST_BUFFER_DURATION_IS_VALID`.
const TEST_VIDEO_SRC: &str = "videotestsrc is-live=true pattern=ball ! video/x-raw,framerate=30/1";

/// Kanał wspólnej kamery rozmowy grupowej (`intervideosink` → `intervideosrc` w tym procesie).
const SHARED_CHANNEL: &str = "hejka-camera";

/// Kamera rozmowy grupowej: otwarta raz, obraz idzie do każdego połączenia ([`Native::start_shared`])
/// i do podglądu.
pub struct SharedCamera {
    pipeline: gst::Pipeline,
}

impl SharedCamera {
    /// `sink` dostaje klatki podglądu (JPEG).
    pub fn start(camera: &str, sink: Arc<dyn Fn(Vec<u8>) + Send + Sync>) -> Result<Self, String> {
        gst::init().map_err(|e| tr!("GStreamer niedostępny: {error}", error = e))?;
        if !camera_available() {
            return Err(tr!(
                "Nie wykryto kamery – inni nie zobaczą obrazu, ale ich obraz będzie widoczny."
            ));
        }
        let chosen = device_desc(DeviceKind::Camera, camera);
        let src = if test_audio() {
            TEST_VIDEO_SRC
        } else {
            chosen.as_deref().unwrap_or("autovideosrc")
        };
        let desc = format!(
            "{src} ! videoconvert ! videoscale ! videorate ! \
             video/x-raw,format=I420,width=640,height=480,framerate=15/1 ! valve name=camvalve ! \
             tee name=t \
             t. ! queue max-size-buffers=2 leaky=downstream ! intervideosink channel={SHARED_CHANNEL} sync=false \
             t. ! queue max-size-buffers=1 leaky=downstream ! videorate drop-only=true \
             max-rate={PREVIEW_FPS} ! videoscale ! video/x-raw,width={PREVIEW_WIDTH},height=150 ! \
             videoconvert ! jpegenc quality=70 ! appsink name=hkpreview"
        );
        let failed = |e: String| tr!("Nie udało się uruchomić kamery ({error})", error = e);
        let pipeline = gst::parse::launch(&desc)
            .map_err(|e| failed(e.to_string()))?
            .downcast::<gst::Pipeline>()
            .map_err(|_| failed("pipeline".into()))?;
        if let Some(s) = pipeline.by_name("hkpreview") {
            frames_to(
                &s,
                false,
                Arc::new(move |out| {
                    if let Out::Frame { jpeg, .. } = out {
                        sink(jpeg);
                    }
                }),
            );
        }
        let camera = Self { pipeline };
        camera
            .pipeline
            .set_state(gst::State::Playing)
            .map_err(|e| failed(e.to_string()))?;
        Ok(camera)
    }

    /// Wyłączenie obrazu (kamera i podgląd bez klatek).
    pub fn off(&self, off: bool) {
        if let Some(v) = self.pipeline.by_name("camvalve") {
            v.set_property("drop", off);
        }
    }
}

impl Drop for SharedCamera {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
    }
}

/// Wysyłanie obrazu ze wspólnej kamery ([`SharedCamera`]) – bez podglądu.
fn shared_send_bin() -> Result<gst::Bin, String> {
    let desc = format!(
        "intervideosrc channel={SHARED_CHANNEL} ! \
         video/x-raw,format=I420,width=640,height=480,framerate=15/1 ! \
         queue max-size-buffers=2 leaky=downstream ! valve name=camvalve ! {}",
        vp8_send()
    );
    gst::parse::bin_from_description(&desc, true).map_err(|e| {
        tr!(
            "Nie udało się uruchomić kamery albo kodeka VP8 ({error})",
            error = e
        )
    })
}

/// Kodowanie VP8 → RTP dla `webrtcbin`.
fn vp8_send() -> String {
    format!(
        "videoconvert ! \
         vp8enc deadline=1 cpu-used=8 end-usage=cbr target-bitrate=600000 keyframe-max-dist=60 \
         error-resilient=partitions ! rtpvp8pay pt={VP8_PT} picture-id-mode=15-bit ! \
         capsfilter caps=\"application/x-rtp,media=video,encoding-name=VP8,payload={VP8_PT}\""
    )
}

/// Wysyłanie obrazu: kamera → 640×480 → VP8 → RTP; odgałęzienie – podgląd w rogu okna (JPEG).
fn video_send_bin(camera: &str) -> Result<gst::Bin, String> {
    let chosen = device_desc(DeviceKind::Camera, camera);
    let src = if test_audio() {
        TEST_VIDEO_SRC
    } else {
        chosen.as_deref().unwrap_or("autovideosrc")
    };
    let desc = format!(
        "{src} ! videoconvert ! videoscale ! videorate ! \
         video/x-raw,width=640,height=480,framerate=15/1 ! tee name=hkvtee \
         hkvtee. ! queue max-size-buffers=2 leaky=downstream ! valve name=camvalve ! {vp8} \
         hkvtee. ! queue max-size-buffers=1 leaky=downstream ! valve name=prevalve ! videorate drop-only=true \
         max-rate={PREVIEW_FPS} ! videoscale ! video/x-raw,width={PREVIEW_WIDTH},height=150 ! \
         videoconvert ! jpegenc quality=70 ! appsink name=hkpreview",
        vp8 = vp8_send()
    );
    gst::parse::bin_from_description(&desc, true).map_err(|e| {
        tr!(
            "Nie udało się uruchomić kamery albo kodeka VP8 ({error})",
            error = e
        )
    })
}

/// Dźwięk rozmówcy → mikser odtwarzania.
fn audio_out(pipe: &gst::Pipeline) -> Result<(gst::Element, Option<gst::Pad>), String> {
    let conv = gst::parse::bin_from_description("audioconvert ! audioresample", true)
        .map_err(|e| e.to_string())?;
    let mix = pipe.by_name("hkmix").ok_or_else(|| tr!("brak miksera"))?;
    let mixpad = mix
        .request_pad_simple("sink_%u")
        .ok_or_else(|| tr!("brak wejścia miksera"))?;
    // Mikser jest w bin-ie odtwarzania – wejście z zewnątrz tylko przez pad-pośrednik tego bin-u
    // (bezpośrednie łączenie padów z różnych bin-ów się nie udaje i dźwięk rozmówcy przepada).
    let play = mix
        .parent()
        .and_then(|p| p.downcast::<gst::Bin>().ok())
        .ok_or_else(|| tr!("brak bin-u odtwarzania"))?;
    let ghost = gst::GhostPad::with_target(&mixpad).map_err(|e| e.to_string())?;
    ghost.set_active(true).map_err(|e| e.to_string())?;
    play.add_pad(&ghost).map_err(|e| e.to_string())?;
    Ok((conv.upcast(), Some(ghost.upcast())))
}

/// Obraz rozmówcy → klatki JPEG do okna (najwyżej [`REMOTE_FPS`] na sekundę).
///
/// Bez `videorate`: klatki z dekodera RTP nie mają czasu trwania, a `videorate drop-only` GStreamera 1.24
/// (Ubuntu 24.04) przerywa wtedy cały proces asercją `GST_BUFFER_DURATION_IS_VALID`. Nadmiarowe klatki
/// odrzuca [`limit_fps`] po znaczniku czasu – przed skalowaniem i kodowaniem JPEG.
fn video_out(sink: SinkFn) -> Result<(gst::Element, Option<gst::Pad>), String> {
    let desc = format!(
        "queue max-size-buffers=2 leaky=downstream ! videoconvert name=hkremoteconv ! \
         videoscale ! video/x-raw,width={REMOTE_WIDTH},pixel-aspect-ratio=1/1 ! \
         videoconvert ! jpegenc quality=75 ! appsink name=hkremote"
    );
    let bin = gst::parse::bin_from_description(&desc, true).map_err(|e| e.to_string())?;
    if let Some(pad) = bin
        .by_name("hkremoteconv")
        .and_then(|c| c.static_pad("sink"))
    {
        limit_fps(&pad, REMOTE_FPS);
    }
    if let Some(s) = bin.by_name("hkremote") {
        frames_to(&s, true, sink);
    }
    Ok((bin.upcast(), None))
}

/// Najwyżej `fps` klatek na sekundę przez `pad`: klatka bliżej poprzedniej przepuszczonej niż 1/`fps` s
/// (po PTS) jest odrzucana; klatki bez PTS przechodzą.
fn limit_fps(pad: &gst::Pad, fps: i32) {
    let gap = gst::ClockTime::SECOND / u64::try_from(fps.max(1)).unwrap_or(1);
    let last = Mutex::new(None::<gst::ClockTime>);
    pad.add_probe(gst::PadProbeType::BUFFER, move |_, info| {
        let Some(pts) = info.buffer().and_then(|b| b.pts()) else {
            return gst::PadProbeReturn::Ok;
        };
        let mut last = last.lock().unwrap_or_else(|e| e.into_inner());
        if keep_frame(*last, pts, gap) {
            *last = Some(pts);
            gst::PadProbeReturn::Ok
        } else {
            gst::PadProbeReturn::Drop
        }
    });
}

/// Czy przepuścić klatkę o `pts` po ostatniej przepuszczonej `last` przy odstępie `gap` (także po cofnięciu
/// znacznika czasu – np. nowy strumień – zaczyna od nowa).
fn keep_frame(last: Option<gst::ClockTime>, pts: gst::ClockTime, gap: gst::ClockTime) -> bool {
    match last {
        None => true,
        Some(l) => pts < l || pts - l >= gap,
    }
}

/// Klatki z `appsink` do okna (bez czekania na zegar, stare klatki odrzucane).
fn frames_to(el: &gst::Element, remote: bool, sink: SinkFn) {
    let Ok(app) = el.clone().dynamic_cast::<gst_app::AppSink>() else {
        return;
    };
    app.set_property("sync", false);
    app.set_property("async", false);
    app.set_max_buffers(1);
    app.set_drop(true);
    app.set_callbacks(
        gst_app::AppSinkCallbacks::builder()
            .new_sample(move |s| {
                let sample = s.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                if let Some(buf) = sample.buffer()
                    && let Ok(map) = buf.map_readable()
                    && map.len() <= MAX_FRAME
                {
                    sink(Out::Frame {
                        remote,
                        jpeg: map.as_slice().to_vec(),
                    });
                }
                Ok(gst::FlowSuccess::Ok)
            })
            .build(),
    );
}

impl Native {
    /// Obieg z mikrofonem (i kamerą, gdy `video`); serwery STUN/TURN z serwera konta. Rozmowa
    /// wideo bez kamery: obraz rozmówcy się odbiera, własnego nie ma ([`Out::Notice`]).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn start(servers: &[Ice], video: bool, sink: SinkFn) -> Result<Self, String> {
        Self::start_on(servers, video, &Devices::default(), sink)
    }

    /// Jak [`Native::start`], na urządzeniach wybranych w ustawieniach.
    pub fn start_on(
        servers: &[Ice],
        video: bool,
        devices: &Devices,
        sink: SinkFn,
    ) -> Result<Self, String> {
        gst::init().map_err(|e| tr!("GStreamer niedostępny: {error}", error = e))?;
        Self::start_full(
            servers,
            video,
            video && camera_available(),
            false,
            devices,
            sink,
        )
    }

    /// Połączenie z jednym uczestnikiem rozmowy grupowej; `camera` – działa [`SharedCamera`].
    pub fn start_shared(
        servers: &[Ice],
        video: bool,
        camera: bool,
        devices: &Devices,
        sink: SinkFn,
    ) -> Result<Self, String> {
        Self::start_full(servers, video, camera, true, devices, sink)
    }

    /// Jak [`Native::start`], z podanym stanem kamery (`camera` – obraz idzie do rozmówcy).
    #[cfg(test)]
    fn start_with(
        servers: &[Ice],
        video: bool,
        camera: bool,
        sink: SinkFn,
    ) -> Result<Self, String> {
        Self::start_full(servers, video, camera, false, &Devices::default(), sink)
    }

    fn start_full(
        servers: &[Ice],
        video: bool,
        camera: bool,
        shared: bool,
        devices: &Devices,
        sink: SinkFn,
    ) -> Result<Self, String> {
        gst::init().map_err(|e| tr!("GStreamer niedostępny: {error}", error = e))?;
        let pipeline = gst::Pipeline::new();
        let webrtc = gst::ElementFactory::make("webrtcbin")
            .name("webrtc")
            .build()
            .map_err(|_| tr!("Brak elementu webrtcbin (GStreamer, pakiet plugins-bad)"))?;
        webrtc.set_property_from_str("bundle-policy", "max-bundle");
        if let Some(url) = stun_url(servers) {
            webrtc.set_property("stun-server", url);
        }
        for url in turn_urls(servers) {
            let _ = webrtc.emit_by_name::<bool>("add-turn-server", &[&url]);
        }
        let echo = echo_available();
        let play = play_bin(echo, &devices.speaker)?;
        let src = send_bin(echo, &devices.microphone)?;
        pipeline
            .add_many([src.upcast_ref::<gst::Element>(), play.upcast_ref(), &webrtc])
            .map_err(|e| e.to_string())?;
        // Kolejność łączenia = kolejność linii `m=`: najpierw dźwięk, potem obraz.
        src.link(&webrtc).map_err(|e| e.to_string())?;
        let camera = video && camera;
        if camera {
            let vsrc = if shared {
                shared_send_bin()?
            } else {
                video_send_bin(&devices.camera)?
            };
            pipeline.add(&vsrc).map_err(|e| e.to_string())?;
            vsrc.link(&webrtc).map_err(|e| e.to_string())?;
            if let Some(s) = vsrc.by_name("hkpreview") {
                frames_to(&s, false, sink.clone());
            }
        } else if video {
            // Bez kamery – obraz rozmówcy tylko do odbioru.
            let caps = gst::Caps::builder("application/x-rtp")
                .field("media", "video")
                .field("encoding-name", "VP8")
                .field("payload", VP8_PT)
                .field("clock-rate", 90000i32)
                .build();
            let _ = webrtc.emit_by_name::<gst_webrtc::WebRTCRTPTransceiver>(
                "add-transceiver",
                &[&gst_webrtc::WebRTCRTPTransceiverDirection::Recvonly, &caps],
            );
            sink(Out::Notice(tr!(
                "Nie wykryto kamery – rozmówca nie zobaczy obrazu, ale jego obraz będzie widoczny."
            )));
        }

        let local_mids = Arc::new(Mutex::new(Vec::new()));
        let received = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let received_video = Arc::new(std::sync::atomic::AtomicU64::new(0));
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
            // Strumienie rozmówcy: dźwięk do głośnika, obraz – klatki do okna.
            let pipe = pipeline.downgrade();
            let sink = sink.clone();
            let received = received.clone();
            let received_video = received_video.clone();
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
                let received_video = received_video.clone();
                decode.connect_pad_added(move |_, dpad| {
                    let Some(pipe) = pipe2.upgrade() else { return };
                    let kind = dpad
                        .current_caps()
                        .and_then(|c| c.structure(0).map(|s| s.name().to_string()))
                        .unwrap_or_default();
                    let out = if kind.starts_with("audio/") {
                        let received = received.clone();
                        dpad.add_probe(gst::PadProbeType::BUFFER, move |_, _| {
                            received.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            gst::PadProbeReturn::Ok
                        });
                        audio_out(&pipe)
                    } else if kind.starts_with("video/") {
                        let received_video = received_video.clone();
                        dpad.add_probe(gst::PadProbeType::BUFFER, move |_, _| {
                            received_video.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            gst::PadProbeReturn::Ok
                        });
                        video_out(sink2.clone())
                    } else {
                        gst::ElementFactory::make("fakesink")
                            .build()
                            .map(|e| (e, None))
                            .map_err(|e| e.to_string())
                    };
                    match out {
                        Ok((el, mixpad)) => {
                            let linked = (|| -> Result<(), String> {
                                pipe.add(&el).map_err(|e| e.to_string())?;
                                if let (Some(mp), Some(src)) = (mixpad, el.static_pad("src")) {
                                    src.link(&mp).map_err(|e| e.to_string())?;
                                }
                                el.sync_state_with_parent().map_err(|e| e.to_string())?;
                                let sinkpad =
                                    el.static_pad("sink").ok_or_else(|| tr!("brak wejścia"))?;
                                dpad.link(&sinkpad).map_err(|e| e.to_string())?;
                                Ok(())
                            })();
                            if let Err(e) = linked {
                                sink2(Out::Error(tr!(
                                    "Nie udało się odtworzyć rozmówcy ({error})",
                                    error = e
                                )));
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
        pipeline.set_state(gst::State::Playing).map_err(|_| {
            if camera {
                tr!("Nie udało się uruchomić mikrofonu albo kamery")
            } else {
                tr!("Nie udało się uruchomić mikrofonu")
            }
        })?;
        Ok(Self {
            pipeline,
            webrtc,
            sink,
            local_mids,
            remote_mids: Arc::new(Mutex::new(Vec::new())),
            received,
            received_video,
            camera,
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
                sink(Out::Error(tr!("Nie udało się przygotować opisu rozmowy")));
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
            .map_err(|_| tr!("Nieprawidłowy opis rozmowy rozmówcy"))?;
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
                sink(Out::Error(tr!("Nie udało się przygotować odpowiedzi")));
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

    /// Liczba odebranych (zdekodowanych) klatek obrazu rozmówcy.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn received_video(&self) -> u64 {
        self.received_video
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Obraz z kamery idzie do rozmówcy.
    pub fn has_camera(&self) -> bool {
        self.camera
    }

    /// Wyłączenie kamery (rozmówca przestaje dostawać obraz, podgląd znika).
    pub fn camera_off(&self, off: bool) {
        for name in ["camvalve", "prevalve"] {
            for v in self.volume(name) {
                v.set_property("drop", off);
            }
        }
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

/// Wynik testu urządzenia (strona „Kamera i mikrofon”).
pub enum TestOut {
    /// Poziom dźwięku mikrofonu 0–1 (z RMS w dB, od −60 dB).
    Level(f64),
    /// Klatka podglądu kamery (JPEG).
    Frame(Vec<u8>),
    /// Koniec testu (dźwięk próbny się skończył) albo błąd urządzenia.
    Ended(Option<String>),
}

type TestSink = Arc<dyn Fn(TestOut) + Send + Sync>;

/// Długość dźwięku próbnego głośnika (bufory po 1024 próbki przy 44,1 kHz – ok. 1,5 s).
const TONE_BUFFERS: u32 = 65;
/// Klatki podglądu kamery w ustawieniach.
const TEST_FPS: i32 = 10;

/// Poziom z RMS (dB): −60 dB i ciszej – 0, 0 dB – 1.
fn level_of(db: f64) -> f64 {
    if db.is_finite() {
        ((db + 60.0) / 60.0).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Próba urządzenia w ustawieniach: mikrofon (poziom, opcjonalnie odsłuch na wybranym głośniku),
/// kamera (podgląd) albo głośnik (dźwięk próbny). Koniec – zatrzymanie obiegu (także przy `drop`).
pub struct MediaTest {
    pipeline: gst::Pipeline,
    stop: Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl MediaTest {
    /// Mikrofon: poziom co 0,1 s; `listen` – odsłuch na głośniku (identyfikator, pusty – domyślny).
    pub fn microphone(mic: &str, listen: Option<&str>, sink: TestSink) -> Result<Self, String> {
        let chosen = device_desc(DeviceKind::Microphone, mic);
        let src = if test_audio() {
            "audiotestsrc is-live=true wave=pink-noise volume=0.3".to_owned()
        } else {
            chosen.unwrap_or_else(|| "autoaudiosrc".into())
        };
        let out = match listen {
            Some(spk) if !test_audio() => {
                let s =
                    device_desc(DeviceKind::Speaker, spk).unwrap_or_else(|| "autoaudiosink".into());
                format!("audioconvert ! audioresample ! {s}")
            }
            _ => "fakesink sync=false".into(),
        };
        let desc = format!(
            "{src} ! audioconvert ! audioresample ! level interval=100000000 post-messages=true ! {out}"
        );
        Self::run(&desc, None, sink)
            .map_err(|e| tr!("Nie udało się uruchomić mikrofonu ({error})", error = e))
    }

    /// Kamera: podgląd 320×240, najwyżej [`TEST_FPS`] klatek na sekundę.
    pub fn camera(camera: &str, sink: TestSink) -> Result<Self, String> {
        let chosen = device_desc(DeviceKind::Camera, camera);
        let src = if test_audio() {
            TEST_VIDEO_SRC.to_owned()
        } else {
            chosen.unwrap_or_else(|| "autovideosrc".into())
        };
        let desc = format!(
            "{src} ! videoconvert ! videoscale ! videorate drop-only=true max-rate={TEST_FPS} ! \
             video/x-raw,width=320,height=240,pixel-aspect-ratio=1/1 ! videoconvert ! \
             jpegenc quality=75 ! appsink name=hktest"
        );
        Self::run(&desc, Some(("hktest", MAX_FRAME)), sink)
            .map_err(|e| tr!("Nie udało się uruchomić kamery ({error})", error = e))
    }

    /// Kamera do zdjęcia z okna rozmowy: klatki w pełnej jakości (do 1920×1440, proporcje kamery) –
    /// ostatnia przed naciśnięciem przycisku jest zdjęciem.
    pub fn photo(camera: &str, sink: TestSink) -> Result<Self, String> {
        gst::init().map_err(|e| tr!("GStreamer niedostępny: {error}", error = e))?;
        if !camera_available() {
            return Err(tr!("Nie wykryto kamery."));
        }
        let chosen = device_desc(DeviceKind::Camera, camera);
        let src = if test_audio() {
            TEST_VIDEO_SRC.to_owned()
        } else {
            chosen.unwrap_or_else(|| "autovideosrc".into())
        };
        let desc = format!(
            "{src} ! videoconvert ! videoscale ! videorate drop-only=true max-rate={TEST_FPS} ! \
             video/x-raw,width=[1,1920],height=[1,1440],pixel-aspect-ratio=1/1 ! videoconvert ! \
             jpegenc quality=90 ! appsink name=hktest"
        );
        Self::run(&desc, Some(("hktest", MAX_PHOTO)), sink)
            .map_err(|e| tr!("Nie udało się uruchomić kamery ({error})", error = e))
    }

    /// Głośnik: krótki dźwięk próbny; koniec – [`TestOut::Ended`].
    pub fn speaker(speaker: &str, sink: TestSink) -> Result<Self, String> {
        let chosen = device_desc(DeviceKind::Speaker, speaker);
        let out = if test_audio() {
            "fakesink sync=true".to_owned()
        } else {
            chosen.unwrap_or_else(|| "autoaudiosink".into())
        };
        let desc = format!(
            "audiotestsrc wave=sine freq=660 volume=0.3 num-buffers={TONE_BUFFERS} ! \
             audioconvert ! audioresample ! {out}"
        );
        Self::run(&desc, None, sink)
            .map_err(|e| tr!("Brak urządzenia dźwięku ({error})", error = e))
    }

    fn run(desc: &str, frames: Option<(&str, usize)>, sink: TestSink) -> Result<Self, String> {
        gst::init().map_err(|e| e.to_string())?;
        let pipeline = gst::parse::launch(desc)
            .map_err(|e| e.to_string())?
            .downcast::<gst::Pipeline>()
            .map_err(|_| tr!("zły obieg"))?;
        as_call_stream(pipeline.upcast_ref()); // próba głośnika – ten sam strumień co w rozmowie
        if let Some((name, max)) = frames
            && let Some(el) = pipeline.by_name(name)
            && let Ok(app) = el.dynamic_cast::<gst_app::AppSink>()
        {
            let sink = sink.clone();
            app.set_property("sync", false);
            app.set_max_buffers(1);
            app.set_drop(true);
            app.set_callbacks(
                gst_app::AppSinkCallbacks::builder()
                    .new_sample(move |s| {
                        let sample = s.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                        if let Some(buf) = sample.buffer()
                            && let Ok(map) = buf.map_readable()
                            && map.len() <= max
                        {
                            sink(TestOut::Frame(map.as_slice().to_vec()));
                        }
                        Ok(gst::FlowSuccess::Ok)
                    })
                    .build(),
            );
        }
        let bus = pipeline.bus().ok_or_else(|| tr!("brak szyny obiegu"))?;
        pipeline
            .set_state(gst::State::Playing)
            .map_err(|_| tr!("urządzenie niedostępne"))?;
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = stop.clone();
        let thread = std::thread::spawn(move || {
            use std::sync::atomic::Ordering;
            while !flag.load(Ordering::Relaxed) {
                let Some(msg) = bus.timed_pop(gst::ClockTime::from_mseconds(100)) else {
                    continue;
                };
                match msg.view() {
                    gst::MessageView::Element(e) => {
                        let Some(st) = e.structure().filter(|st| st.name() == "level") else {
                            continue;
                        };
                        let db = st
                            .value("rms")
                            .ok()
                            .and_then(|v| v.get::<gst::glib::ValueArray>().ok())
                            .and_then(|a| {
                                a.iter()
                                    .filter_map(|x| x.get::<f64>().ok())
                                    .reduce(f64::max)
                            })
                            .unwrap_or(f64::NEG_INFINITY);
                        sink(TestOut::Level(level_of(db)));
                    }
                    gst::MessageView::Eos(_) => {
                        sink(TestOut::Ended(None));
                        break;
                    }
                    gst::MessageView::Error(err) => {
                        sink(TestOut::Ended(Some(err.error().to_string())));
                        break;
                    }
                    _ => {}
                }
            }
        });
        Ok(MediaTest {
            pipeline,
            stop,
            thread: Some(thread),
        })
    }
}

impl Drop for MediaTest {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        let _ = self.pipeline.set_state(gst::State::Null);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tryb testowy obiegów (ton i obraz próbny zamiast urządzeń).
    fn test_env() {
        static ENV: std::sync::Once = std::sync::Once::new();
        // SAFETY: jedno ustawienie na cały proces testów, przed startem GStreamera; zmienne czyta
        // tylko `test_audio`.
        ENV.call_once(|| unsafe {
            std::env::set_var("HEJKA_TEST_CALL_AUDIO", "1");
            std::env::set_var(crate::DATA_DIR_ENV, std::env::temp_dir());
        });
    }

    /// Głośnik rozmowy ma własną rolę w systemie – także element, który `autoaudiosink` tworzy później.
    #[test]
    fn call_speaker_is_a_separate_stream() {
        gst::init().unwrap();
        let role = |el: &gst::Element| {
            el.property::<Option<gst::Structure>>("stream-properties")
                .map(|s| {
                    (
                        s.get::<String>("media.role").ok(),
                        s.get::<String>("application.id").ok(),
                    )
                })
        };
        let Ok(chosen) = gst::parse::bin_from_description("volume ! pulsesink name=out", true)
        else {
            return; // bez wtyczki PulseAudio
        };
        let out = chosen.by_name("out").unwrap();
        assert_eq!(role(&out), None);
        as_call_stream(&chosen);
        let own = Some((Some("phone".to_owned()), Some(CALL_STREAM.to_owned())));
        assert_eq!(role(&out), own);

        let auto = gst::Bin::new();
        as_call_stream(&auto);
        let inner = gst::Bin::new();
        auto.add(&inner).unwrap();
        let late = gst::ElementFactory::make("pulsesink").build().unwrap();
        inner.add(&late).unwrap();
        assert_eq!(role(&late), own);
    }

    /// Próby urządzeń ze strony ustawień: urządzenia próbne, poziom mikrofonu, klatki podglądu,
    /// koniec dźwięku próbnego.
    #[test]
    fn device_tests_report_level_frames_and_end() {
        use std::sync::mpsc;
        use std::time::Duration;
        test_env();
        if gst::init().is_err() {
            return;
        }
        let list = devices().unwrap();
        assert_eq!(list.len(), 3);
        assert!(list.iter().any(|d| d.kind == DeviceKind::Camera));
        let wait = |rx: &mpsc::Receiver<TestOut>, f: &dyn Fn(&TestOut) -> bool| {
            let end = std::time::Instant::now() + Duration::from_secs(10);
            while std::time::Instant::now() < end {
                if let Ok(o) = rx.recv_timeout(Duration::from_millis(200))
                    && f(&o)
                {
                    return true;
                }
            }
            false
        };
        let (tx, rx) = mpsc::channel();
        let t = MediaTest::microphone(
            "",
            None,
            Arc::new(move |o| {
                let _ = tx.send(o);
            }),
        )
        .unwrap();
        assert!(
            wait(&rx, &|o| matches!(o, TestOut::Level(v) if *v > 0.0)),
            "poziom mikrofonu"
        );
        drop(t);
        let (tx, rx) = mpsc::channel();
        let t = MediaTest::camera(
            "",
            Arc::new(move |o| {
                let _ = tx.send(o);
            }),
        )
        .unwrap();
        assert!(
            wait(
                &rx,
                &|o| matches!(o, TestOut::Frame(j) if j.starts_with(&[0xFF, 0xD8]))
            ),
            "klatka JPEG podglądu"
        );
        drop(t);
        let (tx, rx) = mpsc::channel();
        let _t = MediaTest::speaker(
            "",
            Arc::new(move |o| {
                let _ = tx.send(o);
            }),
        )
        .unwrap();
        assert!(
            wait(&rx, &|o| matches!(o, TestOut::Ended(None))),
            "koniec dźwięku próbnego"
        );
    }

    #[test]
    fn frame_limit_keeps_spaced_frames() {
        let ms = gst::ClockTime::from_mseconds;
        let gap = ms(100);
        assert!(keep_frame(None, ms(0), gap));
        assert!(!keep_frame(Some(ms(0)), ms(40), gap));
        assert!(keep_frame(Some(ms(0)), ms(100), gap));
        // Znacznik czasu cofnięty (nowy strumień) – od nowa.
        assert!(keep_frame(Some(ms(5000)), ms(10), gap));
    }

    #[test]
    fn level_scale() {
        assert_eq!(level_of(0.0), 1.0);
        assert_eq!(level_of(-60.0), 0.0);
        assert_eq!(level_of(-90.0), 0.0);
        assert_eq!(level_of(f64::NEG_INFINITY), 0.0);
        assert!((level_of(-30.0) - 0.5).abs() < 1e-9);
    }

    #[test]
    fn mids_follow_media_order() {
        let sdp =
            "v=0\r\nm=audio 9 X 111\r\na=mid:a0\r\nm=video 9 X 96\r\nm=audio 9 X 0\r\na=mid:x\r\n";
        assert_eq!(mids(sdp), vec!["a0", "1", "x"]);
    }

    type Rx = std::sync::mpsc::Receiver<(char, Out)>;

    /// Dwa obiegi w jednym procesie (ton i obraz próbny zamiast mikrofonu i kamery): oferta,
    /// odpowiedź i kandydaci prosto między nimi, przez przekład SDP ↔ Jingle – oba dochodzą do
    /// „connected”. `cams` – czy A i B mają kamerę (w rozmowie wideo).
    fn connected_pair(video: bool, cams: (bool, bool)) -> (Native, Native, Rx, Vec<String>) {
        use std::sync::mpsc;
        test_env();
        let (atx, arx) = mpsc::channel::<(char, Out)>();
        let btx = atx.clone();
        let a = Native::start_with(
            &[],
            video,
            cams.0,
            Arc::new(move |o| {
                let _ = atx.send(('a', o));
            }),
        )
        .expect("obieg A");
        let b = Native::start_with(
            &[],
            video,
            cams.1,
            Arc::new(move |o| {
                let _ = btx.send(('b', o));
            }),
        )
        .expect("obieg B");
        a.offer();
        let (mut a_ok, mut b_ok) = (false, false);
        let mut notices = Vec::new();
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
                    // Jak sesja (`session/calls.rs`): kandydat, którego Jingle nie zapisze (np. koniec
                    // zbierania albo adres z zasięgiem na maszynie CI), jest pomijany – zostają inne.
                    let Some(el) = hejka_xmpp::sdp::candidate_to_jingle(&line, "c") else {
                        eprintln!("{who}: pominięty kandydat {line:?}");
                        continue;
                    };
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
                Out::Notice(n) => notices.push(format!("{who}: {n}")),
                Out::State(_) | Out::Frame { .. } => {}
            }
        }
        (a, b, arx, notices)
    }

    /// Czeka (najwyżej 15 s), aż `done`; liczy klatki do okna: (rozmówcy, podglądu) wg strony.
    fn wait_until(
        rx: &Rx,
        mut done: impl FnMut(&std::collections::HashMap<(char, bool), u32>) -> bool,
    ) -> std::collections::HashMap<(char, bool), u32> {
        let mut frames = std::collections::HashMap::new();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while !done(&frames) && std::time::Instant::now() < deadline {
            // Kandydaci i stany po połączeniu – bez znaczenia.
            if let Ok((who, Out::Frame { remote, jpeg })) =
                rx.recv_timeout(std::time::Duration::from_millis(100))
            {
                assert!(jpeg.starts_with(&[0xff, 0xd8]), "klatka nie jest JPEG");
                *frames.entry((who, remote)).or_insert(0) += 1;
            }
        }
        frames
    }

    /// Rozmowa głosowa: dźwięk dochodzi w obie strony i płynie dalej (wcześniej obieg stawał po
    /// pierwszej porcji – wejście miksera w innym bin-ie nie dawało się połączyć).
    #[test]
    fn two_native_peers_connect() {
        let (a, b, rx, _) = connected_pair(false, (false, false));
        wait_until(&rx, |_| a.received_audio() > 0 && b.received_audio() > 0);
        assert!(a.received_audio() > 0, "A nie słyszy B");
        assert!(b.received_audio() > 0, "B nie słyszy A");
        let (a0, b0) = (a.received_audio(), b.received_audio());
        std::thread::sleep(std::time::Duration::from_secs(1));
        // 20 ms na porcję Opus – w sekundę kilkadziesiąt.
        assert!(a.received_audio() > a0 + 10, "dźwięk do A stanął");
        assert!(b.received_audio() > b0 + 10, "dźwięk do B stanął");
        assert_eq!(a.received_video() + b.received_video(), 0);
        a.mute(true);
        b.set_volume(0.5);
    }

    /// Rozmowa grupowa: jedna kamera daje obraz dwóm połączeniom naraz, każdy odbiorca go widzi; po wyłączeniu
    /// kamery podgląd staje.
    #[test]
    fn shared_camera_feeds_two_peers() {
        test_env();
        let previews = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let count = previews.clone();
        let camera = SharedCamera::start(
            "",
            Arc::new(move |jpeg| {
                assert!(jpeg.starts_with(&[0xff, 0xd8]));
                count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }),
        )
        .expect("kamera");
        // Para: nadawca ze wspólną kamerą i odbiorca bez własnej.
        let pair = || {
            let (tx, rx) = std::sync::mpsc::channel::<(bool, Out)>();
            let tx2 = tx.clone();
            let devices = Devices::default();
            let from = Native::start_shared(
                &[],
                true,
                true,
                &devices,
                Arc::new(move |o| {
                    let _ = tx.send((true, o));
                }),
            )
            .expect("nadawca");
            let to = Native::start_shared(
                &[],
                true,
                false,
                &devices,
                Arc::new(move |o| {
                    let _ = tx2.send((false, o));
                }),
            )
            .expect("odbiorca");
            from.offer();
            (from, to, rx)
        };
        let pairs = [pair(), pair()];
        let seen = || pairs.iter().all(|(_, to, _)| to.received_video() > 5);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while !seen() && std::time::Instant::now() < deadline {
            for (from, to, rx) in &pairs {
                while let Ok((sender, out)) = rx.recv_timeout(std::time::Duration::from_millis(10))
                {
                    let other = if sender { to } else { from };
                    match out {
                        Out::Sdp(sdp) => other.remote(&sdp, sender).unwrap(),
                        Out::Candidate { mid, line } => other.candidate(&mid, &line),
                        Out::Error(e) => panic!("{e}"),
                        _ => {}
                    }
                }
            }
        }
        assert!(seen(), "nie każdy odbiorca widzi wspólną kamerę");
        assert!(previews.load(std::sync::atomic::Ordering::Relaxed) > 0);
        camera.off(true);
        std::thread::sleep(std::time::Duration::from_millis(500));
        let still = previews.load(std::sync::atomic::Ordering::Relaxed);
        std::thread::sleep(std::time::Duration::from_millis(700));
        assert_eq!(previews.load(std::sync::atomic::Ordering::Relaxed), still);
    }

    /// Rozmowa wideo: obraz w obie strony, klatki JPEG do okna (rozmówcy i podgląd), obraz płynie.
    #[test]
    fn native_video_call_shows_both_sides() {
        let (a, b, rx, notices) = connected_pair(true, (true, true));
        assert!(notices.is_empty(), "{notices:?}");
        let frames = wait_until(&rx, |f| {
            a.received_video() > 0
                && b.received_video() > 0
                && a.received_audio() > 0
                && b.received_audio() > 0
                && [('a', true), ('b', true), ('a', false), ('b', false)]
                    .iter()
                    .all(|k| f.contains_key(k))
        });
        assert!(a.received_video() > 0, "A nie widzi B");
        assert!(b.received_video() > 0, "B nie widzi A");
        assert!(
            a.received_audio() > 0 && b.received_audio() > 0,
            "brak dźwięku"
        );
        assert_eq!(frames.len(), 4, "brak klatek do okna: {frames:?}");
        assert!(a.has_camera() && b.has_camera());
        let b0 = b.received_video();
        std::thread::sleep(std::time::Duration::from_secs(1));
        assert!(b.received_video() > b0 + 3, "obraz stanął");
        a.camera_off(true);
    }

    /// Rozmowa wideo bez kamery u B: B widzi A (obraz tylko do odbioru), A – sam dźwięk; B dostaje
    /// uwagę o braku kamery.
    #[test]
    fn native_video_call_without_camera_still_receives() {
        let (a, b, rx, notices) = connected_pair(true, (true, false));
        assert!(
            notices.iter().any(|n| n.starts_with("b:")),
            "brak uwagi o kamerze: {notices:?}"
        );
        wait_until(&rx, |_| b.received_video() > 0 && a.received_audio() > 0);
        assert!(b.received_video() > 0, "B nie widzi A");
        assert!(
            a.received_audio() > 0 && b.received_audio() > 0,
            "brak dźwięku"
        );
        assert_eq!(a.received_video(), 0);
        assert!(!b.has_camera());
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
    /// `HEJKA_CALL_RELAY=a|b|ab` – tylko przez TURN, `HEJKA_CALL_NOSTUN_B=1` – B bez STUN/TURN,
    /// `HEJKA_CALL_VIDEO=1` – rozmowa wideo (obraz próbny).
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
                omemo: None,
                login: None,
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
                let video = std::env::var_os("HEJKA_CALL_VIDEO").is_some();
                let n = Native::start(&ice, video, Arc::new(move |o| {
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
                    let v = (na.as_ref().unwrap().received_video(), nb.as_ref().unwrap().received_video());
                    w(format!("### audio a={} b={} video a={} b={}", n.0, n.1, v.0, v.1));
                    let video = std::env::var_os("HEJKA_CALL_VIDEO").is_some();
                    if n.0 > 0 && n.1 > 0 && (!video || (v.0 > 0 && v.1 > 0)) { done = true; break; }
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
                            Out::Notice(e) => w(format!("### {who} notice {e}")),
                            Out::Frame { .. } => {}
                        }
                    }
                }
                if a_on && b_on && !started {
                    started = true;
                    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                    w("### A calls B".into());
                    ha.send(Command::CallStart { call: CALL, to: bj.clone(), video: std::env::var_os("HEJKA_CALL_VIDEO").is_some() });
                }
            }
            ha.send(Command::CallHangup { call: CALL, reject: false });
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            assert!(done, "rozmowa się nie zestawiła (dziennik: HEJKA_CALL_LOG)");
        });
    }
    /// Drugi klient do scenariusza zrzutów `rozmowa-wideo` (tylko ręcznie): loguje się na serwer
    /// testowy (`HEJKA_CALL_PEER=jid:hasło`, `HEJKA_CALL_PEER_PORT`), odbiera rozmowy – ton i obraz
    /// próbny – i działa `HEJKA_CALL_PEER_SECS` sekund. Z `HEJKA_CALL_PEER_DIAL=jid` sam dzwoni (scenariusz
    /// `rozmowa-przychodzaca`): po 2 s rozmowa głosowa 1 (do odrzucenia w okienku), po jej końcu rozmowa 2,
    /// którą po 6 s rozłącza sam (okienko ma zniknąć bez odpowiedzi).
    #[test]
    #[ignore]
    fn call_answering_peer() {
        use hejka_xmpp::{Command, Config, Event, Security, Server, spawn};
        let Ok(acc) = std::env::var("HEJKA_CALL_PEER") else {
            return;
        };
        let (jid, password) = acc.split_once(':').expect("jid:hasło");
        let port: u16 = std::env::var("HEJKA_CALL_PEER_PORT")
            .unwrap()
            .parse()
            .unwrap();
        let secs: u64 = std::env::var("HEJKA_CALL_PEER_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(60);
        // SAFETY: test ręczny, sam w procesie; zmienne czyta tylko `test_audio`.
        unsafe {
            std::env::set_var("HEJKA_TEST_CALL_AUDIO", "1");
            std::env::set_var(crate::DATA_DIR_ENV, std::env::temp_dir());
        }
        let dial = std::env::var("HEJKA_CALL_PEER_DIAL").ok();
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async move {
            let (h, mut rx) = spawn(Config {
                jid: jid.into(),
                password: hejka_core::account::Secret::new(password.into()).unwrap(),
                resource: "Peer".into(),
                priority: 0,
                server: Server::Host {
                    host: "127.0.0.1".into(),
                    port,
                },
                security: Security::PlainLocal,
                network: Default::default(),
                roster: None,
                omemo: None,
                login: None,
            })
            .unwrap();
            let (tx, mut out) = tokio::sync::mpsc::unbounded_channel::<Out>();
            let mut native: Option<Native> = None;
            let (mut call, mut video) = (0u32, false);
            // Polecenia z opóźnieniem (dzwonienie, rozłączenie).
            let (sched, mut planned) = tokio::sync::mpsc::unbounded_channel::<Command>();
            let later = |secs: u64, cmd: Command| {
                let sched = sched.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(secs)).await;
                    let _ = sched.send(cmd);
                });
            };
            let end = tokio::time::sleep(std::time::Duration::from_secs(secs));
            tokio::pin!(end);
            loop {
                tokio::select! {
                    _ = &mut end => break,
                    Some(ev) = rx.recv() => match ev {
                        Event::Online { .. } => {
                            h.send(Command::SetPresence {
                                availability: hejka_core::contact::Availability::Available,
                                status: String::new(),
                            });
                            if let Some(to) = dial.clone() {
                                later(2, Command::CallStart { call: 1, to, video: false });
                            }
                        }
                        Event::CallEnded { call: 1, .. } if dial.is_some() => {
                            let to = dial.clone().unwrap_or_default();
                            later(3, Command::CallStart { call: 2, to, video: false });
                            later(9, Command::CallHangup { call: 2, reject: false });
                        }
                        Event::CallIncoming { call: c, video: v, .. } if dial.is_none() => {
                            (call, video) = (c, v);
                            h.send(Command::CallAccept { call });
                        }
                        Event::CallRemoteSdp { sdp, offer: true, .. } => {
                            let tx = tx.clone();
                            let n = Native::start(&[], video, Arc::new(move |o| {
                                let _ = tx.send(o);
                            }))
                            .unwrap();
                            n.remote(&sdp, true).unwrap();
                            native = Some(n);
                        }
                        Event::CallCandidate { mid, candidate, .. } => {
                            if let Some(n) = &native {
                                n.candidate(&mid, &candidate);
                            }
                        }
                        Event::CallEnded { .. } => native = None,
                        Event::Closed => break,
                        _ => {}
                    },
                    Some(cmd) = planned.recv() => { h.send(cmd); }
                    Some(o) = out.recv() => match o {
                        Out::Sdp(sdp) => {
                            h.send(Command::CallSdp { call, sdp });
                        }
                        Out::Candidate { mid, line } => {
                            h.send(Command::CallCandidate { call, mid, candidate: line });
                        }
                        _ => {}
                    },
                }
            }
        });
    }
}
