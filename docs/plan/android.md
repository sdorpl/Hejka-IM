# Android ◐

Spis etapów: [PLAN.md](../PLAN.md)

Jeden kod z komputerami; różnice okien w `app/src/platform.rs`, opis budowy i działania –
`packaging/android/README.md`. Wnioski z AQQ-RS (`../AQQ-RS/docs/PLAN.md` § Android) przeniesione na Hejkę.

- ✅ Widoki zamiast okien: rdzeń otwiera, szuka i zamyka okna przez `platform` (`open`, `is_open`, `emit_to`,
  `close`); na telefonie okno to ramka na stosie widoków w oknie głównym (do 8, `main.js` „Widoki”) z paskiem
  tytułu i Wstecz. Widok otwarty z innego przykrywa go, Wstecz odsłania poprzedni w stanie, w jakim był; strona
  w ramce korzysta z API okna głównego (`common.js`) – `close()` zamyka widok, `setTitle()` zmienia tytuł paska.
  Rozmowa po wiadomości przychodzącej nie zasłania bieżącego widoku (czeka na liście).
- ✅ (2026-12-11, zgłoszenie z telefonu POCO 2026-12-10: „nie otwiera się rozmowa”) Odtworzona aktywność przy
  żywym procesie (zmiana czcionki lub skali ekranu systemu, system zwolnił pamięć w tle, proces trzyma usługa
  połączenia) wczytuje stronę okna głównego od nowa: rdzeń zostawał ze stosem widoków sprzed odtworzenia, więc
  rozmowa „już otwarta” się nie otwierała (lista, „Powiadomienia”, powiadomienie systemu) aż do ponownego
  uruchomienia. Teraz okno główne zeruje stos przy wczytaniu (`views_reset`, test stosu), rdzeń zawsze podaje
  stronę widoku, a najstarszy widok, który wypada ze stosu, znika też z ekranu. Sprawdzone na emulatorze
  (Android 16, `settings put system font_scale`) – przed poprawką rozmowa się nie otwierała, po – otwiera się
  z listy, gestem i z „Powiadomień”. ☐ Sprawdzenie na telefonie POCO (telefon odłączony przy poprawce).
- ✅ Systemowe Wstecz: menu, okno dialogowe, widok, zaznaczenie, a na liście bez warstw – program schodzi do
  pulpitu z działającym połączeniem (etap 12d M1.1 – wcześniej system kończył aktywność uruchomioną nie z ikony).
- ✅ Odstęp od pasków systemu i klawiatury ekranowej (Android 15+ rysuje program pod paskami).
- ✅ Połączenie w tle: usługa pierwszoplanowa `ConnectionService` (typ `specialUse`, ciche stałe powiadomienie
  ze stanem kont – „Łączenie…”, „Brak połączenia – ponawianie próby”, „Połączono…”, „Połączono 1 z 2 kont,
  1 ponawia próbę”; treść liczy rdzeń, `platform::background_text`), włączana przez rdzeń, dopóki któreś konto
  łączy się albo jest połączone; pytanie o wyjątek od oszczędzania baterii raz, potem Ustawienia → Ogólne →
- ✅ Powiadomienia: dymki na telefonie jako powiadomienia systemu (`tauri-plugin-notification`, jednobarwna mała
  ikona `ic_stat_hejka`); zgoda – pytanie przy pierwszym starcie; wiadomość do widoku rozmowy na wierzchu też
  powiadamia, gdy program jest w tle. Wiadomości od etapu 12d M1.3 – własne powiadomienie rozmowy
  (`MessageNotifier.kt`: nadawca, treść, „Odpowiedz”, „Oznacz jako przeczytane”, kanał z wyskakiwaniem).
- ✅ Dotyk: dotknięcie kontaktu otwiera rozmowę, przytrzymanie – menu; większe pola menu i listy; bez skrótów
  klawiszowych w menu i opcji tylko dla komputerów (zasobnik); archiwum w jednej kolumnie.
- ✅ Wydanie testowe 0.1.0 (APK release podpisany kluczem spoza repo) – sprawdzone 2026-12-07 na emulatorze
  (Android 16, x86_64) z serwerem testowym: połączenie, rozmowa w obie strony, Wstecz, powiadomienie w tle,
  proces niezamrożony w tle, wyjątek od oszczędzania baterii, ustawienia, archiwum, wizytówka, przeglądarka
  usług, import/eksport.
