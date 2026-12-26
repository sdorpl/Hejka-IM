# 12a – poprawki interfejsu ◐ (dawny etap 12)

Spis etapów: [PLAN.md](../PLAN.md)

Zgłoszone przez użytkownika 2026-12-09. Każda pozycja – osobny commit, test w oknie (scenariusz zrzutów zmienionego
okna) i na Androidzie (emulator albo telefon, kopia `pl.hejka.im.test`).

- ✅ (2026-12-15: opis – ANALIZA „Poprawki interfejsu”; menu paska okna głównego – bez zmian) **Menu kontekstowe i podmenu – działanie i wygląd:** wspólny kod menu (`common.js`) – podmenu otwierane
  po najechaniu z opóźnieniem i „korytarzem” do podmenu (nie zamyka się przy ukośnym ruchu myszy), klawiatura
  (←/→ wchodzi i wychodzi z podmenu, ↑/↓, Enter, Esc, litera skrótu), podmenu i menu zawsze w granicach ekranu
  (odwrócenie w lewo/w górę), jedno otwarte menu naraz, zamknięcie po kliknięciu poza menu i po utracie fokusu
  okna; wygląd – odstępy, separatory, wyłączone pozycje, ikony i znaczniki zaznaczenia w jednej kolumnie,
  strzałka podmenu; skórki – te same klasy w kontrakcie (`menu`), poprawione w skórce wbudowanej i przykładowych.
