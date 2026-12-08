//! Pakiety protokołu GG 11: nagłówek (rodzaj i długość, little-endian), budowa pakietów
//! wysyłanych i odczyt odbieranych. Opis protokołu – dokumentacja i definicje pakietów
//! libgadu (https://github.com/wojtekka/libgadu, `packets.proto`, `include/protocol.h`);
//! kod jest własny.

use crate::proto::{self, Message, Writer};

pub const WELCOME: u32 = 0x0001;
pub const PONG: u32 = 0x0007;
pub const PING: u32 = 0x0008;
pub const LOGIN_FAILED: u32 = 0x0009;
pub const DISCONNECTING: u32 = 0x000b;
pub const LOGIN_HASH_TYPE_INVALID: u32 = 0x0016;
pub const STATUS80: u32 = 0x0036;
pub const NOTIFY_REPLY80: u32 = 0x0037;
pub const NEW_STATUS80: u32 = 0x0038;
pub const USERLIST100_REQUEST: u32 = 0x0040;
pub const USERLIST100_REPLY: u32 = 0x0041;
pub const TYPING_NOTIFICATION: u32 = 0x0059;
pub const USERLIST100_VERSION: u32 = 0x005c;
pub const NOTIFY105_FIRST: u32 = 0x0077;
pub const NOTIFY105_LAST: u32 = 0x0078;
pub const NOTIFY105_LIST_EMPTY: u32 = 0x0079;
pub const SEND_MSG110: u32 = 0x007d;
pub const RECV_MSG110: u32 = 0x007e;
pub const RECV_OWN_MSG110: u32 = 0x0082;
pub const LOGIN105: u32 = 0x0083;
pub const ACK110: u32 = 0x0086;
pub const SEND_MSG_ACK110: u32 = 0x0087;
pub const LOGIN110_OK: u32 = 0x009d;

/// Największy przyjmowany pakiet (lista kontaktów bywa duża, ale jest skompresowana).
pub const MAX_PACKET: usize = 1024 * 1024;
/// Najdłuższy opis stanu w bajtach (limit serwera).
pub const MAX_DESCRIPTION: usize = 255;

/// Wersja klienta zgłaszana serwerowi (jak w libgadu dla GG 11).
pub const CLIENT_VERSION: &str = "11.3.45.10771";
const CLIENT: &str = "GG-Phoenix/11.3.45.10771 (BUILD;WINNT_x86-msvc;rv:11.0,pl;release;standard) (OS;Windows;Windows NT 6.1)";
const FEATURES: &str =
    "avatar,StatusComments,ggaccount,edisc,music_shared,bot,fanpage,pubdir,botCaps,gifts,Gift";

/// Kody stanów GG.
pub mod status {
    pub const NOT_AVAIL: u32 = 0x0001;
    pub const AVAIL: u32 = 0x0002;
    pub const BUSY: u32 = 0x0003;
    pub const AVAIL_DESCR: u32 = 0x0004;
    pub const BUSY_DESCR: u32 = 0x0005;
    pub const BLOCKED: u32 = 0x0006;
    pub const INVISIBLE: u32 = 0x0014;
    pub const NOT_AVAIL_DESCR: u32 = 0x0015;
    pub const INVISIBLE_DESCR: u32 = 0x0016;
    pub const FFC: u32 = 0x0017;
    pub const FFC_DESCR: u32 = 0x0018;
    pub const DND: u32 = 0x0021;
    pub const DND_DESCR: u32 = 0x0022;
}

/// Rodzaj kontaktu w `NOTIFY105`: zwykły (widzimy stan) albo zablokowany.
pub const USER_NORMAL: u8 = 0x03;
pub const USER_BLOCKED: u8 = 0x04;

/// Pakiet: rodzaj i treść.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    pub kind: u32,
    pub body: Vec<u8>,
}

pub fn encode(kind: u32, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(body);
    out
}

/// Składanie pakietów z kawałków danych z gniazda.
#[derive(Default)]
pub struct Decoder {
    buf: Vec<u8>,
}

/// Pakiet dłuższy niż [`MAX_PACKET`] – połączenie trzeba zerwać.
#[derive(Debug, PartialEq, Eq)]
pub struct TooLarge;

impl Decoder {
    pub fn push(&mut self, data: &[u8]) {
        self.buf.extend_from_slice(data);
    }

