# Etap 10 – multimedia i źródła powiadomień ✅ (zlecenie użytkownika 2026-12-13)

Spis etapów: [PLAN.md](../PLAN.md)

Wzór: `frmVOIP` („Rozmowa audio/video”, 432×360), `frmSourceAdd` („Źródła powiadomień”, 626×441),
`frmSourceRSSEditor` („Kanał RSS/Atom”), `frmSourceMailEditor` („Dodawanie poczty IMAP”). Opis – `docs/ANALIZA.md`
§ „Rozmowy audio/video” i § „Źródła powiadomień”.

- ✅ **Rozmowy głosowe i wideo:** zamiast własnego p2p wzoru (porty 8010–8016, tylko między AQQ) – standard
  zgodny z Conversations, Dino, Gajimem: dzwonienie na wszystkie urządzenia (Jingle Message Initiation XEP-0353,
  także kopie z innych naszych urządzeń – „Odebrano na innym urządzeniu”), sesja Jingle RTP (XEP-0167) z ICE-UDP
  (XEP-0176), DTLS-SRTP (XEP-0320), BUNDLE (XEP-0338), rtcp-fb/rozszerzenia/źródła (XEP-0293/0294/0339), serwery
  STUN/TURN z serwera konta (XEP-0215). Media – WebRTC w oknie rozmowy, rdzeń przekłada SDP ↔ Jingle
  (`hejka-xmpp::sdp`, limity i ochrona przed wstrzyknięciem linii). Wejścia: „Zadzwoń”/„Wideo” na pasku okna
  rozmów, „Rozmowa głosowa”/„Rozmowa wideo” w menu kontaktu. Przychodząca (od 2026-12-19, prośba użytkownika –
  zamiast pytania w oknie listy kontaktów): na komputerze osobne okienko bez ramki na wierzchu w prawym dolnym
  rogu (`ringing.html`, 300×380, nie zabiera skupienia) – awatar dzwoniącego z falami, nazwa, JID, rodzaj
  (głosowa/wideo), duże „Odrzuć” (czerwone) i „Odbierz” (zielone), Esc = Odrzuć; na telefonie (stary i nowy
  interfejs) – ekran na całe okno główne z tymi przyciskami, a w tle powiadomienie systemu z „Odbierz”
  i „Odrzuć” (kanał „Rozmowy głosowe i wideo”, dzwonek systemu, pełnoekranowa intencja na zablokowanym ekranie
  – `CallNotifier.kt`). Dzwonek co 3 s (dźwięki „Przychodząca/Zakończona rozmowa głosowa”). Okienko, ekran
  i powiadomienie znikają po odebraniu, odrzuceniu, rozłączeniu przez dzwoniącego i po 70 s bez odpowiedzi
  (odrzucenie, komunikat „Nieodebrana rozmowa od …”). Odbiór otwiera okno rozmowy jak dotąd. Scenariusz
  `rozmowa-przychodzaca` (dzwoni drugi klient – `media::call_answering_peer` z `HEJKA_CALL_PEER_DIAL`). Okno:
  rozmówca, czas, obraz rozmówcy i własny w rogu, Głośność, Wycisz, Kamera, Zakończ. Jedna rozmowa naraz –
  kolejna odrzucana sama (wzór „automatycznie odrzucona”). Linux: WebKitGTK z Debiana nie ma WebRTC – dźwięk
  natywnie przez GStreamer `webrtcbin` (`media.rs`: Opus, tłumienie echa `webrtcdsp`, ICE/DTLS z GStreamera;
  test łączy dwa obiegi przez przekład SDP ↔ Jingle). Obraz na Linuksie ✅ (2026-12-14): kamera → VP8 → RTP,
  obraz rozmówcy i własny podgląd w oknie klatkami JPEG (`appsink` → `hejkaframe://`), „Kamera” wyłącza
  własny obraz, bez kamery obraz rozmówcy tylko do odbioru (z uwagą w oknie). Poprawki przy okazji: dźwięk
  rozmówcy na Linuksie nie dochodził do głośnika (wejście miksera w innym bin-ie – obieg stawał po pierwszej
  porcji, test liczył tylko ją); zakleszczenie Tauri, gdy rozmówca odebrał w trakcie tworzenia okna rozmowy
  (okno otwiera się teraz przed wysłaniem zaproszenia). Testy `media::two_native_peers_connect`,
  `native_video_call_shows_both_sides`, `native_video_call_without_camera_still_receives` (dźwięk i obraz płyną
  dalej, klatki do okna); scenariusz `rozmowa-wideo` (drugi klient – test `media::call_answering_peer`);
  prawdziwe konta jix.im ↔ jabster.pl – obraz i dźwięk w obie strony.
  Windows i Android – WebRTC widoku, Android – uprawnienie `CAMERA`. Testy `hejka-xmpp/tests/calls.rs`, `sdp.rs`; scenariusz
  `rozmowy-zrodla`. Sprawdzone 2026-12-13 dwoma programami na serwerze testowym (Linux, GStreamer, ton zamiast
  mikrofonu): zestawienie, rozłączenie z obu stron, odrzucenie, odwołanie w trakcie dzwonienia; dźwięk w obie
  strony – test `media::two_native_peers_connect` (liczniki odebranych buforów). Poprawka: rozmowa wychodząca
  bez odbioru dzwoniła bez końca – po 60 s koniec („Rozmówca nie odebrał rozmowy.”) i odwołanie zaproszenia
  (pytanie u rozmówcy znika); awatar rozmówcy w oknie rozmowy. Poprawka 2026-12-14 (rozmowa między serwerami
  się nie zestawiała): serwer konta bez STUN (jabster.pl) – STUN z DNS `_stun._udp` domeny konta albo rozmówcy;
  GStreamer – poprawny przekład serwerów (IPv6, jeden STUN, TURN z `transport`). ✅ 2026-12-21: własne serwery
  STUN/TURN w ustawieniach, zapasowy STUN Google (wyłączalny), ostrzeżenie w oknie rozmowy bez STUN/TURN. ✅ 2026-12-21: zapasowy TURN
  z ustawień, używany po nieudanym połączeniu – okno samo ponawia rozmowę przez niego (bez pytania, „Nie ponawiaj”);
  pola serwerów: adres, login, hasło osobno; okno zakończonej rozmowy nie blokuje nowej. ✅ 2026-12-21: dostawcy
  zapasowego TURN z danymi pobieranymi przed ponowieniem (Cloudflare, rstream, Metered, Twilio, Xirsys; klucz
  użytkownika, „Sprawdź”) – ☐ sprawdzenie z prawdziwym kluczem. ◐ Telefon: okno rozmowy
  na zablokowanym ekranie (z włączeniem ekranu) przez cały czas rozmowy – ☐ sprawdzenie na urządzeniu. Sprawdzone 2026-12-14 na
  prawdziwych kontach jix.im ↔ jabster.pl w obie strony (test `media::real_accounts_call`, ręczny, bez adresów
  lokalnych – jak dwie sieci za routerami): zestawienie i dźwięk w obie strony. ☐ sprawdzenie z prawdziwym
  klientem (Conversations/Dino) i między dwoma komputerami w różnych sieciach; ☐ widok rozmowy
  na telefonie (zgoda na mikrofon/kamerę w Androidzie).
