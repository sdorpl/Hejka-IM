# Etap 5 – wygląd, emotikony, dźwięki, automatyka ✅

Spis etapów: [PLAN.md](../PLAN.md)

- ✅ Dodatki i paczki `.hjk` (odpowiednik `.aqq`; `hejka-theme`, odczyt ZIP na podstawie AQQ-RS): archiwum ZIP
  z opisem `addon.json` (rodzaje: skórka, emotikony, dźwięki), format dla autorów w `docs/DODATKI.md`,
  przykłady w `docs/przyklady/`, pakowanie `tools/pack-addon.py`. Limity (paczka 32 MiB, 512 plików, plik 16 MiB,
  razem 64 MiB – także po rozpakowaniu), ścieżki bez wyjścia poza katalog, bez nazw urządzeń Windows i powtórzeń
  różniących się wielkością liter; ZIP64 i szyfrowanie – odmowa. Instalacja atomowa (katalog roboczy z `fsync`,
  próbne wczytanie, `rename`; uszkodzona paczka nie rusza zainstalowanej wersji). Wejścia: Program → „Zainstaluj
  dodatek z pliku…”, upuszczenie pliku na okno, `hejka-im paczka.hjk`. „Instalator dodatków” (321×427): opis
  paczki, zastępowana wersja, „Włącz po instalacji”. Okno „Dodatki” (Program → Dodatki…): zakładki Skórki /
  Emotikony / Dźwięki, opis, instalacja, usuwanie (używany dodatek → wbudowany). Ustawienia → Dodatki (pulpit
  i przyciski „Dodatki…” stron Skórki / Emotikony / Dźwięki): instalacja z pliku i lista wszystkich dodatków
  z usuwaniem, bez osobnego okna – dla Flatpaka, AppImage i Androida (plik z okna wyboru systemu, bez dostępu do
  katalogów; na Androidzie bez filtra typu `.hjk`). Od 2026-12-24 okna „Dodatki” nie ma – całość jest stroną
  w Ustawieniach ([etap 8](08-wtyczki.md)). Nowa zależność `flate2`
  (decyzja użytkownika 2026-12-06), `base64` z zatwierdzonej listy.