    pub fn clear(&mut self) {
        self.buf.clear();
    }

    /// Następny pełny pakiet, jeśli już jest.
    pub fn next_packet(&mut self) -> Result<Option<Packet>, TooLarge> {
        if self.buf.len() < 8 {
            return Ok(None);
        }
        let kind = u32::from_le_bytes([self.buf[0], self.buf[1], self.buf[2], self.buf[3]]);
        let len = u32::from_le_bytes([self.buf[4], self.buf[5], self.buf[6], self.buf[7]]) as usize;
        if len > MAX_PACKET {
            return Err(TooLarge);
        }
        if self.buf.len() < 8 + len {
            return Ok(None);
        }
        let body = self.buf[8..8 + len].to_vec();
        self.buf.drain(..8 + len);
        Ok(Some(Packet { kind, body }))
    }
}

fn le32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// Numer w polach protobuf: bajt 0x01, długość, cyfry.
pub fn proto_uin(uin: u32) -> Vec<u8> {
    let digits = uin.to_string();
    let mut out = vec![0x01, digits.len() as u8];
    out.extend_from_slice(digits.as_bytes());
    out
}

/// Odczyt numeru z pola protobuf.
pub fn read_proto_uin(b: &[u8]) -> Option<u32> {
    let len = *b.get(1)? as usize;
    if b.len() != len + 2 || len > 10 {
        return None;
    }
    crate::contacts::parse_uin(std::str::from_utf8(&b[2..]).ok()?)
}

/// Opis przycięty do limitu bajtów na granicy znaku.
pub fn clip_description(d: &str) -> &str {
    if d.len() <= MAX_DESCRIPTION {
        return d;
    }
    let mut end = MAX_DESCRIPTION;
    while !d.is_char_boundary(end) {
        end -= 1;
    }
    &d[..end]
}

/// `WELCOME`: ziarno do skrótu hasła.
pub fn read_welcome(body: &[u8]) -> Option<u32> {
    le32(body, 0)
}

/// `LOGIN105` (protobuf `GG105Login`).
pub fn login105(uin: u32, hash: &[u8; 20], status: u32, description: &str) -> Vec<u8> {
    let mut w = Writer::default();
    w.string(1, "pl")
        .bytes(2, &proto_uin(uin))
        .bytes(3, hash)
        .varint(4, 4)
        .fixed32(5, 0x03ee_ff77)
        .fixed32(6, 0x0003_0614)
        .string(7, CLIENT)
        .fixed32(8, status & 0xff)
        .string(9, clip_description(description))
        .bytes(10, &[0, 0, 0, 0])
        .string(11, FEATURES)
        .varint(12, 0xff)
        .varint(13, 100)
        .fixed32(14, 0x7f)
        .varint(15, 0)
        .varint(17, 0);
    encode(LOGIN105, &w.0)
}

/// `NEW_STATUS80`: stan, flagi (GG 11: 0x14), długość opisu, opis i bajt zerowy.
pub fn new_status(status: u32, description: &str) -> Vec<u8> {
    let d = clip_description(description).as_bytes();
    let mut body = Vec::with_capacity(13 + d.len());
    body.extend_from_slice(&status.to_le_bytes());
    body.extend_from_slice(&0x14u32.to_le_bytes());
    body.extend_from_slice(&(d.len() as u32).to_le_bytes());
    body.extend_from_slice(d);
    body.push(0);
    encode(NEW_STATUS80, &body)
}

/// `USERLIST100_REQUEST` – pobranie listy kontaktów z serwera (format GG 10).
pub fn userlist_get() -> Vec<u8> {
    // rodzaj: GET (2), wersja 0, format GG 10 (2), stała 0x01
    encode(USERLIST100_REQUEST, &[0x02, 0, 0, 0, 0, 0x02, 0x01])
}

/// `NOTIFY105_*` – kontakty, których stany chcemy dostawać. Pakiety po ok. 2 KiB jak w GG.
pub fn notify(list: &[(u32, u8)]) -> Vec<Vec<u8>> {
    if list.is_empty() {
        return vec![encode(NOTIFY105_LIST_EMPTY, &[])];
    }
    let mut out = Vec::new();
    let mut body: Vec<u8> = Vec::new();
    for (i, (uin, kind)) in list.iter().enumerate() {
        let digits = uin.to_string();
        body.push(0x00);
        proto::put_varint(&mut body, digits.len() as u64);
        body.extend_from_slice(digits.as_bytes());
        body.push(*kind);
        let last = i + 1 == list.len();
        if body.len() > 2048 || last {
            out.push(encode(
                if last {
                    NOTIFY105_LAST
                } else {
                    NOTIFY105_FIRST
                },
                &body,
            ));
            body.clear();
        }
    }
    out
}