- ✅ **Menu okna głównego i okno ustawień – ikony i układ; margines ramki skórki na Windows** (zgłoszenie ze
  zdjęciem z Windows 11, 2026-12-12) – ikony przy wszystkich pozycjach menu „Program” i „Kontakty” (22 nowe
  ikony zestawu, kontrakt skórek), separatory przy tekście; strony ustawień z ikonami na pulpicie i w nagłówkach,
  przycisk „Wszystkie ustawienia”, strona „Skórki” bez ucinanych opisów, pulpit telefonu w jednej kolumnie;
  przezroczysty margines cienia ramki skórki na Windows nie jest już biały (opis – ANALIZA: lista kontaktów,
  ustawienia, własna ramka okien). Zrzuty: `konto`, `dodatki`, `ustawienia`, `wyglad`, `telefon`
  (`t02a`, `t02b`). ☐ Sprawdzenie na Windows 11 (bez maszyny z Windows).
  Wydanie 0.8.7 (2026-12-12) zawiera te zmiany oraz obrazki i nagrania odebrane z sieci wtyczek w oknie rozmowy;
  pakiety Linux (tar.gz, deb, AppImage), Windows (zip) i Android (APK).
  Wydanie 0.8.8 (2026-12-13): odsłuch nagrania przed wysłaniem, wiadomości głosowe jako zwykły MP4 (słyszalne
  w kliencie GG), tryb zaznaczania i poprawki telefonu, „Ustawienia GG…” z arkusza telefonu otwiera stronę
  dodatku; pakiety Linux (tar.gz, deb, AppImage), Windows (zip i instalator NSIS `-setup.exe`) i Android (APK).
  Wydanie 0.9.2 (2026-12-14): rozmowy wideo na Linuksie (GStreamer) i rozmowy między serwerami bez STUN serwera
  konta; API 3 wtyczek: klucze RSA programu, hasło konta uzyskane z sieci, sieć lokalna (`protocol.lan`), login
  jak e-mail albo telefon (`protocol.login.email`), nagłówki `Origin` i `Referer`, pseudonimy uczestników
  konferencji; okno rozmowy nie wraca do kreski „nowe” przy przerysowaniu (przewijanie w ruchliwych pokojach);
  pakiety Linux x86_64 (tar.gz, deb, AppImage) i Android (APK arm – aarch64 i armv7, APK x86_64).
  Wydanie 0.9.8 (2026-12-18): telefon (etap 12d, nowy interfejs) – listy z akcjami i listy przestawiane (R2:
  Dodatki, instalator, Moje awatary, Transfery, Źródła powiadomień, Sortowanie, Wyszukaj kontakty), Ustawienia
  z zapisem od razu, Archiwum i wizytówka na cały ekran, narzędzia zaawansowane z paskiem widoku (R3–R5), „Czaty:
  Moje | Przeglądaj” (R6); API wtyczek (opis w SDK): formatowanie wiadomości i ciche wiadomości w konferencjach,
  polecenia w menu uczestnika, obrazki w oknach wtyczek, konferencje tylko do odczytu, podpowiedzi w polu pisania,
  widoki wtyczek; SDK wtyczek w osobnym repozytorium `Hejka-IM-SDK`; rozmowy wideo na Linuksie z GStreamerem 1.24
  (Ubuntu 24.04) bez przerwania programu przy obrazie rozmówcy; paczki budowane na GitHubie
  (`.github/workflows/release.yml`) – Linux x86_64 (tar.gz, deb, AppImage), Windows x86_64 (zip i NSIS)
  i Android (APK arm – aarch64 i armv7, APK x86_64).
  Wydanie 0.9.7 (2026-12-17): telefon (etap 12d) – Android: Wstecz na dnie stosu schodzi do pulpitu z działającym
  połączeniem, bez ANR przy zmianie czcionki i skali ekranu, powiadomienia o wiadomościach z nadawcą i treścią,
  „Odpowiedz” i „Oznacz jako przeczytane”, treść na zablokowanym ekranie (opcja); współczesne wiadomości domyślnie
  włączone, wariant wstawiania emotek; nowy interfejs telefonu: okna komputerowe w układzie telefonu (M2 – menu
  i arkusze nieprzezroczyste, stopki, Dodatki, Dźwięki, Usługi), rozmowa (M3 – bez samoczynnej klawiatury, błąd
  wysyłki z „Ponów”, emotki nad polem, pasek nagrywania, pasy pod paskami systemu w kolorze widoku), wspólne
  komponenty okien telefonu z poziomami i Wstecz (R0 – Lista zablokowanych, Zmień opis), pytania i formularze
  (R1 – arkusze pytań, formularz na cały ekran, wybór kontaktu, kreator konta, Forma doręczenia, okno wtyczki);
  wszędzie: wiadomości głosowe z serwera plików XMPP z odtwarzaczem i falką (wcześniej plik `.m4a`), falka
  odtwarzacza i odsłuch nagrania (CSP), nazwa pokoju z serwera w nagłówku, zakładki Import i eksport, nazwy kont
  sieci z wtyczek zamiast surowego JID; pakiety Linux x86_64 (tar.gz, deb, AppImage), Windows x86_64 (zip i NSIS)
  i Android (APK arm – aarch64 i armv7, APK x86_64).
  Wydanie 0.9.6 (2026-12-16): API 3 wtyczek sieci – starsze wiadomości z sieci przy przewijaniu w górę
  (`history-request`/`history-page`), poprawki, wycofania i reakcje w konferencjach, temat konferencji w obie strony
  (`room-subject`, funkcja `subject`), polecenia wtyczek w oknie konferencji i w menu wiadomości (miejsce `message`),
  obrazki sieci poza kontaktami (awatar konta, konferencje, przestrzenie drzewa kanałów, uczestnicy – `kind`) i ikony
  poleceń z zestawu programu; okna otwierane 1,25 raza większe niż we wzorze (w granicach ekranu); dymki na Waylandzie
  w prawym dolnym rogu (layer-shell, 24a597d); okna wtyczek: odpowiedź w trakcie łączenia konta (5486040) i nowe okno
  zaraz po zamknięciu poprzedniego bez „Anuluj” (0c69907); wtyczka z wyjątkiem przy starcie – stan „błąd przy
  starcie” (6e9fcb7); Android: powiadomienia push XEP-0357 + UnifiedPush z bramką z ustawień (b700573); logowanie
  SCRAM-PLUS bez przechodzenia na PLAIN (66b75bf); dodatki wydania: Discord 1.15.2 (ponowne logowanie bez dublowania
  okien), GG 3.16.0 (przeczytanie i usuwanie wiadomości, prywatność konta, obrazki w konferencjach), IRC, EmLan;
  pakiety Linux x86_64 (tar.gz, deb, AppImage), Windows x86_64 (zip i NSIS) i Android (APK arm – aarch64 i armv7,
  APK x86_64).
  Wydanie 0.9.5 (2026-12-15): nowy widok rozmowy (nagłówek z siecią, stanem i poleceniami, dni, `/me`, uczestnicy
  pokoju według ról, wejścia i wyjścia w pokoju, Tab dokańcza pseudonim; na telefonie szuflada rozmów i gesty od
  krawędzi), API 3 wtyczek: drzewo kanałów (`channels`, `protocol.conversation`) – kolumna kanałów i przestrzenie
  w „Czatach”; menu podręczne z klawiaturą i „korytarzem” do podmenu, kontakty sieci z dodatków w osobnej grupie,
  zbiorowe zarządzanie zaznaczonymi kontaktami; Android – „Wstecz z podglądem” i „Udostępnij do Hejki”; strona
  „Kamera i mikrofon” w ustawieniach; pakiety Linux x86_64 (tar.gz, deb, AppImage), Windows x86_64 (zip i NSIS)
  i Android (APK arm – aarch64 i armv7, APK x86_64).
  Wydanie 0.9.4 (2026-12-14): API 3 wtyczek sieci – losowość i czas programu, WebSocket prowadzony przez program,
  ciasteczka sesji, własne nagłówki (`plugin.headers`) i `PATCH`, magazyn konta (`store`), identyfikatory,
  poprawki, wycofania, reakcje i odpowiedzi w rozmowach, historia z sieci, stan własny z innego programu,
  wiadomości bez powiadomień, pliki do konferencji, rozmowy głosowe i wideo (`call-*`); dodatki Discord 1.12.0,
  EmLan 1.2.0 (rozmowy), IRC 1.2.0, GG 3.15.1; pakiety Linux x86_64 (tar.gz, deb, AppImage) i Android (APK arm –
  aarch64 i armv7, APK x86_64).
  Wydanie 0.9.3 (2026-12-14): komunikaty okna głównego jako wpisy widoku „Powiadomienia” zamiast pasków; lista
  pokoi sieci dodatków w widoku „Czaty”; API 3 wtyczek: przeczytane w innym programie (`read-elsewhere`), strefa
  czasowa (`host.utc_offset`), wpisy w „Powiadomieniach” dla wtyczek sieci (`news`), pobieranie porcjami
  (`Range`); pakiety Linux x86_64 (tar.gz, deb, AppImage) i Android (APK arm – aarch64 i armv7, APK x86_64).
  Wydanie 0.9.1 (2026-12-13): konflikt zasobów jak w AQQ 3, zasoby kontaktu (priorytet, wybór zasobu, zakładka
  kontakt/zasób), poprawka czarnych okien po zamknięciu okna dialogowego (WebKitGTK 2.54), podmenu i pasek
  narzędzi w wąskich oknach, ramka skórki bez kompozytora, koniec rozmowy bez odbioru po 60 s; pakiety Linux
  (tar.gz, deb, AppImage), Windows (zip i NSIS) i Android (APK).
  Wydanie 0.9.0 (2026-12-13): kreator „Dodaj konto” z listą serwerów i rejestracją, bezpośrednie przesyłanie
  plików (Jingle, SI – etap 6), rozmowy audio/video (Jingle RTP; Linux – dźwięk przez GStreamer), źródła
  powiadomień RSS/Atom i IMAP (etap 10), wiadomości głosowe w jednym dymku z własnym odtwarzaczem; pakiety Linux
  (tar.gz, deb, AppImage), Windows (zip i NSIS) i Android (APK). Pakiety przebudowane tego samego dnia
  z poprawkami: autoryzacja własnego JID na liście kontaktów, AppImage z wtyczkami GStreamera (dźwięki w oknie
  i rozmowy audio; wcześniej proces strony padał przy pierwszym dźwięku) i ponowne uruchomienie programu, które
  pokazuje okno listy schowane do zasobnika (wcześniej druga kopia kończyła się bez śladu – „AppImage nie
  startuje”).
