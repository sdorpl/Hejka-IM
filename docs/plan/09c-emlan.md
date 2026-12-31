# Etap 9c – EmLan, czat w sieci lokalnej (dodatek, ponad AQQ) ◐

Spis etapów: [PLAN.md](../PLAN.md)

Zlecenie użytkownika 2026-12-14 („odczytaj proto-rs/emlan i napisz implementację dla Hejka IM”). AQQ 3.0 nie ma
sieci lokalnej – odstępstwo od zasady 1:1 z powodu prośby użytkownika. Wzór protokołu – EmLanProto z Mirandy NG
(rdzeń sans-I/O z `../proto-rs/crates/emlan`, przeniesiony do dodatku, bo proto-rs nie ma obszaru roboczego).
Dodatek „Sieć EmLan” – **osobne repozytorium `Hejka-EmLan`** (`emlan.wasm`, paczka z jego `tools/build.sh`, tu –
`tools/build-emlan.sh`). Opis – `docs/ANALIZA.md` § „Sieć EmLan”.

- ✅ Program: sieć lokalna w API 3 wtyczek protokołowych (`protocol.lan` – porty; `udp-bind`, `udp-send`,
  `tcp-listen`, zdarzenia `udp-data`, `socket-accepted`, `lan-error`; `socket-open` bez TLS do adresu IPv4 sieci
  lokalnej); tylko adresy prywatne, łącza lokalnego i pętli zwrotnej; instalator pokazuje porty. Testy
  `hejka-wasm` (`lan_*`) na prawdziwych gniazdach.
- ✅ Dodatek: wykrywanie komputerów (rozgłoszenia UDP, limit 22 s), lista kontaktów w danych dodatku
  (adres IPv4 jako identyfikator, wykryte dodawane same – ustawienie), stany z opisami („wiadomość
  nieobecności” EmLan), wiadomości z potwierdzeniem doręczenia, wyszukiwanie komputerów; testy klienta
  w symulowanej sieci i w wykonawcy programu z prawdziwym UDP (`tests/host.rs`).
- ✅ Pliki w obie strony (dodatek 1.1.0): każdy plik oferty EmLan to osobny transfer programu z pytaniem,
  wznawianie u odbiorcy; polecenia w menu Program → EmLan (komputery w sieci, odświeżenie, rozmowa z adresem
  IP) i w menu kontaktu (pobranie opisu); własne ikony stanów sieci i poleceń.
- ✅ Dodatek 1.3.0 (2026-12-22): „Komputery w sieci” jako widok od programu 0.9.20 – tabela odświeża się sama,
  menu wiersza (rozmowa, opis, dodanie do kontaktów); starszy program – okno dialogowe.
- ☐ Test okna i z Mirandą NG w prawdziwej sieci lokalnej; Android – odbiór rozgłoszeń przy uśpionym ekranie
  na prawdziwym Wi-Fi.
- ✅ Android: blokada multicast Wi-Fi na czas działania konta sieci lokalnej (2026-12-30; `LanLock`
  w `ConnectionPlugin.kt`, `protocols::uses_lan`) – bez niej system odrzuca rozgłoszenia, zwłaszcza przy zgaszonym ekranie.

### Rozbudowa EmLan (zlecenie użytkownika 2026-12-14) ◐ (A ✅, B ✅, C ✅, D ✅ – ☐ próby w prawdziwej sieci)

EmLanProto nie ma szyfrowania, rozmów ani grup – to **rozszerzenia dodatku**, zgodne wstecz: nowe pola pakietu UDP
(Miranda pomija nieznane) i nowe ramki TCP tylko do komputera, który ogłosił możliwości. Z Mirandą działa dalej
czysty EmLan.

- ✅ **A. Szyfrowanie end-to-end** (dodatek 1.4.0, 2026-12-22; `Hejka-EmLan/src/proto/secure.rs`, `src/keys.rs`).
  - ✅ Noise `IK` (`snow`) dla wiadomości, sygnalizacji rozmów, plików i konferencji; TOFU, ostrzeżenie o zmianie
    klucza, „Zweryfikuj komputer…”, „Wymagaj szyfrowania”. Bez Ed25519 – tożsamość potwierdza sam klucz X25519.
  - ✅ Klucz w magazynie konta (`store`, od programu 0.9.4) – bez nowej usługi „sekret wtyczki”: `secrets.json` ma tę
    samą ochronę (plik tylko dla właściciela).
  - ✅ Kłódka rozmowy (dodatek 1.5.0, jeszcze niewydany, wymaga programu 0.9.29; zgoda na API 2026-12-25): akcja
    `chat-encryption`, kliknięcie otwiera „Zweryfikuj komputer…”; zaszyfrowane wiadomości mają też kłódkę przy czasie.
- ✅ **B. Konferencje (`rooms`)** (dodatek 1.4.0, 2026-12-22; `Hejka-EmLan/src/rooms.rs`): pokój bez serwera do 20
  osób, zaproszenia, lista scalana wpis po wpisie (zamiast „ostatnia wersja wygrywa” – ta gubiła równoczesne zmiany),
  powrót po ponownym połączeniu i zmianie adresu.
- ✅ **C. Rozmowy audio/video** (dodatek EmLan 1.2.0, 2026-12-14; API `calls` programu 0.9.4 – `Hejka-EmLan/src/calls.rs`;
  sygnalizacja – od 1.4.0 w szyfrowanej kopercie z A, do starszych dodatków jawnie polem `MCODE_HEJKA_CALL`).
  - Sygnalizacja przez EmLan: oferta/odpowiedź SDP i kandydaci ICE, dzwonienie,
    odrzucenie, rozłączenie – odpowiedniki stanów Jingle z etapu 10.
  - Media robi program – ta sama ścieżka co rozmowy XMPP (WebRTC okna rozmowy; Linux – GStreamer `webrtcbin`):
    tylko kandydaci lokalni (host), bez STUN/TURN; DTLS-SRTP szyfruje media niezależnie od A, odcisk DTLS
    przesyłany w kanale Noise wiąże rozmowę z tożsamością komputera.
  - **Nowe API wtyczek** (warunek): `call-*` – wtyczka przekazuje sygnalizację, program prowadzi okno rozmowy,
    urządzenia i media (`protocol.features`: `calls`); wspólne z przyszłymi sieciami wtyczek (np. GG, Discord).
    Projekt API przed kodem dodatku; okno rozmowy audio/wideo – to samo co dla XMPP.
- ✅ **D. Rozmowy grupowe** (program 0.9.29 i dodatek 1.5.0, `Hejka-EmLan/src/group.rs`; zgoda na API 2026-12-25) –
  siatka połączeń do 4 osób na uczestnikach z B. Program: osobne łącze na uczestnika (`group_calls.rs`, okno
  `group-call`); Linux – jeden wspólny obieg kamery (`SharedCamera`) i jedno połączenie na osobę.
  Ograniczenie: na Linuksie tłumienie echa obejmuje tylko dźwięk własnego łącza.
  ☐ Prawdziwa sieć lokalna, Windows (WebRTC), telefon.
- ✅ Konto bez hasła (program 0.9.36, dodatek 1.5.1): `password: "none"` – okna konta nie pytają o hasło, konto się łączy.