/// Stan kontaktu z `STATUS80` / `NOTIFY_REPLY80`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub uin: u32,
    pub status: u32,
    pub description: String,
}

const STATUS80_LEN: usize = 28;

/// Odczyt rekordów stanów (jeden w `STATUS80`, wiele w `NOTIFY_REPLY80`).
pub fn read_statuses(mut body: &[u8]) -> Vec<Status> {
    let mut out = Vec::new();
    while body.len() >= STATUS80_LEN {
        let (Some(uin), Some(status), Some(dlen)) = (le32(body, 0), le32(body, 4), le32(body, 24))
        else {
            break;
        };
        let dlen = dlen as usize;
        let Some(descr) = body.get(STATUS80_LEN..STATUS80_LEN.saturating_add(dlen)) else {
            break;
        };
        let description = String::from_utf8_lossy(descr)
            .trim_end_matches('\0')
            .to_owned();
        if uin != 0 {
            out.push(Status {
                uin,
                status,
                description,
            });
        }
        body = &body[STATUS80_LEN + dlen..];
    }
    out
}

/// Wiadomość przychodząca (`RECV_MSG110`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Incoming {
    pub sender: Option<u32>,
    pub seq: u32,
    pub time: u32,
    pub text: String,
}

pub fn read_message(body: &[u8]) -> Option<Incoming> {
    let m = Message::parse(body)?;
    let plain = m.string(5).unwrap_or_default();
    let text = if plain.is_empty() {
        m.string(6)
            .map(|h| crate::text::from_html(&h))
            .unwrap_or_default()
    } else {
        plain
    };
    Some(Incoming {
        sender: m.bytes(1).and_then(read_proto_uin),
        seq: m.int(3)? as u32,
        time: m.int(4).unwrap_or(0) as u32,
        text,
    })
}

/// `ACK110` dla wiadomości (rodzaj 1 – MSG).
pub fn ack_message(seq: u32) -> Vec<u8> {
    let mut w = Writer::default();
    w.varint(1, 1).varint(2, u64::from(seq)).varint(3, 1);
    encode(ACK110, &w.0)
}

/// `SEND_MSG110`.
pub fn send_message(to: u32, seq: u32, text: &str) -> Vec<u8> {
    let mut w = Writer::default();
    w.bytes(1, &proto_uin(to))
        .varint(2, 0x08)
        .varint(3, u64::from(seq))
        .string(5, text)
        .string(6, &crate::text::to_html(text));
    encode(SEND_MSG110, &w.0)
}

/// `TYPING_NOTIFICATION`: długość wpisanego tekstu (0 – przerwał) i numer.
pub fn typing(to: u32, length: u16) -> Vec<u8> {
    let mut body = length.to_le_bytes().to_vec();
    body.extend_from_slice(&to.to_le_bytes());
    encode(TYPING_NOTIFICATION, &body)
}

pub fn read_typing(body: &[u8]) -> Option<(u32, u16)> {
    let len = u16::from_le_bytes(body.get(0..2)?.try_into().ok()?);
    Some((le32(body, 2)?, len))
}

pub fn ping() -> Vec<u8> {
    encode(PING, &[])
}

/// Odpowiedź `USERLIST100_REPLY`: rodzaj, wersja, format i treść (skompresowana zlib).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserlistReply<'a> {
    pub kind: u8,
    pub version: u32,
    pub format: u8,
    pub data: &'a [u8],
}

