//! Współczesne rozszerzenia wiadomości (część D etapu 8b, ponad wzór): znaczniki „przeczytane”
//! (XEP-0333), poprawki (XEP-0308), odpowiedzi (XEP-0461 z treścią zastępczą XEP-0428), reakcje
//! (XEP-0444) i wycofanie (XEP-0424). Każde działa tylko po włączeniu ([`Extras`]); wyłączone
//! – wiadomość jest zwykłą wiadomością z treścią (jak we wzorze), a reszta jest pomijana.
//!
//! Identyfikatory wskazywanych wiadomości to obce dane: sprawdzamy je jak stałe identyfikatory
//! (XEP-0359), reakcje – liczbę, długość i znaki.

use hejka_core::tr;
use tokio_xmpp::jid::Jid;
use tokio_xmpp::minidom::Element;
use tokio_xmpp::parsers::message::{Id, Lang, Message, MessageType};
use tokio_xmpp::parsers::receipts::Request as ReceiptRequest;
use tokio_xmpp::parsers::stanza_id::OriginId;

use super::Session;
use super::mam::valid_stable_id;
use crate::{Event, Extras, MessageExtra, Outgoing};
use hejka_core::contact;
use hejka_core::format::{Block, Span};

pub(crate) const NS_MARKERS: &str = "urn:xmpp:chat-markers:0";
pub(crate) const NS_CORRECT: &str = "urn:xmpp:message-correct:0";
pub(crate) const NS_REPLY: &str = "urn:xmpp:reply:0";
pub(crate) const NS_REACTIONS: &str = "urn:xmpp:reactions:0";
pub(crate) const NS_RETRACT: &str = "urn:xmpp:message-retract:1";
pub(super) const NS_MODERATE: &str = "urn:xmpp:message-moderate:1";
const NS_STYLING: &str = "urn:xmpp:styling:0";
/// Znaczniki obok treści (XEP-0394) – tylko odbiór.
const NS_MARKUP: &str = "urn:xmpp:markup:0";
const NS_FALLBACK: &str = "urn:xmpp:fallback:0";
const NS_HINTS: &str = "urn:xmpp:hints";

/// Najwięcej reakcji jednego nadawcy na wiadomość.
pub const MAX_REACTIONS: usize = 20;
/// Najdłuższa reakcja (bajty) – emoji z modyfikatorami mieszczą się z zapasem.
const MAX_REACTION: usize = 64;

/// Najdłuższy powód usunięcia wiadomości przez moderatora (znaki).
pub const MAX_MODERATION_REASON: usize = 300;

/// Treść zastępcza wycofania dla klientów bez XEP-0424.
const RETRACT_FALLBACK: &str =
    "Nadawca wycofał poprzednią wiadomość (Twój program tego nie obsługuje).";

impl Extras {
    /// Możliwości klienta ogłaszane rozmówcom (XEP-0030/0115) dla włączonych rozszerzeń.
    pub(crate) fn features(&self) -> impl Iterator<Item = &'static str> {
        [
            (self.markers, NS_MARKERS),
            (self.corrections, NS_CORRECT),
            (self.replies, NS_REPLY),
            (self.reactions, NS_REACTIONS),
            (self.retraction, NS_RETRACT),
            (self.styling, NS_STYLING),
        ]
        .into_iter()
        .filter_map(|(on, ns)| on.then_some(ns))
    }
}

/// Rozpoznana wiadomość specjalna (gdy jej rozszerzenie jest włączone).
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Special {
    Displayed(String),
    Corrected {
        replaces: String,
        body: String,
        styles: Vec<Span>,
    },
    Retracted(String),
    /// Usunięcie przez moderatora (XEP-0425) od kogoś innego niż pokój – zawsze pomijane; od pokoju
    /// odczytuje je [`moderation`].
    Moderated,
    Reacted {
        id: String,
        reactions: Vec<String>,
    },
}

fn child<'a>(m: &'a Message, name: &str, ns: &str) -> Option<&'a Element> {
    m.payloads.iter().find(|p| p.is(name, ns))
}

fn target(e: &Element) -> Option<String> {
    e.attr("id")
        .filter(|i| valid_stable_id(i))
        .map(str::to_owned)
}