- ◐ Wydanie 0.2.0 (2026-12-07, etap 8 – wtyczki): APK release tylko ARM (`arm64-v8a`, `armeabi-v7a`;
  `tools/build-android.sh --target aarch64 --target armv7`), podpisany tym samym kluczem co 0.1.0, `versionCode`
  2000. Zbudowane i sprawdzone narzędziami (wersja, podpis, architektury); nieuruchomione – emulator jest x86_64,
  sprawdzenie na telefonie ARM razem z izolacją Workera (etap 8).
- ◐ Wydanie 0.2.1 (2026-12-07, etap 5b – wygląd systemowy): jeden APK release dla ARM i x86 (`arm64-v8a`,
  `armeabi-v7a`, `x86_64`, `x86`), ten sam klucz, `versionCode` 2001; razem z nim Windows x86_64 (`.exe`
  w `.zip`, kompilacja skrośna `tools/build-windows.sh`) i AppImage x86_64. Na Androidzie wygląd systemowy idzie
  za jasnym / ciemnym motywem telefonu (kolory systemowe CSS), bez Fluent. Zbudowane i sprawdzone narzędziami:
  APK – `versionName` 0.2.1, cztery architektury, podpis zweryfikowany (`apksigner`; certyfikat SHA-256
  `b04dbab1…36b04ea`); `.exe` – PE32+ x86-64 (GUI); AppImage i `.deb` – `tools/build-linux.sh` z testem okna.
  Nieuruchomione na telefonie ani na Windows (Fluent – punkt etapu 5b).
- ✅ Pliki z okna na Androidzie (2026-12-08, sprawdzone na emulatorze z wydaniem 0.3.0): IPC Tauri na Androidzie
  przesyła bajty jako tablicę JSON, nie surową treść – wysyłka pliku, awatar, paczka dodatku i import kontaktów
  z pliku kończyły się błędem „Oczekiwano zawartości pliku”. Wspólne przyjęcie obu postaci z limitem i walidacją
  (`platform::invoke_bytes`). Wąski ekran: zawijana stopka „Formy doręczenia” i pasek edytora awatara, przybornik nad
  podglądem, karta obrazka w granicach dymka.
- ◐ Wydanie 0.3.0 (2026-12-08, etap 5b – własna ramka okien, styl hybrydowy, skórka Standard 1.1; etap 6 – pliki
  przez HTTP File Upload, transfery, awatary): APK release dla ARM i x86 (`arm64-v8a`, `armeabi-v7a`, `x86_64`,
  `x86`), ten sam klucz (certyfikat SHA-256 `b04dbab1…36b04ea`, `apksigner`), `versionCode` 3000; Windows x86_64
  (`.exe` PE32+ GUI w `.zip`); AppImage, `.deb` i `.tar.gz` – `tools/build-linux.sh` z bramką i testem okna
  (także wysyłka obrazka, transfery i awatar). Sprawdzone na emulatorze (Android 16, x86_64) – wysyłka pliku
  i awatar nie działały (poprawka niżej, w 0.3.1).
- ◐ Wydanie 0.3.1 (2026-12-08, poprawka plików z okna na Androidzie i układu na wąskim ekranie): APK release dla ARM
  i x86, ten sam klucz (`b04dbab1…36b04ea`), `versionCode` 3001; Windows x86_64 (`.exe` PE32+ GUI w `.zip`);
  AppImage, `.deb` i `.tar.gz` z bramką i testem okna. Sprawdzone na emulatorze: aktualizacja z 0.3.0 bez utraty
  danych, wysyłka obrazka z podglądem; wcześniej (APK x86_64 z tą poprawką) forma doręczenia, odbiór i pobieranie,
  transfery, edytor awatara, awatar na liście i w wizytówce. Nieuruchomione na telefonie ARM ani na Windows.