- ◐ **Kamera i mikrofon w ustawieniach** (zlecenie użytkownika 2026-12-15, po wydaniu 0.9.4; wzór – strona
  „Rozmowa Audio/Video” okna ustawień: „Korzystaj z urządzenia”, „Przetestuj, zobacz jak Cię widzą Twoi
  rozmówcy”): strona „Kamera i mikrofon” (Podstawowe ustawienia) – wybór mikrofonu, głośnika i kamery
  (`media` w ustawieniach, identyfikatory oczyszczane, puste – urządzenie domyślne), próba mikrofonu (wskaźnik
  poziomu, odsłuch w głośniku), dźwięk próbny głośnika, podgląd kamery. Linux – lista i próby w GStreamerze
  (`DeviceMonitor`, ten sam obieg co rozmowy; `devices.rs`, `media.rs` `MediaTest`), rozmowa na wybranych
  urządzeniach (`Native::start_on`); Windows i Android – widok (`enumerateDevices`, `getUserMedia` z `deviceId`,
  `setSinkId`, gdzie jest), także w oknie rozmowy. Próba kończy się ze stroną, oknem i przed rozmową; nie w trakcie
  rozmowy. Testy `media::device_tests_report_level_frames_and_end`, `settings::media_devices_are_cleaned`,
  `state::settings_patch_is_validated_and_saved`; zrzuty `47b`–`47e` scenariusza `ustawienia`. ☐ Sprawdzenie na
  prawdziwych urządzeniach (Linux z kilkoma mikrofonami, Windows, Android); jakość obrazu i odrzucanie zaproszeń
  z tej strony wzoru – bez zmian (brak w programie).
