//! Szyfrowanie OMEMO 0.3 (XEP-0384 w wersji `eu.siacs.conversations.axolotl` – ta, której używają
//! Conversations, Gajim i Dino) na libsignal. Skrzynka nie zna XMPP: dostaje i oddaje proste
//! struktury ([`Bundle`], [`Encrypted`]), a sesja `hejka-xmpp` zamienia je na strofy.
//!
//! - Klucze urządzenia: tożsamość (Curve25519), podpisany klucz wstępny, 100 jednorazowych kluczy
//!   wstępnych (zużyty – od razu zastąpiony nowym; wtedy [`Decrypted::bundle_changed`]).
//! - Treść: AES-128-GCM, losowy klucz 16 B i wektor 12 B; klucz z doklejonym znacznikiem (32 B)
//!   szyfrowany sesją Signal osobno dla każdego urządzenia (jak Conversations). Przy odbiorze
//!   także starszy układ: wektor 16 B, klucz 16 B ze znacznikiem w treści.
//! - Zaufanie: „ufaj, dopóki nie sprawdzisz” (BTBV, jak Conversations): nowe urządzenie jest
//!   zaufane, dopóki kontakt nie ma żadnego urządzenia oznaczonego jako sprawdzone; urządzenie
//!   odrzucone nie dostaje wiadomości, a jego wiadomości są oznaczone jako niezaufane.
//! - Stan (klucze, sesje, znane tożsamości) zapisuje wołający: [`Omemo::save`] / [`Omemo::load`].
//!
//! libsignal ma asynchroniczne magazyny bez `Send`; tutejsze są w pamięci i nigdy nie czekają,
//! więc każde wywołanie kończy się w `block_on` – API jest synchroniczne i `Send`.

use std::collections::BTreeMap;
use std::time::SystemTime;

use aes_gcm::aead::consts::U16;
use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes128Gcm, AesGcm, Nonce, aes::Aes128};
use futures::executor::block_on;
use libsignal_protocol::{
    CiphertextMessage, DeviceId, Direction, GenericSignedPreKey, IdentityChange, IdentityKey,
    IdentityKeyPair, IdentityKeyStore, KeyPair, KyberPreKeyId, KyberPreKeyRecord, KyberPreKeyStore,
    PreKeyBundle, PreKeyId, PreKeyRecord, PreKeySignalMessage, PreKeyStore, ProtocolAddress,
    PublicKey, SessionRecord, SessionStore, SignalMessage, SignalProtocolError, SignedPreKeyId,
    SignedPreKeyRecord, SignedPreKeyStore, Timestamp, UsePQRatchet,
};
use rand::{Rng, RngCore};
use serde::{Deserialize, Serialize};

/// Oznacza tekst dla `tools/i18n.py` (jak `hejka_core::tr_mark!`; ta skrzynka nie zależy od `hejka-core`).
/// Tłumaczy go ten, kto pokazuje błąd: `hejka_core::i18n::tr(&błąd.to_string())`.
macro_rules! tr_mark {
    ($text:literal) => {
        $text
    };
}

pub mod file;

/// Ile jednorazowych kluczy wstępnych publikujemy (XEP-0384 0.3: co najmniej 20; Conversations – 100).
pub const PREKEYS: usize = 100;
/// Najwięcej urządzeń jednego adresu, dla których szyfrujemy (ochrona przed rozdętą listą).
pub const MAX_DEVICES: usize = 32;
/// Najwięcej znanych tożsamości i sesji w stanie (stare wypadają – zob. [`Omemo::forget`]).
const MAX_PEERS: usize = 4096;
/// Najdłuższa treść do odszyfrowania (strofy i tak mają limit serwera).
pub const MAX_PAYLOAD: usize = 256 * 1024;
/// Długość wektora AES-GCM przy wysyłaniu (Conversations od 2018 r.).
const IV_LEN: usize = 12;