- ◐ Wydanie 0.4.0 (2026-12-08; sieć GG jako dodatek WASM, etap 8b – kopie wiadomości, prośba o uwagę, opóźnione
  wiadomości, czas kontaktu, potwierdzenia doręczenia, komendy Ad-Hoc – skórki z szablonami HTML i własna ramka
  okien): AppImage, `.deb` i `.tar.gz` (Linux x86_64) oraz jeden APK release dla `arm64-v8a`, `armeabi-v7a`,
  `x86_64` i `x86`, ten sam klucz (`b04dbab1…36b04ea`), `versionCode` 4000. Szybka budowa na prośbę użytkownika –
  bez bramki i testu okna w tym przebiegu (bramka zielona na tym samym kodzie przed scaleniem `xmpp-8b`).
  Nieuruchomione na telefonie ani na emulatorze.
- ◐ Wydanie 0.5.0 (2026-12-09; wszystkie skórki przykładowe wbudowane, skórki na wzór AQQ przepisane jako 2.0,
  przezroczysta ramka, cień okna, awatary 1:1 albo okrągłe, zestawy ikon i dźwięków skórek, szybsze duże listy
  kontaktów, przełącznik rozłączonych w grupie): AppImage, `.deb` i `.tar.gz` (Linux x86_64) z bramką i testem
  okna (scenariusz `wtyczki` przeszedł za drugim razem – niestabilny czas odpowiedzi rozmówcy testowego) oraz
  jeden APK release dla `arm64-v8a`, `armeabi-v7a`, `x86_64` i `x86`, ten sam klucz (`b04dbab1…36b04ea`),
  `versionCode` 5000. Nieuruchomione na telefonie ani na emulatorze; przezroczystości i cienia nie sprawdzono
  z kompozytorem okien.
- ◐ Wydanie 0.5.1 (2026-12-09; etap 11 – „Wczytaj ostatnią rozmowę”, sortowanie trybu Kontakty w Centrum akcji):
  AppImage, `.deb` i `.tar.gz` (Linux x86_64) z bramką jakości (377 testów ok) i zrzutami scenariusza
  `powiadomienia`, archiwum `.zip` z `hejka-im.exe` (Windows x86_64, kompilacja skrośna) oraz jeden APK
  release dla `arm64-v8a`, `armeabi-v7a`, `x86_64` i `x86`, ten sam klucz (`b04dbab1…36b04ea`), `versionCode` 5001.
  Nieuruchomione na telefonie, emulatorze ani na Windows.
- ◐ Wydanie 0.6.0 (2026-12-10; etap 11 – rodzaje zdarzeń, suma nieprzeczytanych na karcie konta, widok startowy
  i stuknięcie w powiadomienie na telefonie; etap 8 – filtry wiadomości i `http-post` wtyczek; etap 5b – Acrylic
  na Windows 10): AppImage, `.deb` i `.tar.gz` (Linux x86_64) z bramką jakości (362 testy ok), archiwum `.zip`
  z `hejka-im.exe` (Windows x86_64, kompilacja skrośna), jeden APK release dla `arm64-v8a`, `armeabi-v7a`,
  `x86_64` i `x86` (ten sam klucz) oraz dodatek `gg-2.1.hjk`; kopia publiczna – gofile.io. Zrzuty scenariuszy
  `powiadomienia`, `ustawienia` i `wtyczki` ok; pełny przebieg zrzutów staje w scenariuszu `wtyczki` – ☐ przycisk
  wtyczki klikany w stałym miejscu paska narzędzi rozmowy trafia w pełnym przebiegu (więcej przycisków po
  wcześniejszych scenariuszach) w „Wyślij plik”, a okno wyboru pliku zabiera klawiaturę (błąd skryptu, nie
  programu) – od 0.7.0 klikany według zrzutu (ostatni przycisk paska). Nieuruchomione na telefonie, emulatorze ani na Windows.
- ◐ Wydanie 0.7.0 (2026-12-10; etap 13 jako eksperyment – opcja „Nowy interfejs telefonu”: arkusz menu,
  dolny pasek widoków, arkusze akcji, okna pytań u dołu, gesty, „Wyślij” i pola 48 px; uprawnienie `VIBRATE`):
  AppImage, `.deb` i `.tar.gz` (Linux x86_64) z bramką jakości i pełnym przebiegiem zrzutów (ok, także
  `wtyczki`), archiwum `.zip` z `hejka-im.exe` (Windows x86_64, kompilacja skrośna), jeden APK release dla
  `arm64-v8a`, `armeabi-v7a`, `x86_64` i `x86` (ten sam klucz, wersja 7000) oraz dodatek `gg-2.1.hjk`; kopia
  publiczna – gofile.io. Telefon sprawdzony tylko trybem telefonu na komputerze (scenariusz `telefon`);
  nieuruchomione na telefonie, emulatorze ani na Windows; szczypanie i stos widoków – niesprawdzone.