- ✅ **Źródła powiadomień:** kanały RSS/Atom/JSON Feed (`feed-rs`) i skrzynki IMAP (`async-imap`, tylko odczyt –
  nieprzeczytane w INBOX, TLS albo STARTTLS; hasło w `secrets.json`) sprawdzane co 15 min i przez „Odśwież
  źródła powiadomień”; nowe wpisy w widoku „Powiadomienia” (jak wpisy wtyczek, rodzaj `news`). Okno „Źródła
  powiadomień” (przycisk w widoku „Powiadomienia” i menu wiersza): „RSS lub Atom”, „Poczta”, Włącz/Wyłącz,
  Edycja, Usuń, Odśwież; lista w `news.json`. Pierwsze pobranie kanału – trzy najnowsze wpisy, skrzynki – tylko
  punkt odniesienia (bez zasypania widoku). Testy `hejka-xmpp/tests/news.rs` (udawany serwer IMAP), `news.rs`.
  ✖ Facebook, Twitter, Blip, YouTube, Instagram ze wzoru – zamknięte API serwisów.
- ✅ **Okno rozmowy audio/wideo od nowa, widok na telefonie, wybór urządzenia** (2026-12-20, prośba użytkownika):
  scena z obrazem rozmówcy albo dużym awatarem, okrągłe przyciski (Mikrofon, Zakończ na środku, Kamera), suwak
  głośności, koniec z czasem rozmowy – szablon Lit (`call.js`), ten sam układ na telefonie (większe cele dotyku);
  przyciski rozmowy w nagłówku widoku rozmowy na telefonie (dotąd ukryte – nie dało się zadzwonić z rozmowy).
  Wybór urządzenia przy kilku zasobach (menu kontaktu, przyciski rozmowy) – zaproszenie na pełny adres bez kopii
  XEP-0280 (`hejka-xmpp`, test `call_to_chosen_resource_rings_only_that_device`; serwer testowy respektuje
  `<private/>`). Scenariusze: `rozmowy-zrodla`, `rozmowa-wideo` (prawdziwa rozmowa z obrazem), `zasoby` (wybór
  „Dom” – zaproszenie tylko do niego), nowy `telefon-rozmowa`. ☐ emulator Androida.
- ✅ **Okienka próśb poza oknem listy** (2026-12-20, prośba użytkownika – jak okienko przychodzącej rozmowy): na
  komputerze przyjęcie plików, zaproszenia do pokoi (XMPP) i konferencji sieci z wtyczek oraz prośby o autoryzację
  są osobnymi okienkami bez ramki w prawym dolnym rogu, na wierzchu, bez zabierania skupienia (`prompts.rs`,
  `offers.html`/`invitation.html`/`auth-request.html` + `prompts.js` na Lit). Okienka same czytają dane
  (`transfers_list`, `overview`, kolejka zaproszeń w rdzeniu – `invitations_list`), odświeżają się po zdarzeniach,
  a zamyka je rdzeń, gdy nie ma już o co pytać. Kilka naraz – jedno nad drugim (także nad dymkiem i dzwonieniem).
  Telefon bez zmian (pytania w oknie głównym). Scenariusze `pliki-zbiorczo` i `profil` (prośba i zaproszenie od
  drugiego klienta). ✅ `siec-wtyczki` (plik od kontaktu sieci – okienko).
  ✅ Prośba, która przyszła, gdy okienko się zamykało (np. drugi plik zaraz po przyjęciu pierwszego), ginęła bez
  okienka – teraz otwiera się ono od nowa (2026-12-22, `prompt_close`, test
  `request_during_closing_reopens_the_window`).
