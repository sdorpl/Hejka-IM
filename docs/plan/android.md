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
- ✅ **R8 – szablony Lit i jeden moduł widoków** (zlecenie użytkownika 2026-12-19; wydane od 0.9.17):
  - ✅ Nawigacja widoków w jednym pliku `app/ui/views.js`: `HejkaView` (strona – ramka widoku, podmiana API Tauri
    na API okna głównego, tytuł, własny pasek, komunikat po zamknięciu, Wstecz strony, znacznik „Napisz”) i
    `HejkaViews.host` (stos ramek okna głównego, animacje, zapas rozmowy, wiadomości ramek, Wstecz widoku na
    wierzchu). Z `main.js`, `common.js`, `mobile.js` i `chat.js` zniknęły bezpośrednie `window.parent.*` i
    `postMessage`; `views.js` wczytuje każde okno przed `common.js`. Zachowanie bez zmian. Sprawdzone: zrzuty
    `zablokowani`, `telefon-widoki`; stos ramek – test strony w Chrome (otwarcie, kolejność, zły adres, tytuł,
    pasek, komunikat, Wstecz najpierw w ramce, `close()` przez API Tauri, zamknięcie przez rdzeń). ☐ emulator.
  - ✅ Lit 3.3.3 (BSD-3-Clause) bez bundlera: `app/ui/vendor/lit-all.min.js` + moduł `app/ui/lit.js` (`window.Lit`
    bez funkcji surowego HTML); tylko `html` + `render` do zwykłego DOM okna (bez Shadow DOM – działają skórki i CSP).
    Pierwsze okno: lista w „Liście zablokowanych” (`blocked.js`).
  - ✅ **Lista przepisana na Lit** (spis 2026-12-19, skończone 2026-12-22 w 0.9.22; w nawiasie – liczba wywołań `h()` w pliku). Zasada:
    funkcje `render*()`, które czyszczą kontener (`replaceChildren`) i składają go z `h()`, zamieniamy na jeden
    szablon `html` + `render` (`repeat` z kluczem dla list). **Nie** przepisujemy szkieletów skórek
    (`templates/*.html`, `Hejka.fragment()` – kontakt, grupa, konto, wiadomości, uczestnik, pokój, zdarzenie,
    dymek, podpowiedź): to kontrakt skórek; Lit buduje tylko kontener i wstawia gotowe węzły z `fragment()`.
    1. Wspólne części (najpierw – używa ich wiele okien):
       - ✅ `forms.js` (89) – formularze danych XEP-0004 (`HejkaForms.render`: komendy ad-hoc, rejestracja,
         wyszukiwanie w katalogu, ustawienia pokoju) i ich `show()`.
       - ✅ `common.js` (71) – `askForm`/`ask`, `popup` (menu i podmenu), `actionSheet`, `sheet`, `objectHead`,
         `noticeBar`, `buildFrame` (własna ramka okna, przyciski ramki). Bez `h()` samego (zostaje dla drobnych węzłów).
       - ✅ `mobile.js` (59) – pasek dolny (`drawBar`), `list()` (wspólna lista sekcji telefonu), szuflada / arkusze.
       - ✅ okna i strony wtyczek: ✅ `plugin-view.js` na Lit; ✅ `plugin-dialog.js` – własne `createElement`
         (treść od wtyczki – tylko tekst i atrybuty, nigdy surowy HTML).
    2. Okna małe (szybkie, jeden `render`):
       - ✅ `search.js` (10) – katalogi i wyniki; ✅ `transfers.js` (9) – lista transferów (często odświeżana –
         największy zysk z `repeat`); ✅ `news-sources.js` (7); ✅ `addon-install.js` (7); ✅ `disco.js` (6) –
         drzewo usług; ✅ `archive.js` (6) – lista rozmów i dni (wiadomości zostają przez `fragment()`);
         ✅ `impexp.js` (5); ✅ `appearance.js` (5); ✅ `register.js` (4); ✅ `favorites.js` (4); ✅ `console.js` (4);
         ✅ `adhoc.js` (4); ✅ `plugins.js` (4); ✅ `vcard.js` (3); ✅ `tasks.js` (3); ✅ `room-config.js` (3);
         ✅ `profile-avatar.js` (3); ✅ `delivery.js` (2); ✅ `room-join.js`, `room-create.js` (1); ✖ `popup.js` (1) – sam szablon skórki `toast` (`fragment()`), zostaje.
         Przepisane 2026-12-20 (gałąź `lit`): listy przez `repeat`, pasek „Wyślij jako” w `delivery.js` z formami
         wtyczek w jednym szablonie; pojedyncze komunikaty w `#form` (wypełnia `forms.js`) zostają na `h()`.
         Druga paczka 2026-12-20: transfery (przycisk „⋮” telefonu w szablonie – `Hejka.moreFire`), wyszukiwanie,
         źródła, instalator, usługi, archiwum, polecenia wtyczek w menu Program, ekran dzwonienia (okno główne
         wczytuje `lit.js`). Uwaga: `render()` Lit nie czyści kontenera – kontener w HTML ma być pusty.
       - ✅ `ringing.js` (15) – okienko połączenia przychodzącego (desktop) i ekran na telefonie.
    3. Okna średnie:
       - ✅ `addons.js` (51) – ✅ karta „Dla twórców skórek”; ✅ lista dodatków i karta wtyczki (`render`, `renderPlugin`).
       - ✅ `settings.js` (28) – ✅ serwery STUN/TURN; ✅ strony ustawień: `renderOptions`, `renderMedia`, `renderFluent`, `renderAddons`/
         `renderAllAddons`, `renderSkinPreview`, `renderAccounts`, `renderSecurity`, `renderAssociations`.
       - ✅ `chat-find.js` (29) – wyszukiwanie w rozmowie i lista poleceń (`renderActions`).
       - ✅ `events-view.js` (12) – ✅ nowy widok telefonu (`renderModern`); ✅ widok „Powiadomienia” (`render`, `rowHead`; wiersze przez `fragment("event")`).
       - ✅ `rooms-view.js` (29) – przeglądarka pokoi: ścieżka, drzewo, serwery (`renderPath`, `renderTree`,
         `renderServers`; pokoje przez `fragment("room")`).
    4. Okna duże (na końcu, po kawałku, każdy z osobnym zrzutem / sprawdzeniem na emulatorze):
       - ✅ `main.js` (75) – okno główne: `renderHeader`, `renderAccountCard`, `renderResources`, `renderUnreadSum`,
         `renderAuthRequests`, `renderSort`, `renderCompactLabel`, `renderFavoriteRooms`, `showOffers`,
         `showTip`; lista kontaktów (`renderRoster`/`fillChunk` – wczytywanie porcjami i wydajność z gałęzi
         roster-perf zostały: 2000 kontaktów rysuje się tak samo szybko – od nowa ok. 50 ms, bez zmian ok. 4 ms).
       - ✅ `chat.js` (119) – okno rozmowy: ✅ `renderTabs`, `renderContext`, `renderTree` (drzewo kanałów
         wtyczek) – 2026-12-22; ✅ `renderHead`, `renderStatus`, `renderStranger`,
         `renderRoom`/`showOccupants`, `renderSending`, `renderOffers`,
         `renderSuggest`; lista wiadomości (`renderMessages`, `showOlder`, `refreshMessages`)
         – bez zmian: dymki zostają na `fragment()`, a przewijanie i dociąganie historii bez zmian.
    Świadomie na `h()` (gotowe elementy wkładane w szablony skórek, tysiące sztuk albo żyjące dłużej niż jedno rysowanie):
    części wiersza kontaktu i porcje listy w `main.js`, dymki z załącznikami, galerią, reakcjami i odtwarzaczem w `chat.js`,
    `popup.js` (szablon `toast`).
    Poza listą (bez ręcznego DOM albo rysowanie na płótnie): `splash.js`, `cert.js`, `call.js`, `avatar.js`,
    `views.js`, `lit.js`.
  „Działanie w tle”.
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