type Aes128Gcm16 = AesGcm<Aes128, U16>;

/// Błąd OMEMO (bez kluczy i treści w opisie).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Wiadomość już odszyfrowana (np. powtórzona przez archiwum serwera).
    Duplicate,
    /// Wiadomość nie ma klucza dla tego urządzenia.
    NotForUs,
    Other(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Duplicate => f.write_str(tr_mark!("Wiadomość została już odszyfrowana")),
            Error::NotForUs => f.write_str(tr_mark!(
                "Wiadomość nie jest zaszyfrowana dla tego urządzenia"
            )),
            Error::Other(s) => f.write_str(s),
        }
    }
}

impl std::error::Error for Error {}

impl From<SignalProtocolError> for Error {
    fn from(e: SignalProtocolError) -> Self {
        match e {
            SignalProtocolError::DuplicatedMessage(..) => Error::Duplicate,
            e => Error::Other(format!("Signal: {e}")),
        }
    }
}

type Result<T> = std::result::Result<T, Error>;

fn err(s: &str) -> Error {
    Error::Other(s.to_owned())
}

/// Pakiet kluczy urządzenia (węzeł PEP `…axolotl.bundles:<urządzenie>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bundle {
    pub signed_pre_key_id: u32,
    /// Klucze publiczne w zapisie Signal (33 B, z bajtem typu 0x05).
    pub signed_pre_key: Vec<u8>,
    pub signature: Vec<u8>,
    pub identity_key: Vec<u8>,
    pub pre_keys: Vec<(u32, Vec<u8>)>,
}

/// Klucz treści dla jednego urządzenia.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    pub rid: u32,
    /// Wiadomość wstępna (zakłada sesję).
    pub prekey: bool,
    pub data: Vec<u8>,
}

/// Zaszyfrowana wiadomość (`<encrypted>`); bez treści – wymiana kluczy (np. domknięcie sesji).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Encrypted {
    pub sid: u32,
    pub keys: Vec<Key>,
    pub iv: Vec<u8>,
    pub payload: Option<Vec<u8>>,
}

/// Wynik odszyfrowania.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decrypted {
    /// Treść; `None` – wiadomość bez treści (wymiana kluczy).
    pub plaintext: Option<Vec<u8>>,
    /// Urządzenie nadawcy jest zaufane (zob. zasady w opisie skrzynki).
    pub trusted: bool,
    /// Odcisk klucza urządzenia nadawcy.
    pub fingerprint: String,
    /// Zużyto klucz wstępny – pakiet kluczy trzeba opublikować ponownie.
    pub bundle_changed: bool,
}

/// Zaufanie do urządzenia.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Trust {
    /// Niesprawdzone – zaufane według BTBV, dopóki kontakt nie ma sprawdzonego urządzenia.
    #[default]
    Undecided,
    /// Odcisk sprawdzony przez użytkownika.
    Verified,
    /// Odrzucone przez użytkownika.
    Untrusted,
}

/// Znane urządzenie kontaktu (albo własne inne).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeviceInfo {
    pub device: u32,
    pub fingerprint: String,
    pub trust: Trust,
    /// Zaufane według zasad (dostaje wiadomości).
    pub trusted: bool,
    pub session: bool,
}

mod b64 {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&STANDARD.encode(v))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        let s = String::deserialize(d)?;
        STANDARD.decode(s).map_err(serde::de::Error::custom)
    }
}

mod b64map {
    use std::collections::BTreeMap;

    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<K: Serialize + Ord, S: Serializer>(
        v: &BTreeMap<K, Vec<u8>>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        let m: BTreeMap<&K, String> = v.iter().map(|(k, b)| (k, STANDARD.encode(b))).collect();
        m.serialize(s)
    }