/// Reakcja: przycięta, bez znaków sterujących, nie dłuższa niż [`MAX_REACTION`].
pub fn clean_reaction(r: &str) -> Option<String> {
    let r = r.trim();
    (!r.is_empty() && r.len() <= MAX_REACTION && !r.chars().any(char::is_control))
        .then(|| r.to_owned())
}

/// Zestaw reakcji: oczyszczony, bez powtórzeń, do [`MAX_REACTIONS`].
pub fn clean_reactions<'a>(list: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in list.into_iter().filter_map(clean_reaction) {
        if !out.contains(&r) && out.len() < MAX_REACTIONS {
            out.push(r);
        }
    }
    out
}

/// Wiadomość specjalna w `m` – tylko dla włączonych rozszerzeń.
pub(super) fn special(m: &Message, ex: &Extras) -> Option<Special> {
    if ex.markers
        && let Some(id) = child(m, "displayed", NS_MARKERS).and_then(target)
    {
        return Some(Special::Displayed(id));
    }
    if ex.retraction
        && let Some(r) = child(m, "retract", NS_RETRACT)
        && let Some(id) = target(r)
    {
        if r.get_child("moderated", NS_MODERATE).is_some() {
            return Some(Special::Moderated);
        }
        return Some(Special::Retracted(id));
    }
    if ex.reactions
        && let Some(r) = child(m, "reactions", NS_REACTIONS)
        && let Some(id) = target(r)
    {
        let reactions = clean_reactions(
            r.children()
                .filter(|c| c.is("reaction", NS_REACTIONS))
                .map(|c| c.text())
                .collect::<Vec<_>>()
                .iter()
                .map(String::as_str),
        );
        return Some(Special::Reacted { id, reactions });
    }
    if ex.corrections
        && let Some(replaces) = child(m, "replace", NS_CORRECT).and_then(target)
        && let Some((body, _)) = super::message_body(m)
    {
        let styles = styles_of(m, ex, &body);
        return Some(Special::Corrected {
            replaces,
            body,
            styles,
        });
    }
    None
}

/// Powód wycofania albo usunięcia: jeden wiersz, do [`MAX_MODERATION_REASON`] znaków; pusty – brak.
fn reason_of(e: &Element) -> String {
    [NS_RETRACT, NS_MODERATE]
        .into_iter()
        .find_map(|ns| e.get_child("reason", ns))
        .map(|r| contact::clean_text(&r.text(), MAX_MODERATION_REASON))
        .unwrap_or_default()
}

/// Usunięcie przez moderatora (XEP-0425): identyfikator nadany przez pokój i powód. Nadawcę (musi nim
/// być sam pokój) sprawdza wywołujący.
pub(super) fn moderation(m: &Message) -> Option<(String, String)> {
    let r = child(m, "retract", NS_RETRACT)?;
    r.get_child("moderated", NS_MODERATE)?;
    Some((target(r)?, reason_of(r)))
}

/// Ślad po wiadomości w archiwum pokoju (XEP-0424 §5, XEP-0425 §4).
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Tombstone {
    /// Usunął moderator – z powodem (może być pusty); `None` – wycofał nadawca.
    pub(super) moderated: Option<String>,
    /// Ślad po poprawce: identyfikator nadawcy pierwotnej wiadomości.
    pub(super) replaces: Option<String>,
}

pub(super) fn tombstone(m: &Message) -> Option<Tombstone> {
    let r = child(m, "retracted", NS_RETRACT)?;
    Some(Tombstone {
        moderated: r
            .get_child("moderated", NS_MODERATE)
            .is_some()
            .then(|| reason_of(r)),
        replaces: child(m, "replace", NS_CORRECT).and_then(target),
    })
}

/// Prośba moderatora o usunięcie wiadomości `id` (nadanego przez pokój).
pub(super) fn moderate(id: &str, reason: &str) -> Element {
    let mut e = with_id("moderate", NS_MODERATE, id);
    e.append_child(Element::builder("retract", NS_RETRACT).build());
    if !reason.is_empty() {
        e.append_child(
            Element::builder("reason", NS_MODERATE)
                .append(reason)
                .build(),
        );
    }
    e
}

/// Zakres treści zastępczej odpowiedzi (XEP-0428): początek i koniec w znakach Unicode.
fn reply_fallback(m: &Message) -> Option<(usize, usize)> {
    let fb = m
        .payloads
        .iter()
        .find(|p| p.is("fallback", NS_FALLBACK) && p.attr("for") == Some(NS_REPLY))?;
    let b = fb.get_child("body", NS_FALLBACK)?;
    let start = b.attr("start")?.parse().ok()?;
    let end = b.attr("end")?.parse().ok()?;
    (start <= end).then_some((start, end))
}