- ✅ Własny format skórek: zmienne `--hk-*` i arkusz CSS (bez `@import`, `\` i adresów z sieci; obrazki z katalogu
  skórki jako `data:`), nakładane w każdym oknie jako arkusz konstruowany (CSP okien bez zmian dla stylów).
  Ustawienia → Skórki; zmiana działa od razu we wszystkich oknach. Uszkodzona skórka – komunikat i wygląd
  domyślny.
- ✅ Skórka wbudowana „Standardowy” = Standard „2.6-modern” (od 2026-12-07 domyślna, bez instalowania paczki;
  `hejka-theme::skin::builtin`, sprawdzana jak każda paczka): arkusze kompozycji z AQQ-RS przeniesione na klasy
  okien Hejki (MIT), bez grafik AQQ – gradienty karty „Ja”, grup, zaznaczenia, pasków; wiadomości jako pasy na
  całą szerokość (przychodzące / wysłane / komunikaty), na ekranach dotykowych dymki i większe pola. Odstępstwo
  od AQQ-RS: pasek menu zostaje na Androidzie (jedyna droga do poleceń). Źródło – przykładowa paczka
  `docs/przyklady/standard-2-6-modern/` (wzór dla autorów; program wbudowuje jej pliki przy kompilacji).
- ✅ **Domyślne rozmiary okien** (zgłoszenie użytkownika 2026-12-15: okna za małe): rozmiary ze wzoru (formularze
  przy 96 dpi i czcionce 8 pt) zostają w kodzie jako baza, a okno otwiera się 1,25 raza większe
  (`platform::WINDOW_SCALE`, `opening_size`), najwyżej na 90% ekranu, nie mniejsze niż jego najmniejszy rozmiar;
  okno listy – tak samo przy pierwszym uruchomieniu (zapisany rozmiar użytkownika bez zmian). Odstępstwo od wzoru:
  treść Hejki (czcionka i odstępy skórek) nie mieści się w rozmiarach AQQ. Scenariusze zrzutów klikają we
  współrzędne dla rozmiarów wzoru – `HEJKA_TEST_WINDOW_SCALE=1` w `tools/screenshots.sh` (inna wartość pokazuje
  rozmiary domyślne). Test `opening_size_scaled_and_bounded`. 2026-12-19 (prośba użytkownika): skala 1,5,
  okno rozmów domyślnie 864×486 (16:9), za duże na ekran – zmniejszane z zachowaniem proporcji.
  2026-12-27 (prośba użytkownika): okno rozmów 1200×675, rozmowa audio/wideo 840×720 (`DEFAULT_SIZES`); rozmiar zapisany
  wcześniej i nie większy od nowego domyślnego ustępuje mu raz (`WindowGeometry::rev`). Poprawki: przyciski rozmowy
  audio/wideo ucięte na dole przy ramce skórki (`100vh`), okno listy na Linuksie bez skali przy pierwszym uruchomieniu,
  listy „Przeglądarki usług” i „Wyszukiwania kontaktów” nie zajmowały szerokości (atrybut `style` poza CSP).
- ✅ **Zapamiętane rozmiary i położenie okien** (2026-12-19, ponad wzór): wszystkie okna komputera poza listą
  (osobno, `main_window`), dymkiem, dzwonieniem i ekranem powitalnym – `settings.windows` (etykieta → rozmiar treści
  bez własnej ramki i położenie w px logicznych), zapis przy zamykaniu okna i przy wyjściu z programu, rozmiar
  tylko dla okien o zmiennym rozmiarze, położenie tylko gdy trafia na któryś ekran; zminimalizowane – bez zapisu,
  zmaksymalizowane – tylko położenie. Granice w `Settings::sanitize` (etykiety `a-z0-9-`, 64 okna).
- ✅ **Dymki systemu** (2026-12-19, prośba użytkownika): na komputerze domyślnie powiadomienia pulpitu
  (`app/src/sysnotify.rs`): Linux – D-Bus `org.freedesktop.Notifications` (KDE Plasma, GNOME; kliknięcie otwiera
  rozmowę, treść bez znaczników), Windows – powiadomienia WinRT z kliknięciem, macOS – Centrum powiadomień.
  Opcja `notify.system` (Ustawienia → Powiadomienia); wyłączona albo bez usługi powiadomień – dymek programu
  w prawym dolnym rogu. Test okien – `HEJKA_TEST_OWN_POPUPS=1` (dymek programu). ☐ Sprawdzenie na Windows i GNOME.
- ✅ **Logo „H!…”** (2026-12-19, prośba użytkownika): w dymku pochylony napis „H!” i trzy kropki – skrót nazwy
  Hejka IM (`app/icons/src/make_icon.py`, wszystkie ikony i strona). Ikona Androida maskowalna: tło – pełny granat,
  pierwszy plan – sam dymek w bezpiecznym kole 66/108 dp, warstwa jednobarwna (ikony motywowe Androida 13+),
  okrągła dla starszych systemów (`make_icon.py --android`). ☐ Sprawdzenie na telefonie.
- ✅ **Wszystkie skórki w programie** (2026-12-08): przykładowe skórki z `docs/przyklady/` są wbudowane obok
  „Standardowego” (`hejka-theme` `build.rs` → `bundled`, bez kopiowania do katalogu danych; sprawdzane przy
  użyciu jak paczka, test – każda skórka przykładowa wbudowana, poprawna, z podglądami). Nie da się ich usunąć;
  paczka o tym samym identyfikatorze zastępuje wbudowaną w tej samej albo nowszej wersji, starsza – odmowa
  instalacji (kopia sprzed wbudowania zostaje na dysku, nieużywana). Nowe skórki na wzór kompozycji AQQ, których
  brakowało – własny CSS i własne nazwy, bez grafik AQQ (jak „Srebrna 7”): **Neonowa** (wzór Black Magic AQQ 3.0:
  czerń i neonowy błękit), **Różana** (wzór Sweet Dreams AQQ 3.0: róż i fiolet, na szablonach „Srebrnej 7”),
  **Grafitowa** (wzór ProStandard AQQ 2.6: grafit i żółć). Kompozycje AQQ 3.0 mają teraz odpowiedniki wszystkie
  (Standard – „Standardowy” i „Standard 0.3”, AQQ7 – „Srebrna 7”).
- ✅ **Skórki na wzór AQQ 2.0** (2026-12-09): „Srebrna 7”, „Standard 0.3”, „Grafitowa”, „Neonowa” i „Różana”
  przepisane od nowa według zrzutów oryginalnego AQQ (AQQ-RS `screenshots/aqq-orig/`) i podglądów kompozycji –
  własna ramka okien (szkło Windows 7 w „Srebrnej 7”), układ pasków, grup, zaznaczenia i wiadomości jak we
  wzorze, zastępczy awatar z sylwetką; opis w `docs/ANALIZA.md`. Odstępstwa: bez grafik AQQ (tła, logo, ikony
  stanów z logo).
- ✅ **Rysowany zastępczy awatar każdej skórki** (2026-12-27): plik `awatar.svg` w katalogu skórki, własne rysunki, bez
  filtrów SVG. Osobny motyw w każdej: Standard – postać ze złotym kołnierzem, Grafitowa – metal i żółte światło,
  Linie – jedna kreska, Neonowa – świecący zarys, Nocny granat – księżyc i gwiazdy, Różana – kwiat we włosach,
  Srebrna 7 – szkło, Standard 0.3 – złota głowa na tle promieni. Własne skórki bez rysunku mają dalej znak programu
  z `--hk-avatar-fg`/`--hk-avatar-bg`. Wiersz „Powiadomień” z literą nie pokazuje rysunku pod spodem.
- ✅ **Ramki skórek i rozmyte szkło** (zlecenie użytkownika 2026-12-27): „Standard 0.3” 2.3,
  „Grafitowa” 2.3, „Neonowa” 2.3 i „Różana” 2.5 rysują ramkę jak „Standardowy” – linia 1 px, pasek tytułu
  i zaokrąglenia programu, ze skórki tylko kolory i przyciski. „Srebrna 7” 3.3 zostaje przy szkle,
  z tłem rozmytym jak w Windows 7 (KDE Plasma na Waylandzie, `app/src/blur.rs`; GNOME, X11 i Windows – szkło bez rozmycia). Poprawka programu: przy
  `frame_transparent` kolor linii `<html>` ze skórki nie rysuje już prostokąta wystającego poza zaokrąglone rogi. „Linie” i „Nocny granat” mają nadal ramkę systemu.
- ✅ **„Srebrna 7” 3.0 na wzór Windows 7 Aero** (2026-12-21): ramka Aero (szkło z połyskiem, przyciski okna
  Windows 7), pasek widoków i zakładki rozmów na szkle, paski jak w Eksploratorze, ikony z paczki Fugue Icons
  (CC BY 3.0; od 3.2 Oxygen Icons – etap 5c, H); opis w `docs/ANALIZA.md`. `tools/skin-previews.sh` – okno rozmowy nie jest już czarne (bez
  `WEBKIT_DISABLE_COMPOSITING_MODE`), stała skala okien, margines cienia ścinany tylko, gdy jest.
- ✅ **Przezroczysta ramka i kształt awatarów** (2026-12-09): `skin.frame_transparent` – tło `<html>` przezroczyste,
  szkło i zaokrąglenia skórka rysuje na `#frame-bg` (wzór: AQQ-RS, `#sk-frame-bg`; „Srebrna 7” – szkło Windows 7
  z zaokrąglonymi rogami); okna komputera mają przezroczyste tło WebView od utworzenia (Linux – wymaga
  kompozytora). `skin.avatar` – `square` albo `circle`; awatar zawsze 1:1 (rozmiar z `width`), „Różana” – koło.
  Poprawka: klasa pustej listy `.empty` nie rozciąga już awatara bez obrazka. `skin.frame_shadow` – cień ramki:
  okna większe o margines cienia (wzór: FORMOFFSET w AQQ-RS), ramka wcięta o `--hk-sh`, przy zmianie skórki
  widoczna ramka zostaje na miejscu, zapisane położenie okna listy – położenie ramki; bez cienia po
  maksymalizacji; „Srebrna 7” – cień 12 px. Odstępstwo: kliknięcia w cień nie przechodzą do okna pod spodem
  (Tauri nie ma kształtu okna).