- ◐ Wydanie 0.7.1 (2026-12-10; szybsze otwieranie okien – wspólny proces WebKit, skórka bez mignięcia;
  wirtualizowana lista i lista z pamięci przed połączeniem; poprawki z przebiegu etapu 13 G – Wstecz w widokach,
  przesunięcie w Czatach, przytrzymanie wiadomości): AppImage, `.deb` i `.tar.gz` (Linux x86_64) z bramką
  jakości (scenariusze zrzutów `rozmowa`, `wyglad`, `telefon` – ok), `.zip` z `hejka-im.exe` (Windows x86_64),
  jeden APK release dla `arm64-v8a`, `armeabi-v7a`, `x86_64` i `x86` (wersja 7001). APK debug x86_64
  sprawdzony na emulatorze (etap 13 G); nieuruchomione na telefonie ani na Windows. Poprawka
  `tools/build-android.sh`: brał pierwszy APK według ścieżki zamiast najnowszego – do `dist` trafiał stary
  APK debug z innej budowy (0.3.1, `.test`).
- ◐ Wydanie 0.8.0 (2026-12-11; API 3 wtyczek – etapy 8 i 9, poprawka otwierania rozmowy po odtworzeniu
  aktywności Androida): AppImage, `.deb` i `.tar.gz` (Linux x86_64) – bramka ok, pełny test okna przerwany
  na zrzucie 03 (czarne okno pod Xvfb po aktualizacji WebKitGTK – znany problem środowiska), scenariusze
  `rozmowa` i `telefon` uruchomione osobno – ok; `.zip` z `hejka-im.exe` (Windows x86_64, bez instalatora –
  brak NSIS); jeden APK release dla `arm64-v8a`, `armeabi-v7a`, `x86_64` i `x86` (ten sam klucz co 0.7.0,
  wersja 8000); dodatki – przykłady z `docs/przyklady` i `gg-3.3.hjk`. Bez Linuksa i Windows arm64 (brak
  narzędzi skrośnych). APK debug x86_64 sprawdzony na emulatorze; nieuruchomione na telefonie ani na Windows.
- ◐ Wydanie 0.8.2 (2026-12-11; bez 0.8.1): poprawki sieci z wtyczki wzorem dodatku GG dla AQQ – znacznik
  `[obrazek]` w podglądach i dymkach, zmiana hasła i usunięcie konta sieci ze strony konta, lista stanów sieci,
  pozycje zaznaczane w menu ikony sieci i okno „Konferencja <sieć>…”, nazwa konferencji w listach zamiast numeru;
  stan konta GG na dolnym pasku telefonu; okno rozmowy wczytane w tle na Androidzie. Paczki jak w 0.8.0:
  AppImage, `.deb` i `.tar.gz` (Linux x86_64) – bramka ok, pełny test okna znów przerwany na zrzucie 03 (czarne
  okno pod Xvfb, jak w 0.8.0), scenariusze `rozmowa`, `telefon` i `siec-wtyczki` osobno – ok; `.zip` z `hejka-im.exe` (Windows x86_64), jeden APK release dla
  `arm64-v8a`, `armeabi-v7a`, `x86_64` i `x86` (ten sam klucz, wersja 8002); dodatki – przykłady z
  `docs/przyklady` i `gg-3.4.hjk`. APK debug x86_64 sprawdzony na emulatorze; nieuruchomione na telefonie ani
  na Windows.