/// Zakresy z `<markup/>` (XEP-0394). Pozycje dotyczą surowej treści, więc gdy program ją zmienił (oczyszczenie,
/// odcięty cytat odpowiedzi), zakresów nie ma. Listy zostają zwykłym tekstem – znaki wyliczenia są w treści.
fn markup_of(m: &Message, body: &str) -> Option<Vec<Span>> {
    let markup = child(m, "markup", NS_MARKUP)?;
    if m.bodies.values().all(|raw| raw != body) {
        return Some(Vec::new());
    }
    let len = u32::try_from(body.chars().count()).unwrap_or(u32::MAX);
    let mut out = Vec::new();
    for e in markup.children().take(hejka_core::format::MAX_SPANS) {
        let pos = |name| e.attr(name).and_then(|v| v.parse::<u32>().ok());
        let (Some(start), Some(end)) = (pos("start"), pos("end")) else {
            continue;
        };
        if start >= end || end > len {
            continue;
        }
        let has = |name| e.get_child(name, NS_MARKUP).is_some();
        let mut span = Span {
            start,
            end,
            ..Span::default()
        };
        match e.name() {
            "span" => {
                span.bold = has("strong");
                span.italic = has("emphasis");
                span.strike = has("deleted");
                span.code = has("code");
                if !(span.bold || span.italic || span.strike || span.code) {
                    continue;
                }
            }
            "bcode" => span.block = Some(Block::Code),
            "bquote" => span.block = Some(Block::Quote),
            _ => continue,
        }
        out.push(span);
    }
    out.sort_by_key(|s| (s.start, s.end));
    Some(out)
}

/// Zakresy stylów oczyszczonej treści `body`: znaczniki nadawcy (XEP-0394), a bez nich – znaki w treści (XEP-0393),
/// które nadawca może wyłączyć (`<unstyled/>`).
fn styles_of(m: &Message, ex: &Extras, body: &str) -> Vec<Span> {
    if !ex.styling {
        return Vec::new();
    }
    if let Some(spans) = markup_of(m, body) {
        return spans;
    }
    if child(m, "unstyled", NS_STYLING).is_some() {
        return Vec::new();
    }
    hejka_core::format::from_styling(body)
}

/// Dodatkowe dane wiadomości i jej treść (z odpowiedzią – bez cytatu zastępczego).
pub(super) fn extra_of(m: &Message, ex: &Extras) -> (MessageExtra, Option<(String, bool)>) {
    let (mut extra, body) = reply_of(m, ex);
    if let Some((body, _)) = &body {
        extra.styles = styles_of(m, ex, body);
    }
    (extra, body)
}

fn reply_of(m: &Message, ex: &Extras) -> (MessageExtra, Option<(String, bool)>) {
    let mut extra = MessageExtra {
        markable: ex.markers && child(m, "markable", NS_MARKERS).is_some(),
        reply_to: String::new(),
        ..Default::default()
    };
    if ex.replies
        && let Some(id) = child(m, "reply", NS_REPLY).and_then(target)
    {
        extra.reply_to = id;
        if let Some((start, end)) = reply_fallback(m)
            && let Some((_, raw)) = m.get_best_body(vec!["pl", ""])
        {
            let rest: String = raw
                .chars()
                .take(start)
                .chain(raw.chars().skip(end))
                .collect();
            let (body, truncated) = contact::clean_message(&rest);
            if !body.trim().is_empty() {
                let cut: String = raw
                    .chars()
                    .skip(start)
                    .take(end.saturating_sub(start))
                    .collect();
                extra.reply_text = unquoted(&cut);
                return (extra, Some((body, truncated)));
            }
        }
    }
    (extra, super::message_body(m))
}

/// Treść cytatu zastępczego bez znaków „> ”, do [`MAX_REPLY_TEXT`] znaków.
fn unquoted(cut: &str) -> String {
    let lines: Vec<&str> = cut
        .lines()
        .map(|l| l.strip_prefix('>').unwrap_or(l).trim())
        .filter(|l| !l.is_empty())
        .collect();
    let text: String = lines.join("\n").chars().take(MAX_REPLY_TEXT).collect();
    contact::clean_message(&text).0
}

