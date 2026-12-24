# 12f – naklejki ◐ (zlecenie użytkownika 2026-12-24)

Spis etapów: [PLAN.md](../PLAN.md)

Zlecenie: obsługa naklejek w programie, rozbudowa `libdiscord-rs` i dodatku Discord. Gałąź `naklejki` w trzech
repozytoriach (program, dodatek, biblioteka).

**Stan przed etapem:** program nie zna naklejek. Dodatek zamienia odebraną na tekst `[naklejka: nazwa]`, wysyła z okien
z listą nazw (serwer – do 16), ma ulubione i zarządzanie naklejkami serwera. Biblioteka wysyła i zarządza, ale nie miała
adresów plików, rodzajów ani naklejek w stanie serwera.

**Decyzje**

- ✅ API wtyczek, część A (A1–A5) – zgoda użytkownika 2026-12-24.
- ✅ XMPP (XEP-0449) pominięte 2026-12-24, ale kod ma być na nie gotowy: rdzeń, zdarzenia, okno i pamięć plików nie
  znają wtyczek; nowe źródło dokłada się w `app/src/stickers.rs` (`source`).
- ✅ GIF-y – zgoda użytkownika 2026-12-24 na API z części G i host `images-ext-1.discordapp.net` w dodatku.
- Lottie: `lottie-web` 5.13.0, wariant `lottie_light_canvas` (MIT, 203 KB, bez `eval`), dołączony jak Lit.
  Sprawdzone 2026-12-24 w WebKitGTK z CSP programu: prosta animacja rysuje się bez naruszeń; prawdziwa naklejka
  Discorda i WebView Androida – nie sprawdzone. Wątek roboczy wyłączony. Odrzucone: pełny `lottie` (`eval` wyrażeń).

**A – API wtyczek (API 3)**

Neutralne dla sieci; `host.stickers` w `start` (`{ "formats": ["png", "apng", "gif", "webp", "lottie"], "max": 1048576 }`)
oznacza obsługę. Bez nowego pola w opisie wtyczki, więc nowy dodatek instaluje się w starszym programie. Identyfikator
jak emoji (`a-z 0-9 _ -`), ale do 64 znaków (zmieści skrót SHA-256 pliku z XMPP), nazwa – dowolny tekst do 64 znaków.

- ✅ A1 Odbiór: pole `stickers: [{ "id", "name" }]` (do 4) w `message`, `room-message`, `message-correct`,
  `history-message` i pozycji `history-page`; `body` może być wtedy puste. Program sam dopisuje znacznik
  `{sticker:<id>:<nazwa>}` w osobnym wierszu treści; taki sam tekst wpisany przez rozmówcę zostaje zwykłym tekstem.
- ✅ A2 Plik: zdarzenie `sticker-get` `{ id }` → akcja `sticker-image` `{ id, data }` (base64 albo `null`, do 1 MiB, rodzaj
  po zawartości) – jak `emoji-get` / `emoji-image`, z pamięcią na dysku.
- ✅ A3 Zestawy: akcja `sticker-set` `{ set, name, items: [{ id, name, tags? }], favorites? }` (do 500 pozycji, 200 zestawów);
  `tags` – słowa do szukania; `favorites: true` – zestaw ulubionych konta, na początku okna wyboru.
- ✅ A4 Wysyłanie: pole `sticker` w zdarzeniach `send-message` i `room-send` (`body` puste, `id` i `reply_to` jak
  zwykle, błąd przez `message-error`). Tylko naklejka z zestawu podanego przez wtyczkę.
- ✅ A5 Ulubione: zdarzenie `sticker-favorite` `{ id, on }` (menu naklejki), gdy wtyczka podała zestaw `favorites`;
  wtyczka odpowiada nowym `sticker-set`.

**B – program**

- ✅ B1 Rdzeń `hejka-core::sticker`: znacznik, sprawdzenie pliku (obrazek po nagłówku; Lottie – JSON z limitem rozmiaru,
  warstw i wymiarów, bez zewnętrznych zasobów), pamięć na dysku z limitem.