    pub fn deserialize<'de, K: Deserialize<'de> + Ord, D: Deserializer<'de>>(
        d: D,
    ) -> Result<BTreeMap<K, Vec<u8>>, D::Error> {
        let m = BTreeMap::<K, String>::deserialize(d)?;
        m.into_iter()
            .map(|(k, s)| {
                STANDARD
                    .decode(s)
                    .map(|b| (k, b))
                    .map_err(serde::de::Error::custom)
            })
            .collect()
    }
}

/// Znana tożsamość urządzenia.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Known {
    #[serde(with = "b64")]
    key: Vec<u8>,
    #[serde(default)]
    trust: Trust,
}

/// Zapisywany stan urządzenia. Klucze adresów: „jid#urządzenie”.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct State {
    version: u32,
    device_id: u32,
    registration_id: u32,
    #[serde(with = "b64")]
    identity: Vec<u8>,
    signed_pre_key_id: u32,
    #[serde(with = "b64map")]
    signed_pre_keys: BTreeMap<u32, Vec<u8>>,
    #[serde(with = "b64map")]
    pre_keys: BTreeMap<u32, Vec<u8>>,
    next_pre_key_id: u32,
    #[serde(with = "b64map")]
    sessions: BTreeMap<String, Vec<u8>>,
    identities: BTreeMap<String, Known>,
}

fn addr_key(a: &ProtocolAddress) -> String {
    format!("{}#{}", a.name(), u32::from(a.device_id()))
}

fn address(jid: &str, device: u32) -> ProtocolAddress {
    ProtocolAddress::new(jid.to_owned(), DeviceId::from(device))
}

// ---------------------------------------------------------------- magazyny libsignal

struct Identities<'a> {
    pair: &'a IdentityKeyPair,
    registration_id: u32,
    known: &'a mut BTreeMap<String, Known>,
}

#[async_trait::async_trait(?Send)]
impl IdentityKeyStore for Identities<'_> {
    async fn get_identity_key_pair(
        &self,
    ) -> std::result::Result<IdentityKeyPair, SignalProtocolError> {
        Ok(*self.pair)
    }

    async fn get_local_registration_id(&self) -> std::result::Result<u32, SignalProtocolError> {
        Ok(self.registration_id)
    }

    async fn save_identity(
        &mut self,
        address: &ProtocolAddress,
        identity: &IdentityKey,
    ) -> std::result::Result<IdentityChange, SignalProtocolError> {
        let key = identity.serialize().to_vec();
        let k = addr_key(address);
        let changed = match self.known.get(&k) {
            Some(old) if old.key == key => false,
            Some(_) => true,
            None => false,
        };
        // Nowy klucz pod tym samym numerem urządzenia – zaufanie od nowa.
        if changed || !self.known.contains_key(&k) {
            self.known.insert(
                k,
                Known {
                    key,
                    trust: Trust::Undecided,
                },
            );
        }
        Ok(IdentityChange::from_changed(changed))
    }

    async fn is_trusted_identity(
        &self,
        address: &ProtocolAddress,
        identity: &IdentityKey,
        _direction: Direction,
    ) -> std::result::Result<bool, SignalProtocolError> {
        // Odrzucone urządzenie z tym samym kluczem – bez sesji; reszta (BTBV) rozstrzyga się
        // przy wyborze adresatów i oznaczaniu odebranych wiadomości.
        Ok(!self
            .known
            .get(&addr_key(address))
            .is_some_and(|k| k.trust == Trust::Untrusted && k.key == identity.serialize().as_ref()))
    }

    async fn get_identity(
        &self,
        address: &ProtocolAddress,
    ) -> std::result::Result<Option<IdentityKey>, SignalProtocolError> {
        match self.known.get(&addr_key(address)) {
            Some(k) => Ok(Some(IdentityKey::try_from(k.key.as_slice())?)),
            None => Ok(None),
        }
    }
}

struct Sessions<'a>(&'a mut BTreeMap<String, Vec<u8>>);