pub fn read_userlist_reply(body: &[u8]) -> Option<UserlistReply<'_>> {
    if body.len() < 7 {
        return None;
    }
    Some(UserlistReply {
        kind: body[0],
        version: le32(body, 1)?,
        format: body[5],
        data: &body[7..],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoder_splits_and_limits() {
        let mut d = Decoder::default();
        let a = encode(PING, &[]);
        let b = encode(WELCOME, &[1, 2, 3, 4]);
        let mut all = a.clone();
        all.extend_from_slice(&b);
        d.push(&all[..5]);
        assert_eq!(d.next_packet(), Ok(None));
        d.push(&all[5..10]);
        assert_eq!(d.next_packet().unwrap().unwrap().kind, PING);
        assert_eq!(d.next_packet(), Ok(None));
        d.push(&all[10..]);
        let p = d.next_packet().unwrap().unwrap();
        assert_eq!(
            (p.kind, read_welcome(&p.body)),
            (WELCOME, Some(0x0403_0201))
        );
        let mut big = Decoder::default();
        big.push(&[1, 0, 0, 0, 0xff, 0xff, 0xff, 0x7f]);
        assert_eq!(big.next_packet(), Err(TooLarge));
    }

    #[test]
    fn uins_in_protobuf() {
        assert_eq!(proto_uin(123), vec![1, 3, b'1', b'2', b'3']);
        assert_eq!(read_proto_uin(&[0, 3, b'1', b'2', b'3']), Some(123));
        assert_eq!(read_proto_uin(&[0, 4, b'1', b'2', b'3']), None);
        assert_eq!(read_proto_uin(&[0, 1, b'x']), None);
    }

    #[test]
    fn login_packet_fields() {
        let p = login105(4321, &[7; 20], status::AVAIL_DESCR, "opis");
        let m = Message::parse(&p[8..]).unwrap();
        assert_eq!(m.string(1).as_deref(), Some("pl"));
        assert_eq!(m.bytes(2).and_then(read_proto_uin), Some(4321));
        assert_eq!(m.bytes(3), Some(&[7u8; 20][..]));
        assert_eq!(m.int(8), Some(u64::from(status::AVAIL_DESCR)));
        assert_eq!(m.string(9).as_deref(), Some("opis"));
        assert!(m.string(7).unwrap().contains(CLIENT_VERSION));
    }

    #[test]
    fn status_records() {
        let mut body = Vec::new();
        for (uin, st, d) in [
            (5u32, status::AVAIL_DESCR, "hej"),
            (6, status::NOT_AVAIL, ""),
        ] {
            body.extend_from_slice(&uin.to_le_bytes());
            body.extend_from_slice(&st.to_le_bytes());
            body.extend_from_slice(&[0; 16]);
            body.extend_from_slice(&(d.len() as u32).to_le_bytes());
            body.extend_from_slice(d.as_bytes());
        }
        let s = read_statuses(&body);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].description, "hej");
        assert_eq!(s[1].status, status::NOT_AVAIL);
        // Ucięty opis – rekord odrzucony, bez paniki.
        assert!(read_statuses(&body[..30]).is_empty());
    }

    #[test]
    fn descriptions_are_clipped_on_char_boundary() {
        let long = "ą".repeat(200);
        let c = clip_description(&long);
        assert!(c.len() <= MAX_DESCRIPTION && c.len().is_multiple_of(2));
        let p = new_status(status::AVAIL_DESCR, &long);
        assert_eq!(*p.last().unwrap(), 0);
    }

    #[test]
    fn notify_splits_large_lists() {
        assert_eq!(notify(&[])[0][..4], NOTIFY105_LIST_EMPTY.to_le_bytes());
        let list: Vec<(u32, u8)> = (1..=500).map(|n| (1_000_000 + n, USER_NORMAL)).collect();
        let packets = notify(&list);
        assert!(packets.len() > 1);
        let last = packets.last().unwrap();
        assert_eq!(last[..4], NOTIFY105_LAST.to_le_bytes());
        assert_eq!(packets[0][..4], NOTIFY105_FIRST.to_le_bytes());
    }

    #[test]
    fn messages_round_trip() {
        let out = send_message(77, 9, "a<b");
        let m = Message::parse(&out[8..]).unwrap();
        assert_eq!(m.string(6).as_deref(), Some("<span>a&lt;b</span>"));
        // Przychodząca tylko w XHTML (np. z telefonu).
        let mut w = Writer::default();
        w.bytes(1, &proto_uin(77))
            .varint(2, 0)
            .varint(3, 5)
            .fixed32(4, 1000)
            .string(5, "")
            .string(6, "<span>x<br>y</span>");
        let inc = read_message(&w.0).unwrap();
        assert_eq!(
            (inc.sender, inc.seq, inc.text.as_str()),
            (Some(77), 5, "x\ny")
        );
        assert!(read_message(&[0xff]).is_none());
    }
}