- ✅ **Zestawy ikon skórek** (2026-12-09; wzór: katalog `Icons/` kompozycji AQQ, brakujące – z kompozycji
  domyślnej): `skin.icon_set` – katalog z ikonami `<nazwa>.svg|png` według spisu kontraktu, `skin.icons` nadpisuje
  pojedyncze, brakujące – z zestawu skórki domyślnej (wbudowanego). Ikony paska widoków („Kontakty”, „Czaty”)
  weszły do spisu (`view-contacts`, `view-rooms`), więc skórka podmienia też je. „Srebrna 7” – zestaw `ikony/`.
- ✅ **Dźwięki skórek** (2026-12-09; wzór: katalog `Sound/` kompozycji AQQ): `skin.sound_set` – katalog
  `<zdarzenie>.ogg|mp3|wav`; zestaw-dodatek może też podać katalog (`"sounds": "katalog"`). Kolejność: wybrany
  zestaw → dźwięki skórki (opcja „Dźwięki skórki”, domyślnie włączona; nie przy wyglądzie systemowym) → zestaw
  wbudowany (tony). Zmiana skórki przeładowuje dźwięki bez restartu. „Srebrna 7” – własne, syntezowane dzwonki
  (pierwsza i przychodząca wiadomość, prośba o uwagę, kontakt dostępny).