#[async_trait::async_trait(?Send)]
impl SessionStore for Sessions<'_> {
    async fn load_session(
        &self,
        address: &ProtocolAddress,
    ) -> std::result::Result<Option<SessionRecord>, SignalProtocolError> {
        self.0
            .get(&addr_key(address))
            .map(|b| SessionRecord::deserialize(b))
            .transpose()
    }

    async fn store_session(
        &mut self,
        address: &ProtocolAddress,
        record: &SessionRecord,
    ) -> std::result::Result<(), SignalProtocolError> {
        self.0.insert(addr_key(address), record.serialize()?);
        Ok(())
    }
}

struct PreKeys<'a>(&'a mut BTreeMap<u32, Vec<u8>>);

#[async_trait::async_trait(?Send)]
impl PreKeyStore for PreKeys<'_> {
    async fn get_pre_key(
        &self,
        id: PreKeyId,
    ) -> std::result::Result<PreKeyRecord, SignalProtocolError> {
        let b = self
            .0
            .get(&u32::from(id))
            .ok_or(SignalProtocolError::InvalidPreKeyId)?;
        PreKeyRecord::deserialize(b)
    }

    async fn save_pre_key(
        &mut self,
        id: PreKeyId,
        record: &PreKeyRecord,
    ) -> std::result::Result<(), SignalProtocolError> {
        self.0.insert(id.into(), record.serialize()?);
        Ok(())
    }

    async fn remove_pre_key(
        &mut self,
        id: PreKeyId,
    ) -> std::result::Result<(), SignalProtocolError> {
        self.0.remove(&u32::from(id));
        Ok(())
    }
}

struct SignedPreKeys<'a>(&'a mut BTreeMap<u32, Vec<u8>>);

#[async_trait::async_trait(?Send)]
impl SignedPreKeyStore for SignedPreKeys<'_> {
    async fn get_signed_pre_key(
        &self,
        id: SignedPreKeyId,
    ) -> std::result::Result<SignedPreKeyRecord, SignalProtocolError> {
        let b = self
            .0
            .get(&u32::from(id))
            .ok_or(SignalProtocolError::InvalidSignedPreKeyId)?;
        SignedPreKeyRecord::deserialize(b)
    }

    async fn save_signed_pre_key(
        &mut self,
        id: SignedPreKeyId,
        record: &SignedPreKeyRecord,
    ) -> std::result::Result<(), SignalProtocolError> {
        self.0.insert(id.into(), record.serialize()?);
        Ok(())
    }
}

/// OMEMO 0.3 nie zna kluczy Kyber – magazyn zawsze pusty.
struct NoKyber;

#[async_trait::async_trait(?Send)]
impl KyberPreKeyStore for NoKyber {
    async fn get_kyber_pre_key(
        &self,
        _id: KyberPreKeyId,
    ) -> std::result::Result<KyberPreKeyRecord, SignalProtocolError> {
        Err(SignalProtocolError::InvalidKyberPreKeyId)
    }

    async fn save_kyber_pre_key(
        &mut self,
        _id: KyberPreKeyId,
        _record: &KyberPreKeyRecord,
    ) -> std::result::Result<(), SignalProtocolError> {
        Ok(())
    }

    async fn mark_kyber_pre_key_used(
        &mut self,
        _id: KyberPreKeyId,
    ) -> std::result::Result<(), SignalProtocolError> {
        Ok(())
    }
}

// ---------------------------------------------------------------- urządzenie