- ✅ **Okno rozmowy: przewijanie na dół i puste pole w skórce „Linie” na telefonie** (2026-12-12) – widok przy
  dole zostaje przy dole przy nowej treści, obrazkach i zmianie wysokości pola pisania, przewinięty w górę nie
  przeskakuje; na telefonie pole pisania i „Wyślij” w jednym rzędzie także w szablonach skórek (opis – ANALIZA,
  okno rozmów; zrzuty `t18-telefon-rozmowa-<skórka>` w scenariuszu `telefon`).
- ◐ **Wyszukiwarka na liście kontaktów – łatwy dostęp i naprawa na Androidzie.** Błąd: polecenie „Szukaj”
  z menu otwiera szukajkę z pustym tekstem, a `applyFilter` przy pustym polu od razu ją zamyka
  (`app/ui/main.js`, „szukajka”) – na komputerze otwiera się ją zwykle wpisaniem litery, na telefonie nie ma
  innej drogi. Naprawa: puste pole nie zamyka szukajki (zamyka Esc, Wstecz, przycisk ✕, Backspace na pustym
  polu – jak dziś na komputerze). Dostęp: ikona lupy na pasku widoków (zawsze widoczna, na telefonie także
  w menu kompaktowym), na Androidzie systemowe Wstecz zamyka szukajkę, klawiatura ekranowa otwiera się sama;
  szukanie po nazwie, JID i opisie, bez wielkości liter i polskich znaków.
  Zrobione 2026-12-12: puste pole nie zamyka szukajki, przycisk ✕, Backspace zamyka tylko na pustym polu;
  szukanie po nazwie, JID, pseudonimie i opisie bez wielkości liter i polskich znaków (`roster::fold`); przy
  szukaniu grupy są rozwinięte (wynik w zwiniętej grupie był niewidoczny i pomijany przez ↑/↓/Enter); pierwszy
  kontakt zaznaczany z wyniku dla bieżącego tekstu (wcześniej – z poprzedniego, gdy odświeżenie już trwało).
  Lupa (pasek telefonu, szybkie polecenia) i Wstecz już były. Zostało: sprawdzenie na telefonie.