- ◐ Wydanie 0.8.3 (2026-12-11): API 3 sieci z wtyczki – okna zapisu i otwarcia pliku (import, eksport
  i czyszczenie listy GG), `http-request` z tokenem sesji, `open-url` i `open` po działaniu użytkownika, własne
  przyciski i pola wyboru w oknach wtyczki, własny awatar sieci (`avatar-set`/`avatar-saved`), polecenia wtyczki
  i „Zmień awatar…” w menu ikony sieci i w arkuszu telefonu. Paczki jak w 0.8.2: AppImage, `.deb` i `.tar.gz`
  (Linux x86_64) – bramka ok, pełny test okna pominięty (`--skip-test`, czarne okno pod Xvfb od 0.8.0),
  scenariusze `rozmowa`, `siec-wtyczki`, `gg` i `telefon` osobno – ok; `.zip` z `hejka-im.exe` (Windows x86_64),
  jeden APK release dla `arm64-v8a`, `armeabi-v7a`, `x86_64` i `x86` (ten sam klucz, wersja 8003); dodatki –
  przykłady z `docs/przyklady`, dodatek GG wydawany osobno. Nieuruchomione na telefonie ani na Windows.
- ✅ Dotknięcie powiadomienia o wiadomości otwiera rozmowę: identyfikator powiadomienia wraca z intencji
  (`ConnectionPlugin.kt`) kanałem do rdzenia, który zna rozmowę tylko dla własnych powiadomień (32 ostatnie).
- ✅ Układ pozostałych okien na wąskim ekranie (sprawdzone na emulatorze: konfiguracja pokoju z powiązaniami,
  wyszukiwanie, transporty, przeglądarka usług): panele jeden pod drugim, zawijana stopka, podmenu paska menu pod
  pozycją nadrzędną (obok wychodziło poza ekran).
- ✅ Menu kompaktowe jako domyślny styl okna głównego na telefonie (zamiast paska menu) – etap 5b „Styl okna
  głównego i menu kompaktowe”.
- ✅ Eksport kontaktów do miejsc bez ścieżki: dokument `content://` z okna „Zapisz jako” zapisuje system
  (`writeContent` w `ConnectionPlugin.kt`; adres i rozmiar sprawdza rdzeń).
- ◐ Sprawdzenie na prawdziwym telefonie i z serwerem z TLS (urzędy certyfikacji systemu) – 2026-12-07 z serwerem
  jix.im (konto użytkownika, za jego zgodą). Komputer (Xvfb): STARTTLS (SRV → port 5222) i TLS od początku (SRV
  `xmpps` → 443) z weryfikacją na certyfikatach systemu, lista kontaktów, opis i stan, rozmowa (do własnego
  zasobu), konsola XML (bez haseł) – działa; poprawione obcięte podmenu paska menu (255be12). Emulator (Android 16,
  wydanie 0.1.0): konto dodane w programie, ale **bez podanego serwera się nie łączy** (punkt niżej); z adresem IP
  w polu „Serwer” – STARTTLS z certyfikatem `jix.im` sprawdzonym na urzędach systemu Androida, lista, rozmowa,
  usługa pierwszoplanowa (proces niezamrożony w tle), powiadomienie o wiadomości z drugiego zasobu konta, gdy
  program jest w tle – działa. Hasło tylko w `secrets.json` (0600), nie w logach ani logcat. Po naprawie DNS
  (punkt niżej) emulator bez adresu serwera: konta z wymyślonym JID w `jix.im` (STARTTLS i TLS od początku)
  dochodzą do odrzucenia hasła – rekordy SRV odczytane (sama domena `jix.im` nie ma portów XMPP). Prawdziwy
  telefon (2026-12-08, Xiaomi 23013PC75G, Android 15, arm64; kopia debug `pl.hejka.im.test` obok wydania
  użytkownika, serwer testowy przez `adb reverse`): połączenie, lista, stan i opis kontaktu, rozmowa w obie
  strony (polskie znaki, emoji), powiadomienie o wiadomości na wierzchu i w tle, usługa pierwszoplanowa, proces
  niezamrożony w tle (> 1 min), dotknięcie powiadomienia otwiera rozmowę, systemowe Wstecz (widok → lista →
  tło), przytrzymanie kontaktu – menu, menu kompaktowe, wygląd systemowy jasny i ciemny przełączany na żywo
  z motywem telefonu, okna na wąskim ekranie (Ustawienia, Skórki, Dodatki, Wtyczki, Transfery, Wizytówka) –
  działa. Z kontem użytkownika (jix.im, za jego zgodą, zasób „Test”): STARTTLS z certyfikatem sprawdzonym na
  urzędach Androida, wysyłka obrazka przez HTTP File Upload, podgląd, „Pobierz” do Pobranych, „Uruchom”
  i „Folder odebranych” (wybór programu systemu) – działa po poprawkach niżej.