/// Odcisk klucza tożsamości jak w Conversations: 32 bajty klucza (bez bajtu typu) szesnastkowo,
/// w grupach po 8 znaków.
pub fn fingerprint(identity_key: &[u8]) -> String {
    let raw = identity_key.strip_prefix(&[0x05]).unwrap_or(identity_key);
    let hex: String = raw.iter().map(|b| format!("{b:02x}")).collect();
    hex.as_bytes()
        .chunks(8)
        .map(|c| std::str::from_utf8(c).unwrap_or_default())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Urządzenie OMEMO tego konta.
pub struct Omemo {
    state: State,
    pair: IdentityKeyPair,
}

impl std::fmt::Debug for Omemo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Bez kluczy w logach.
        f.debug_struct("Omemo")
            .field("device_id", &self.state.device_id)
            .finish_non_exhaustive()
    }
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl Omemo {
    /// Nowe urządzenie: losowy numer (1…2³¹−1), tożsamość, podpisany klucz i klucze wstępne.
    pub fn generate() -> Self {
        let mut rng = rand::rng();
        let pair = IdentityKeyPair::generate(&mut rng);
        let state = State {
            version: 1,
            device_id: rng.random_range(1..=i32::MAX as u32),
            registration_id: rng.random_range(1..=16380),
            identity: pair.serialize().to_vec(),
            signed_pre_key_id: 0,
            signed_pre_keys: BTreeMap::new(),
            pre_keys: BTreeMap::new(),
            next_pre_key_id: 1,
            sessions: BTreeMap::new(),
            identities: BTreeMap::new(),
        };
        let mut me = Omemo { state, pair };
        me.rotate_signed_pre_key();
        me.refill_pre_keys();
        me
    }

    /// Stan zapisany przez [`Omemo::save`].
    pub fn load(data: &[u8]) -> Result<Self> {
        let state: State = serde_json::from_slice(data)
            .map_err(|_| err(tr_mark!("Uszkodzony zapis kluczy OMEMO")))?;
        if state.device_id == 0 || state.device_id > i32::MAX as u32 {
            return Err(err(tr_mark!("Uszkodzony zapis kluczy OMEMO")));
        }
        let pair = IdentityKeyPair::try_from(state.identity.as_slice())?;
        let mut me = Omemo { state, pair };
        if !me
            .state
            .signed_pre_keys
            .contains_key(&me.state.signed_pre_key_id)
        {
            me.rotate_signed_pre_key();
        }
        me.refill_pre_keys();
        Ok(me)
    }

    pub fn save(&self) -> Vec<u8> {
        serde_json::to_vec(&self.state).unwrap_or_default()
    }

    pub fn device_id(&self) -> u32 {
        self.state.device_id
    }

    /// Odcisk własnego klucza tożsamości.
    pub fn fingerprint(&self) -> String {
        fingerprint(&self.pair.identity_key().serialize())
    }

    fn rotate_signed_pre_key(&mut self) {
        let mut rng = rand::rng();
        let id = self.state.signed_pre_key_id.wrapping_add(1).max(1) & 0x00ff_ffff;
        let kp = KeyPair::generate(&mut rng);
        let Ok(sig) = self
            .pair
            .private_key()
            .calculate_signature(&kp.public_key.serialize(), &mut rng)
        else {
            return;
        };
        let rec = SignedPreKeyRecord::new(
            SignedPreKeyId::from(id),
            Timestamp::from_epoch_millis(now_millis()),
            &kp,
            &sig,
        );
        if let Ok(b) = rec.serialize() {
            self.state.signed_pre_key_id = id;
            self.state.signed_pre_keys.clear();
            self.state.signed_pre_keys.insert(id, b);
        }
    }

    /// Uzupełnia klucze wstępne do [`PREKEYS`]. `true` – dodano (pakiet się zmienił).
    fn refill_pre_keys(&mut self) -> bool {
        let mut rng = rand::rng();
        let mut added = false;
        while self.state.pre_keys.len() < PREKEYS {
            let id = self.state.next_pre_key_id.max(1);
            self.state.next_pre_key_id = if id >= 0x00ff_fffe { 1 } else { id + 1 };
            if self.state.pre_keys.contains_key(&id) {
                continue;
            }
            let kp = KeyPair::generate(&mut rng);
            if let Ok(b) = PreKeyRecord::new(PreKeyId::from(id), &kp).serialize() {
                self.state.pre_keys.insert(id, b);
                added = true;
            }
        }
        added
    }

    /// Własny pakiet kluczy do publikacji.
    pub fn bundle(&self) -> Bundle {
        let id = self.state.signed_pre_key_id;
        let spk = self
            .state
            .signed_pre_keys
            .get(&id)
            .and_then(|b| SignedPreKeyRecord::deserialize(b).ok());
        let (signed_pre_key, signature) = spk
            .and_then(|r| {
                Some((
                    r.public_key().ok()?.serialize().to_vec(),
                    r.signature().ok()?,
                ))
            })
            .unwrap_or_default();
        let pre_keys = self
            .state
            .pre_keys
            .iter()
            .filter_map(|(id, b)| {
                let r = PreKeyRecord::deserialize(b).ok()?;
                Some((*id, r.public_key().ok()?.serialize().to_vec()))
            })
            .collect();
        Bundle {
            signed_pre_key_id: id,
            signed_pre_key,
            signature,
            identity_key: self.pair.identity_key().serialize().to_vec(),
            pre_keys,
        }
    }

    pub fn has_session(&self, jid: &str, device: u32) -> bool {
        self.state
            .sessions
            .get(&addr_key(&address(jid, device)))
            .and_then(|b| SessionRecord::deserialize(b).ok())
            .is_some_and(|r| {
                r.has_usable_sender_chain(SystemTime::now())
                    .unwrap_or(false)
            })
    }

    /// Zakłada sesję z urządzeniem z jego pakietu kluczy (losowy klucz wstępny).
    pub fn start_session(&mut self, jid: &str, device: u32, bundle: &Bundle) -> Result<()> {
        let mut rng = rand::rng();
        let identity = IdentityKey::try_from(bundle.identity_key.as_slice())?;
        let spk = PublicKey::deserialize(&bundle.signed_pre_key)
            .map_err(|_| err(tr_mark!("Nieprawidłowy klucz w pakiecie OMEMO")))?;
        let pre = if bundle.pre_keys.is_empty() {
            None
        } else {
            let (id, k) = &bundle.pre_keys[rng.random_range(0..bundle.pre_keys.len())];
            let k = PublicKey::deserialize(k)
                .map_err(|_| err(tr_mark!("Nieprawidłowy klucz w pakiecie OMEMO")))?;
            Some((PreKeyId::from(*id), k))
        };
        let pb = PreKeyBundle::new(
            0,
            DeviceId::from(device),
            pre,
            SignedPreKeyId::from(bundle.signed_pre_key_id),
            spk,
            bundle.signature.clone(),
            identity,
        )?;
        let addr = address(jid, device);
        let State {
            sessions,
            identities,
            registration_id,
            ..
        } = &mut self.state;
        let mut ids = Identities {
            pair: &self.pair,
            registration_id: *registration_id,
            known: identities,
        };
        block_on(libsignal_protocol::process_prekey_bundle(
            &addr,
            &mut Sessions(sessions),
            &mut ids,
            &pb,
            SystemTime::now(),
            &mut rng,
            UsePQRatchet::No,
        ))?;
        self.trim();
        Ok(())
    }

    /// Szyfruje treść dla urządzeń z sesją (`(adres, urządzenie)`); pozostałe są pomijane.
    /// Brak sesji z każdym – błąd. `plaintext` `None` – wymiana kluczy bez treści.
    pub fn encrypt(
        &mut self,
        devices: &[(String, u32)],
        plaintext: Option<&[u8]>,
    ) -> Result<Encrypted> {
        let mut rng = rand::rng();
        let mut key = [0u8; 16];
        let mut iv = [0u8; IV_LEN];
        rng.fill_bytes(&mut key);
        rng.fill_bytes(&mut iv);
        let (material, payload) = match plaintext {
            Some(p) => {
                let cipher = Aes128Gcm::new_from_slice(&key).map_err(|_| err("AES"))?;
                let mut out = cipher
                    .encrypt(Nonce::from_slice(&iv), p)
                    .map_err(|_| err(tr_mark!("Nie udało się zaszyfrować treści")))?;
                let tag = out.split_off(out.len() - 16);
                let mut m = key.to_vec();
                m.extend_from_slice(&tag);
                (m, Some(out))
            }
            None => {
                let mut m = [0u8; 32];
                rng.fill_bytes(&mut m);
                (m.to_vec(), None)
            }
        };
        let mut keys = Vec::new();
        for (jid, device) in devices.iter().take(MAX_DEVICES * 4) {
            if !self.has_session(jid, *device) {
                continue;
            }
            let addr = address(jid, *device);
            let State {
                sessions,
                identities,
                registration_id,
                ..
            } = &mut self.state;
            let mut ids = Identities {
                pair: &self.pair,
                registration_id: *registration_id,
                known: identities,
            };
            let msg = block_on(libsignal_protocol::message_encrypt(
                &material,
                &addr,
                &mut Sessions(sessions),
                &mut ids,
                SystemTime::now(),
                &mut rng,
            ))?;
            let prekey = matches!(msg, CiphertextMessage::PreKeySignalMessage(_));
            keys.push(Key {
                rid: *device,
                prekey,
                data: msg.serialize().to_vec(),
            });
        }
        if keys.is_empty() {
            return Err(err(tr_mark!(
                "Brak sesji OMEMO z żadnym urządzeniem odbiorcy"
            )));
        }
        Ok(Encrypted {
            sid: self.state.device_id,
            keys,
            iv: iv.to_vec(),
            payload,
        })
    }

    /// Odszyfrowuje wiadomość od `jid` (adres bez zasobu).
    pub fn decrypt(&mut self, jid: &str, msg: &Encrypted) -> Result<Decrypted> {
        let me = self.state.device_id;
        let key = msg
            .keys
            .iter()
            .find(|k| k.rid == me)
            .ok_or(Error::NotForUs)?;
        if msg.payload.as_ref().is_some_and(|p| p.len() > MAX_PAYLOAD) {
            return Err(err(tr_mark!("Zaszyfrowana wiadomość jest za duża")));
        }
        let addr = address(jid, msg.sid);
        let mut rng = rand::rng();
        let before = self.state.pre_keys.len();
        let ciphertext = if key.prekey {
            CiphertextMessage::PreKeySignalMessage(PreKeySignalMessage::try_from(
                key.data.as_slice(),
            )?)
        } else {
            CiphertextMessage::SignalMessage(SignalMessage::try_from(key.data.as_slice())?)
        };
        let material = {
            let State {
                sessions,
                identities,
                registration_id,
                pre_keys,
                signed_pre_keys,
                ..
            } = &mut self.state;
            let mut ids = Identities {
                pair: &self.pair,
                registration_id: *registration_id,
                known: identities,
            };
            block_on(libsignal_protocol::message_decrypt(
                &ciphertext,
                &addr,
                &mut Sessions(sessions),
                &mut ids,
                &mut PreKeys(pre_keys),
                &SignedPreKeys(signed_pre_keys),
                &mut NoKyber,
                &mut rng,
                UsePQRatchet::No,
            ))?
        };
        let used = self.state.pre_keys.len() < before;
        if used {
            self.refill_pre_keys();
        }
        let plaintext = match &msg.payload {
            None => None,
            Some(p) => Some(open_payload(&material, &msg.iv, p)?),
        };
        let k = addr_key(&addr);
        let fingerprint = self
            .state
            .identities
            .get(&k)
            .map(|i| fingerprint(&i.key))
            .unwrap_or_default();
        let trusted = self.trusted(jid, msg.sid);
        self.trim();
        Ok(Decrypted {
            plaintext,
            trusted,
            fingerprint,
            bundle_changed: used,
        })
    }

    /// Urządzenie dostaje wiadomości: znane, nieodrzucone i (BTBV) sprawdzone albo kontakt nie ma
    /// żadnego sprawdzonego.
    pub fn trusted(&self, jid: &str, device: u32) -> bool {
        let Some(k) = self.state.identities.get(&addr_key(&address(jid, device))) else {
            return true; // jeszcze bez sesji – zaufanie rozstrzygnie się po pakiecie kluczy
        };
        match k.trust {
            Trust::Verified => true,
            Trust::Untrusted => false,
            Trust::Undecided => !self.any_verified(jid),
        }
    }

    fn any_verified(&self, jid: &str) -> bool {
        let prefix = format!("{jid}#");
        self.state
            .identities
            .iter()
            .any(|(k, v)| k.starts_with(&prefix) && v.trust == Trust::Verified)
    }

    /// Znane urządzenia adresu (z kluczem tożsamości).
    pub fn devices(&self, jid: &str) -> Vec<DeviceInfo> {
        let prefix = format!("{jid}#");
        self.state
            .identities
            .iter()
            .filter_map(|(k, v)| {
                let device: u32 = k.strip_prefix(&prefix)?.parse().ok()?;
                Some(DeviceInfo {
                    device,
                    fingerprint: fingerprint(&v.key),
                    trust: v.trust,
                    trusted: self.trusted(jid, device),
                    session: self.has_session(jid, device),
                })
            })
            .collect()
    }

    /// Zmiana zaufania do znanego urządzenia. `false` – nieznane.
    pub fn set_trust(&mut self, jid: &str, device: u32, trust: Trust) -> bool {
        match self
            .state
            .identities
            .get_mut(&addr_key(&address(jid, device)))
        {
            Some(k) => {
                k.trust = trust;
                true
            }
            None => false,
        }
    }

    /// Usuwa sesję z urządzeniem (np. zniknęło z listy urządzeń); tożsamość i zaufanie zostają.
    pub fn forget(&mut self, jid: &str, device: u32) {
        self.state.sessions.remove(&addr_key(&address(jid, device)));
    }

    /// Limit rozmiaru stanu: przy nadmiarze wypadają najstarsze wpisy w kolejności kluczy.
    fn trim(&mut self) {
        while self.state.sessions.len() > MAX_PEERS {
            let Some(k) = self.state.sessions.keys().next().cloned() else {
                break;
            };
            self.state.sessions.remove(&k);
        }
        while self.state.identities.len() > MAX_PEERS {
            let Some(k) = self
                .state
                .identities
                .iter()
                .find(|(_, v)| v.trust == Trust::Undecided)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            self.state.identities.remove(&k);
        }
    }
}

/// Treść z kluczem z sesji: 32 B (klucz + znacznik, wektor 12 albo 16 B) albo 16 B (znacznik
/// na końcu treści – starsze programy).
fn open_payload(material: &[u8], iv: &[u8], payload: &[u8]) -> Result<Vec<u8>> {
    let (key, data) = match material.len() {
        32 => {
            let mut d = payload.to_vec();
            d.extend_from_slice(&material[16..]);
            (&material[..16], d)
        }
        16 => (material, payload.to_vec()),
        _ => return Err(err(tr_mark!("Nieprawidłowy klucz treści OMEMO"))),
    };
    let bad = || err(tr_mark!("Nie udało się odszyfrować treści OMEMO"));
    match iv.len() {
        12 => Aes128Gcm::new_from_slice(key)
            .map_err(|_| bad())?
            .decrypt(Nonce::from_slice(iv), data.as_slice())
            .map_err(|_| bad()),
        16 => Aes128Gcm16::new_from_slice(key)
            .map_err(|_| bad())?
            .decrypt(aes_gcm::Nonce::<U16>::from_slice(iv), data.as_slice())
            .map_err(|_| bad()),
        _ => Err(bad()),
    }
}

#[cfg(test)]
mod tests;