/// Najdłuższa treść cytatu zastępczego ([`MessageExtra::reply_text`], znaki).
const MAX_REPLY_TEXT: usize = 200;

fn hint_store() -> Element {
    Element::builder("store", NS_HINTS).build()
}

fn with_id(name: &str, ns: &str, id: &str) -> Element {
    Element::builder(name, ns)
        .attr(tokio_xmpp::minidom::rxml::xml_ncname!("id").into(), id)
        .build()
}

/// Cytat zastępczy odpowiedzi: każdy wiersz z „> ”, do 3 wierszy i 200 znaków.
fn quote_text(quote: &str) -> String {
    let short: String = quote.chars().take(200).collect();
    let mut out = String::new();
    for line in short.lines().take(3) {
        out.push_str("> ");
        out.push_str(line);
        out.push('\n');
    }
    out
}

impl Session {
    /// Włączone rozszerzenia: możliwości klienta od nowa, nowa obecność z nowym skrótem.
    pub(super) async fn set_extras(&mut self, ex: Extras) {
        if self.extras == ex {
            return;
        }
        self.extras = ex;
        self.refresh_caps().await;
    }

    /// Możliwości klienta zmienione: nowy skrót caps i – po połączeniu – nowa obecność.
    pub(super) async fn refresh_caps(&mut self) {
        self.caps_ver = super::files::caps_ver(
            "client",
            super::services::client_type(),
            "Hejka IM",
            &self.features(),
        );
        if self.online
            && self
                .presence_sent
                .load(std::sync::atomic::Ordering::Relaxed)
        {
            self.send_presence().await;
        }
    }

    /// Wszystkie ogłaszane możliwości klienta.
    pub(crate) fn features(&self) -> Vec<String> {
        let mut f: Vec<String> = super::services::FEATURES
            .iter()
            .chain(self.extras.features().collect::<Vec<_>>().iter())
            .map(|x| (*x).to_owned())
            .collect();
        f.extend(self.plugin_ns.iter().cloned());
        f
    }

    /// Wiadomość specjalna od rozmówcy (`incoming`) albo kopia własnej z innego połączenia.
    /// `true` – obsłużona (nie jest zwykłą wiadomością).
    pub(super) fn special_in(&self, m: &Message, peer: &str, incoming: bool) -> bool {
        let Some(sp) = special(m, &self.extras) else {
            return false;
        };
        let peer = peer.to_owned();
        match sp {
            Special::Displayed(id) => {
                // Własny znacznik z innego połączenia: przeczytane na innym urządzeniu zgłasza XEP-0490.
                if incoming {
                    self.emit(Event::Displayed { from: peer, id });
                }
            }
            Special::Corrected {
                replaces,
                body,
                styles,
            } => self.emit(Event::Corrected {
                peer,
                incoming,
                replaces,
                body,
                styles,
            }),
            Special::Retracted(id) => self.emit(Event::Retracted { peer, incoming, id }),
            Special::Moderated => {} // poza pokojem nie ma moderatorów
            Special::Reacted { id, reactions } => self.emit(Event::Reacted {
                peer,
                incoming,
                id,
                reactions,
            }),
        }
        true
    }