- ✅ Emotikony: zestaw wbudowany ze znaków Unicode (bez grafik), zestawy z paczek (obrazki albo tekst), kilka
  zestawów naraz z priorytetem; w rozmowach i opisach kontaktów na liście (opcje), „Restrykcyjnie”, adresy bez
  zmian; zamiana tylko na węzły DOM. Okno wyboru – warstwa nad polem wpisywania (przycisk „Emotki”, zakładka na
  zestaw, wstawia pierwszy wyzwalacz).
- ✅ Dźwięki: 8 zdarzeń (pierwsza / przychodząca / wysłana wiadomość, w pokoju przychodząca / wysłana, kontakt
  dostępny, prośba o autoryzację, okno powiadomienia – od etapu 3), włączanie, głośność, zestaw, wyciszanie
  zdarzeń, „Graj”; zestaw wbudowany – tony syntezowane (Web Audio), zestawy z paczek – OGG/MP3/WAV. Ten sam
  dźwięk najwyżej co 2 s (wiele kontaktów dostępnych po połączeniu).
- ✅ Automatyka: po N min bez aktywności „Połączony”/„Wolny” → „Oddalony”, po M min → „Nieobecny” (domyślnie 5
  i 15, 0 – wyłączone), powrót przy aktywności; stan zmieniony ręcznie w międzyczasie zostaje. Aktywność – ruch
  myszy i klawisze w oknach programu (jak AQQ-RS; AQQ mierzył bezczynność w całym systemie – wymagałoby to
  kodu dla każdego systemu osobno).
- ✅ Ukrywanie niedostępnych – od etapu 1 (Kontakty → Pokaż niedostępnych, Ustawienia → Ogólne); 2026-12-08 –
  także osobno dla każdej grupy, jak w AQQ: kropka po prawej stronie nagłówka grupy („Pokaż/Ukryj kontakty
  rozłączone”, wzór `CC_GROUPVIS`) i pozycja w menu grupy.
- ✖ Autouzupełnianie emotek (`frmCompletion`), emotki tymczasowe z Gadu-Gadu, emotki w Centrum Powiadomień,
  przezroczystość okien, czcionki – poza zakresem pierwszego wydania; zabezpieczenie hasłem przy bezczynności –
  razem z hasłem profilu (nie planowane). Ekran powitalny i „Dostosuj wygląd” (kolorystyka) – etap 5b.
- ☐ (wraca na zlecenie użytkownika 2026-12-23 – opis i zakres w 12a) Rejestracja typu pliku `.hjk` w systemie (dwuklik w menedżerze plików) – przy pakietach; gdy program już
  działa, drugie uruchomienie z paczką otwiera drugą kopię (jedna kopia programu wymaga wtyczki
  `single-instance` – decyzja przy pakietach).