- ✅ B2 Rozmowa: naklejka bez dymku, do 160 px; animacja tylko, gdy widoczna, i bez niej przy ograniczonym ruchu w systemie.
- ✅ B3 Archiwum, starsza historia – obrazek; cytat, powiadomienie, lista ostatnich, kopiowanie – `[naklejka: nazwa]`.
- ✅ B4 Wybór: zakładka „Naklejki” w oknie emotek (zestawy, ulubione, szukanie, ostatnio używane), także na telefonie;
  wybór od razu wysyła.
- ◐ B5 Testy wejść, zrzuty okien, SDK (`WTYCZKI.md`), `ANALIZA.md` ✅; zostały: telefon i prawdziwe konto Discorda.

**C – libdiscord-rs**

- ✅ C1 `model::StickerFormat`, `sticker_url` (PNG/APNG, Lottie z CDN; GIF z `media.discordapp.net`), `Sticker::format`,
  `url`, `is_available`; naklejki serwera w `PartialGuild::stickers`.

**D – dodatek Discord**

- ✅ D1 Naklejki serwerów w pamięci konta, także po zmianie na żywo; ulubione z nazwą i serwerem zamiast numeru.
- ✅ D2 Odebrane naklejki, pobieranie plików (kolejka jak emoji), zestawy serwerów, paczek Discorda i ulubionych;
  na starszym programie zostaje `[naklejka: nazwa]` i obecne okna.
- ✅ D3 Wysłanie z okna rozmowy z odpowiedzią na wiadomość; brak prawa (Nitro, uprawnienie kanału) – czytelny błąd.

**E – XMPP** ✖ na razie (XEP-0449: naklejka to plik XEP-0447 z oznaczeniem, paczki na koncie przez PEP).

**G – GIF-y (API 3)**

Zakładka „GIF-y” obok naklejek: popularne, szukanie, ulubione, wybór wysyła. Wysłany GIF to zwykła wiadomość
z adresem, więc wysyłanie nie wymaga zmiany API. `host.gifs` w `start` oznacza obsługę; bez zmian w opisie wtyczki.

- ✅ G1 Akcja `gif-support` `{ name, favorites }` po połączeniu: konto ma wyszukiwarkę GIF-ów (`name` – np. nazwa
  dostawcy do pola szukania, do 64 znaków; `favorites: true` – ma też ulubione). Bez niej zakładki nie ma.
- ✅ G2 Zdarzenie `gif-search` `{ request, list, query }` (`list`: `trending`, `search`, `favorites`; `query` do 100 znaków)
  → akcja `gif-results` `{ request, items: [{ id, url, name, width, height }] }` (do 50) albo `{ request, error }`. Liczy się
  odpowiedź na ostatnią prośbę; brak odpowiedzi przez 15 s – błąd w oknie.
- ✅ G3 Zdarzenie `gif-get` `{ id }` → akcja `gif-image` `{ id, data }` (base64 albo `null`, do 2 MiB, tylko GIF, WebP, PNG
  i JPEG) – podgląd w siatce, gdy widoczny; pamięć tylko do zamknięcia programu.
- ✅ G4 Zdarzenie `gif-favorite` `{ id, on }`, gdy `favorites: true`.
- ✅ G5 Pole `media` także w `message-correct`: Discord dosyła obrazek odnośnika osobną poprawką, więc bez tego odebrany
  na żywo GIF byłby samym adresem (w historii wystarcza obecne `media`). Tylko z pustym `body`: pierwszy plik zastępuje treść
  wiersza dopiero po pobraniu i bez znaku „poprawiona”; nieudane pobranie albo wcześniejsza poprawka zostawiają treść.

- ✅ G6 Program: `app/src/gifs.rs`, `app/ui/gifs.js` (trzecia zakładka okna emotek, podglądy w pamięci do 40 MiB).
- ✅ G7 Dodatek: `src/gifs.rs`, host `images-ext-1.discordapp.net` na liście `http` (zgoda użytkownika 2026-12-24).
- ☐ G8 Prawdziwe konto: z jakich serwerów Discord podaje podglądy wyszukiwarki. Podgląd spoza serwerów dodatku to dziś
  kafelek z nazwą i wpis z nazwą serwera w dzienniku dodatku. Do sprawdzenia też, czy obrazek odebranego GIF-a się rusza.