- ✅ Poprawki po teście na telefonie (2026-12-08): klient HTTP z ALPN `http/1.1` (wysyłka na serwery z XMPP i HTTPS
  na porcie 443 – wszystkie systemy); odebrane pliki w systemowych Pobranych, „Uruchom” i „Folder odebranych”
  przez system (wcześniej nie działały); bez dublowania komunikatu błędu wtyczki (V8 zaczyna `stack` od
  komunikatu); napis „Wygląd systemowy nie ma podglądu.” na stronie Skórki; na telefonie tytuł rozmowy bez
  powtórzonego JID (gdy nick to sam JID – odstępstwo od „nick - JID - opis” wzoru: wąski pasek widoku) i bez
  napisu o upuszczaniu paczek w oknie Dodatków.
- ✅ Konflikt zasobu (2026-12-09, etap 8b B): drugie połączenie z tym samym zasobem – pierwsze kończy się stanem
  „Rozłączony” i komunikatem jak w AQQ (od 2026-12-13; wcześniej „Konflikt zasobów…” jak w AQQ-RS) zamiast wzajemnego wyrzucania bez końca; błąd strumienia rozpoznaje podsłuch
  strumienia (`hejka-xmpp/src/tap.rs`), bo `tokio-xmpp` go nie przekazuje.
- ✅ Czarne okna po zamknięciu okna dialogowego (2026-12-13, Linux): WebKitGTK 2.54.4 wywraca wspólny proces stron
  wszystkich okien, gdy okno zamyka się z fokusem w polu tekstowym (zadanie metody wprowadzania po utracie fokusu
  trafia na zamkniętą stronę – `WebPage::resetInputMethodStateAfterBlur`, ślad z rdzenia). Objaw: po „Dołącz do
  pokoju” → OK lista i rozmowa czarne, okno pokoju bez treści (scenariusz `pokoje`). `common.js` przed `close()`
  i `destroy()` zdejmuje fokus i czeka 30 ms.
- ✅ Wtyczka, która rzuca wyjątek od razu przy starcie (poza obsługą zdarzeń), zostawała w stanie „działa” bez
  komunikatu – błąd z `onerror` Workera nadpisywała pierwsza odpowiedź na `ping` (2026-12-16). Program dopisuje
  po skrypcie znak `loaded`; błąd przed nim albo `pong` bez niego – wtyczka zatrzymana, stan „błąd przy starcie”
  (`failed`) z komunikatem i wierszem (scenariusz `wtyczki`, wtyczka „Wyjątek”).
- ✅ DNS na Androidzie: `hickory-resolver` czyta serwery DNS przez kontekst Androida (`ndk-context`), którego
  Tauri 2.11 (`tao` 0.35) nie ustawia (wcześniej panika, 255be12). Program ustawia go raz przy starcie
  (`platform::init_dns`: JavaVM i aktywność z `tao`, globalna referencja do kontekstu aplikacji przez `jni`
  z Tauri; `ndk-context` 0.1.1 – decyzja użytkownika 2026-12-07). Do ustawienia próba połączenia czeka do 5 s;
  gdy się nie uda – droga zapasowa bez SRV (`hejka_xmpp::dns`: domena konta albo podany serwer, adres z funkcji
  systemu `getaddrinfo`) i przyczyna z podpowiedzią w stanie konta. Hosty `localhost` w trybie bez szyfrowania –
  jako 127.0.0.1, bez resolvera.
- ◐ Szybkie poprawki baterii i kopii zapasowej (2026-12-28, zlecenie użytkownika; opis – `docs/ANALIZA.md`, „Android”
  i „Niezawodność połączenia”): reakcja na powrót i brak sieci, rzadsza praca w tle, hasła i klucze poza kopią systemu.
  ☐ telefon ARM; ☐ pomiar baterii; ☐ reakcja na sieć w sesjach dodatków.