    /// Wysłanie wiadomości rozszerzonej (polecenie aplikacji – dane sprawdzane tutaj).
    pub(super) async fn send_extra(&mut self, to: &str, id: Option<String>, kind: Outgoing) {
        let Ok(to) = to.trim().parse::<Jid>() else {
            return self.emit(Event::Error(tr!("Nieprawidłowy adres odbiorcy")));
        };
        if !self.online && !self.suspended {
            return self.emit(Event::Error(tr!(
                "Brak połączenia – wiadomość nie została wysłana"
            )));
        }
        let room = to
            .resource()
            .is_none()
            .then(|| to.to_bare())
            .filter(|r| self.rooms.contains_key(r));
        let (kind, reply_addr) = match &room {
            Some(r) => match self.room_outgoing(r, kind) {
                Some(x) => x,
                None => return,
            },
            None => (kind, to.clone()),
        };
        let valid = |t: &str| valid_stable_id(t);
        let mut payloads = Vec::new();
        let body = match kind {
            Outgoing::Reply {
                body,
                reply_to,
                quote,
            } => {
                if !self.extras.replies || !valid(&reply_to) {
                    return;
                }
                let quote = quote_text(&contact::clean_message(&quote).0);
                let end = quote.chars().count();
                payloads.push(
                    Element::builder("reply", NS_REPLY)
                        .attr(
                            tokio_xmpp::minidom::rxml::xml_ncname!("to").into(),
                            reply_addr.to_string(),
                        )
                        .attr(
                            tokio_xmpp::minidom::rxml::xml_ncname!("id").into(),
                            reply_to,
                        )
                        .build(),
                );
                payloads.push(
                    Element::builder("fallback", NS_FALLBACK)
                        .attr(
                            tokio_xmpp::minidom::rxml::xml_ncname!("for").into(),
                            NS_REPLY,
                        )
                        .append(
                            Element::builder("body", NS_FALLBACK)
                                .attr(tokio_xmpp::minidom::rxml::xml_ncname!("start").into(), "0")
                                .attr(
                                    tokio_xmpp::minidom::rxml::xml_ncname!("end").into(),
                                    end.to_string(),
                                ),
                        )
                        .build(),
                );
                Some(format!("{quote}{body}"))
            }
            Outgoing::Correction { body, replaces } => {
                if !self.extras.corrections || !valid(&replaces) {
                    return;
                }
                payloads.push(with_id("replace", NS_CORRECT, &replaces));
                Some(body)
            }
            Outgoing::Retraction { target } => {
                if !self.extras.retraction || !valid(&target) {
                    return;
                }
                payloads.push(with_id("retract", NS_RETRACT, &target));
                payloads.push(
                    Element::builder("fallback", NS_FALLBACK)
                        .attr(
                            tokio_xmpp::minidom::rxml::xml_ncname!("for").into(),
                            NS_RETRACT,
                        )
                        .build(),
                );
                payloads.push(hint_store());
                Some(RETRACT_FALLBACK.to_owned())
            }
            Outgoing::Reactions { target, reactions } => {
                if !self.extras.reactions || !valid(&target) {
                    return;
                }
                let mut r = Element::builder("reactions", NS_REACTIONS)
                    .attr(tokio_xmpp::minidom::rxml::xml_ncname!("id").into(), target)
                    .build();
                for x in clean_reactions(reactions.iter().map(String::as_str)) {
                    r.append_child(Element::builder("reaction", NS_REACTIONS).append(x).build());
                }
                payloads.push(r);
                payloads.push(hint_store());
                None
            }
            Outgoing::Displayed { target } => {
                if !self.extras.markers || !valid(&target) {
                    return;
                }
                payloads.push(with_id("displayed", NS_MARKERS, &target));
                payloads.push(hint_store());
                None
            }
        };
        let type_ = match room {
            Some(_) => MessageType::Groupchat,
            None => MessageType::Chat,
        };
        let mut msg = Message::new_with_type(type_, Some(to));
        if let Some(body) = body {
            let (body, truncated) = contact::clean_message(&body);
            if body.trim().is_empty() || truncated {
                return self.emit(Event::Error(tr!("Pusta albo za długa wiadomość")));
            }
            msg = msg.with_body(Lang(String::new()), body);
            if self.extras.markers && room.is_none() {
                payloads.push(Element::builder("markable", NS_MARKERS).build());
            }
        }
        if let Some(id) = id.filter(|i| crate::valid_message_id(i)) {
            msg.id = Some(Id(id.clone()));
            if !msg.bodies.is_empty() && room.is_none() {
                msg.payloads.push(ReceiptRequest.into());
            }
            msg.payloads.push(OriginId { id }.into());
        }
        msg.payloads.extend(payloads);
        if let Some(room) = room {
            return self.room_send(&room, msg).await;
        }
        if msg.bodies.is_empty() {
            self.send(msg).await;
        } else {
            self.send_tracked(msg).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(xml: &str) -> Message {
        let e: Element = format!(
            "<message xmlns='jabber:client' type='chat' from='ola@x/Dom' id='m2'>{xml}</message>"
        )
        .parse()
        .unwrap();
        Message::try_from(e).unwrap()
    }

    const ALL: Extras = Extras {
        markers: true,
        corrections: true,
        replies: true,
        reactions: true,
        retraction: true,
        styling: true,
    };

    #[test]
    fn markup_beats_styling_and_is_checked() {
        let styles = |body: &str, markup: &str| {
            let m = msg(&format!(
                "<body>{body}</body><markup xmlns='{NS_MARKUP}'>{markup}</markup>"
            ));
            extra_of(&m, &ALL).0.styles
        };
        let s = styles(
            "żółw i *kod*",
            "<span start='0' end='4'><strong/><emphasis/></span><span start='7' end='12'><code/></span>",
        );
        assert_eq!(s.len(), 2, "znaki `*` nie są już formatowaniem");
        assert!(s[0].bold && s[0].italic && (s[0].start, s[0].end) == (0, 4));
        assert!(s[1].code && (s[1].start, s[1].end) == (7, 12));
        let s = styles("cytat", "<bquote start='0' end='5'/>");
        assert_eq!(s[0].block, Some(Block::Quote));
        // Poza treścią, odwrócone, bez pozycji, nieznany styl – pominięte.
        for bad in [
            "<span start='0' end='9'><code/></span>",
            "<span start='3' end='1'><code/></span>",
            "<span end='1'><code/></span>",
            "<span start='-1' end='1'><code/></span>",
            "<span start='0' end='1'><blink/></span>",
        ] {
            assert!(styles("cytat", bad).is_empty(), "{bad}");
        }
        let many = "<span start='0' end='1'><code/></span>".repeat(400);
        assert_eq!(styles("cytat", &many).len(), hejka_core::format::MAX_SPANS);
        // Odcięty cytat odpowiedzi przesunąłby pozycje – bez zakresów.
        let m = msg(&format!(
            "<body>&gt; a\nbc</body><reply xmlns='{NS_REPLY}' id='m1'/>\
             <fallback xmlns='{NS_FALLBACK}' for='{NS_REPLY}'><body start='0' end='4'/></fallback>\
             <markup xmlns='{NS_MARKUP}'><span start='4' end='5'><code/></span></markup>"
        ));
        assert!(extra_of(&m, &ALL).0.styles.is_empty());
    }

    #[test]
    fn styling_follows_option_and_unstyled() {
        let bold = |xml: &str, ex: &Extras| {
            let (extra, body) = extra_of(&msg(xml), ex);
            (extra.styles.iter().any(|s| s.bold), body.unwrap().0)
        };
        let xml = "<body>*ważne*</body>";
        assert_eq!(bold(xml, &ALL), (true, "*ważne*".into()));
        let off = Extras {
            styling: false,
            ..ALL
        };
        assert!(!bold(xml, &off).0);
        let plain = format!("{xml}<unstyled xmlns='{NS_STYLING}'/>");
        assert!(!bold(&plain, &ALL).0);
        assert!(
            ALL.features().any(|f| f == NS_STYLING) && !off.features().any(|f| f == NS_STYLING)
        );
        // Poprawka i odpowiedź: zakresy liczone od treści, którą pokazuje program.
        let m = msg(&format!("{xml}<replace xmlns='{NS_CORRECT}' id='m1'/>"));
        assert!(
            matches!(special(&m, &ALL), Some(Special::Corrected { styles, .. }) if styles.len() == 3)
        );
        let m = msg(&format!(
            "<body>&gt; a\n*b*</body><reply xmlns='{NS_REPLY}' id='m1'/>\
             <fallback xmlns='{NS_FALLBACK}' for='{NS_REPLY}'><body start='0' end='4'/></fallback>"
        ));
        let (extra, body) = extra_of(&m, &ALL);
        assert_eq!(body.unwrap().0, "*b*");
        assert!(
            extra
                .styles
                .iter()
                .any(|s| s.bold && (s.start, s.end) == (0, 3))
        );
        assert!(extra.styles.iter().all(|s| s.block.is_none()));
    }

    #[test]
    fn moderation_and_tombstones() {
        let by = format!("<moderated xmlns='{NS_MODERATE}'/>");
        let long = "x".repeat(MAX_MODERATION_REASON + 5);
        let m = msg(&format!(
            "<retract xmlns='{NS_RETRACT}' id='s1'>{by}<reason>a\nb{long}</reason></retract>"
        ));
        let (id, reason) = moderation(&m).unwrap();
        assert_eq!((id.as_str(), &reason[..4]), ("s1", "a bx"));
        assert_eq!(reason.len(), MAX_MODERATION_REASON);
        // Poza pokojem – nie wycofanie nadawcy, tylko nic.
        assert_eq!(special(&m, &ALL), Some(Special::Moderated));
        for bad in [
            format!("<retract xmlns='{NS_RETRACT}' id='s1'/>"),
            format!("<retract xmlns='{NS_RETRACT}'>{by}</retract>"),
            format!("<retract xmlns='{NS_RETRACT}' id='z ł'>{by}</retract>"),
        ] {
            assert_eq!(moderation(&msg(&bad)), None);
        }
        let m = msg(&format!(
            "<replace xmlns='{NS_CORRECT}' id='m1'/><retracted xmlns='{NS_RETRACT}'>{by}</retracted>"
        ));
        let want = Tombstone {
            moderated: Some(String::new()),
            replaces: Some("m1".into()),
        };
        assert_eq!(tombstone(&m), Some(want));
        let m = msg(&format!("<retracted xmlns='{NS_RETRACT}'/>"));
        assert_eq!(tombstone(&m).unwrap().moderated, None);
    }

    #[test]
    fn specials_only_when_enabled() {
        let m = msg(&format!("<displayed xmlns='{NS_MARKERS}' id='m1'/>"));
        assert_eq!(special(&m, &ALL), Some(Special::Displayed("m1".into())));
        assert_eq!(special(&m, &Extras::default()), None);
        let m = msg(&format!(
            "<body>poprawione</body><replace xmlns='{NS_CORRECT}' id='m1'/>"
        ));
        assert_eq!(
            special(&m, &ALL),
            Some(Special::Corrected {
                replaces: "m1".into(),
                body: "poprawione".into(),
                styles: Vec::new(),
            })
        );
        // Wyłączone – zwykła wiadomość z treścią (jak we wzorze).
        assert_eq!(special(&m, &Extras::default()), None);
        let m = msg(&format!(
            "<reactions xmlns='{NS_REACTIONS}' id='m1'><reaction>👍</reaction>\
             <reaction>👍</reaction><reaction> </reaction><reaction>❤️</reaction></reactions>"
        ));
        assert_eq!(
            special(&m, &ALL),
            Some(Special::Reacted {
                id: "m1".into(),
                reactions: vec!["👍".into(), "❤️".into()]
            })
        );
        let m = msg(&format!(
            "<body>wycofane</body><retract xmlns='{NS_RETRACT}' id='m1'/>"
        ));
        assert_eq!(special(&m, &ALL), Some(Special::Retracted("m1".into())));
        // Bez identyfikatora – nic.
        let m = msg(&format!("<retract xmlns='{NS_RETRACT}'/>"));
        assert_eq!(special(&m, &ALL), None);
    }

    #[test]
    fn reply_fallback_is_cut_from_body() {
        let m = msg(&format!(
            "<body>&gt; cześć\nja też</body><reply xmlns='{NS_REPLY}' id='m1'/>\
             <fallback xmlns='{NS_FALLBACK}' for='{NS_REPLY}'><body start='0' end='8'/></fallback>\
             <markable xmlns='{NS_MARKERS}'/>"
        ));
        let (extra, body) = extra_of(&m, &ALL);
        assert_eq!(extra.reply_to, "m1");
        assert!(!extra.reply_text.is_empty() && !extra.reply_text.contains('>'));
        assert!(extra.markable);
        assert_eq!(body.unwrap().0, "ja też");
        // Wyłączone – treść w całości, bez odpowiedzi.
        let (extra, body) = extra_of(&m, &Extras::default());
        assert_eq!(extra, MessageExtra::default());
        assert_eq!(body.unwrap().0, "> cześć\nja też");
        // Zakres poza treścią – cała treść zastępcza znika, zostaje pełna treść.
        let m = msg(&format!(
            "<body>&gt; x</body><reply xmlns='{NS_REPLY}' id='m1'/>\
             <fallback xmlns='{NS_FALLBACK}' for='{NS_REPLY}'><body start='0' end='99'/></fallback>"
        ));
        assert_eq!(extra_of(&m, &ALL).1.unwrap().0, "> x");
    }

    #[test]
    fn reactions_and_quote_limits() {
        let many: Vec<String> = (0..30).map(|i| i.to_string()).collect();
        assert_eq!(
            clean_reactions(many.iter().map(String::as_str)).len(),
            MAX_REACTIONS
        );
        assert_eq!(clean_reaction(&"x".repeat(65)), None);
        assert_eq!(clean_reaction("a\u{7}"), None);
        assert_eq!(quote_text("a\nb\nc\nd"), "> a\n> b\n> c\n");
    }
}