- ✅ (2026-12-15: Ustawienia → Ogólne, `net_groups`; test `net::tests::net_groups_*`) **Kontakty GG w osobnej grupie:** opcja (Ustawienia → Lista kontaktów albo ustawienia konta GG) „Pokaż
  kontakty sieci GG w osobnej grupie” – grupa o nazwie sieci (albo konta, gdy kont GG jest kilka) zamiast grup
  z listy GG; ogólnie dla każdej sieci z dodatku (rodzaj sieci z `protocol`), nie tylko GG. Grupy na serwerze
  GG bez zmian (to tylko widok).
- ✅ (2026-12-15: `contacts_batch`, `contacts_message`, eksport zaznaczonych; testy `batch::tests`; grupy kontaktów sieci z dodatków – pominięte do edycji listy w API wtyczek; ☐ sprawdzenie na serwerze testowym zrzutem) **Zbiorowe zarządzanie kontaktami:** zaznaczanie wielu kontaktów – Ctrl+klik, Shift+klik (zakres),
  Ctrl+A w grupie; na telefonie tryb zaznaczania po przytrzymaniu (pole wyboru przy kontaktach, licznik
  i polecenia na pasku, Wstecz wychodzi z trybu). Polecenia dla zaznaczonych: Usuń (jedno potwierdzenie
  z liczbą), Przenieś do grupy / Kopiuj do grupy, Usuń z grupy, Zablokuj / Odblokuj, cofnij i nadaj
  autoryzację, wyślij wiadomość do wielu (wzór: AQQ „Wyślij do grupy”, jeśli jest – sprawdzić w ANALIZIE),
  eksport zaznaczonych. Zmiany listy na serwerze – jedną strofą `iq` na kontakt, z kolejką i podsumowaniem
  błędów; kontakty różnych kont i sieci – każde konto osobno (sieci z dodatku – gdy API wtyczek protokołowych
  dostanie edycję listy, etap 8). Granica danych: komenda Tauri z listą (limit liczby kontaktów, JID
  walidowane), test modelu i na serwerze testowym.
- ✅ (2026-12-15: `.avatar` także w oknie rozmowy audio/video, ramka edytora w kształcie skórki) **Kształt awatara wymuszony globalnie:** ustawienie skórki `skin.avatar` (`square` – kwadrat 1:1, `circle` –
  koło) obowiązuje we wszystkich miejscach – lista kontaktów, karta „Ja”, okno rozmowy i wiadomości, wizytówka,
  edytor awatara (podgląd), powiadomienia w programie, uczestnicy pokoju, Centrum akcji, okna wtyczek; obrazek
  dowolnych proporcji przycinany do środka (`object-fit: cover`), nigdy rozciągany. Wspólna klasa i zmienna CSS
  w kontrakcie skórek zamiast stylów w każdym oknie; skórka bez ustawienia – kwadrat.
- ✅ **Android – przebudowane menu:** przeniesione do 12b i zrobione tam (B – menu kompaktowe, C – arkusze akcji).
- ◐ (2026-12-23: `app/src/filetype.rs`, `links::file_arg`, `packaging/linux/hejka-im-mime.xml`, Ustawienia → Powiązania
  → „Pliki dodatków (.hjk)”; ✅ Linux – rejestracja prawdziwymi narzędziami w osobnych katalogach XDG; ✅ Windows –
  kompilacja; ✅ Android – emulator (adres `content:` otwiera „Instalację dodatku”); ☐ Windows i paczki rpm/AppImage na żywo; ☐ macOS) **Pliki `.hjk` zawsze otwierane w komunikatorze Hejka IM** (zlecenie użytkownika 2026-12-23; zmienia ✖ z etapu 5):
  dwuklik w menedżerze plików otwiera „Instalator dodatków”, także gdy program już działa (jedno uruchomienie, plik
  przekazany działającemu). Jest już `hejka-im paczka.hjk` – brakuje rejestracji typu w systemie:
  - Linux: typ MIME `application/x-hejka-addon` (`shared-mime-info`, rozpoznanie po rozszerzeniu, bo treść to ZIP),
    `MimeType=` i `Exec=… %f` w pliku `.desktop`, ikona typu; deb – od razu, AppImage i tar.gz – rejestracja z programu;
  - Windows: wpis typu w instalatorze NSIS, a w wersji zip – z programu dla użytkownika (`HKCU\Software\Classes`).
    Windows 10 i 11 nie pozwalają programowi samemu przejąć domyślnego otwierania, gdy użytkownik wybrał już inny
    program – wtedy okno systemu „Otwórz za pomocą”;
  - Android: filtr `ACTION_VIEW` dla `.hjk` (menedżery plików podają różne typy MIME, często `application/octet-stream`);
  - macOS: `CFBundleDocumentTypes`, razem z pierwszą paczką dla tego systemu.
  Odinstalowanie usuwa powiązanie. Instalacja zawsze z pytaniem w „Instalatorze dodatków”, nigdy sama z dwukliku.
- ◐ **Zaokrąglenie obramowania okien – zbadać na Windows 10 i w Linuksie na pulpicie Qt (KDE Plasma)** (zlecenie
  użytkownika 2026-12-23). Do ustalenia, dla okna z własną ramką skórki i z ramką systemu:
  - Windows 10: system nie zaokrągla okien (robi to dopiero Windows 11), więc rogi zależą od przezroczystego tła WebView2
    i `#frame-bg` skórki – czy rogi są przezroczyste, bez czarnych albo białych narożników, także przy Acrylic, po
    zmaksymalizowaniu i przy skali 125 i 150 %;
  - KDE Plasma (KWin, Wayland i X11): czy zaokrąglenie skórki zgadza się z cieniem i ramką KWin, co przy wyłączonych
    efektach pulpitu, przy zmaksymalizowaniu i przyklejeniu do krawędzi.
  Wynik (2026-12-23, ANALIZA § „Ramka okna skórki”): ✅ KWin 6.7 na X11 i Waylandzie – rogi i cień przezroczyste, po
  zmaksymalizowaniu znikają; ✅ naprawione: okno przyklejone do krawędzi miało szparę na cień (Wayland), wyłączenie
  kompozytora w czasie pracy zostawiało czarne rogi. ✅ X11 pod KWin (od 0.9.29): KWin nie podaje tam stanu
  przyklejenia, więc program rozpoznaje je z położenia okna (połowa albo ćwiartka obszaru roboczego,
  `platform.rs` `snapped`, test jednostkowy); ☐ na żywo w KDE X11 niesprawdzone. ☐ Windows 10 – tylko przegląd kodu, bez zrzutów (brak maszyny).
  Zgłoszenie 2026-12-26 (KDE i Windows 8: ramki skórek mają proste rogi): ✅ program sam zaokrągla każdą ramkę
  nieprzezroczystą (`data-hk-rounded`, promień `--hk-frame-radius`, 8 px), bez zmian w skórkach; Windows 8 i 10 bez
  prostokątnego cienia systemu. Sprawdzone w programie na WebKitGTK i na arkuszach w Chromium 159; ☐ Windows 8 i 10 na maszynie.
