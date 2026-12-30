# Żądania HTTP wtyczek JS – akcja `http-request` ◐ (zlecenie użytkownika 2026-12-25, od 0.9.28)

**Po co.** Wtyczki JS mają tylko `http-get` i `http-post`: bez nagłówków, bez innych metod, a odpowiedź inna niż 2xx
to sam błąd, bez treści z powodem. Wtyczki sieci mają `http-request` od API 3. Wtyczka „Gofile” (1.2.0) nie może przez
to usuwać plików (`DELETE /contents`) ani ustawiać hasła i daty wygaśnięcia folderu (`PUT /contents/{id}/update`),
a token konta musi podawać w adresie zapytania `GET` zamiast w nagłówku.

**Zgodność.** Nic nowego w `addon.json` – starszy program instaluje paczkę i odrzuca samą akcję; wtyczka sprawdza,
czy jest `hejka.http.request`, i ukrywa funkcje, których program nie ma. `http-get` i `http-post` bez zmian.

## Program

- ✅ **H1. Akcja** `http-request` (API 3, uprawnienie `http`) w `app/src/plugins.rs`:
  - `method` – `GET`, `POST`, `PUT`, `PATCH`, `DELETE`; `url` – jak w `http-get` (`https://`, host z `plugin.http`);
  - `headers?` – do 16, ta sama lista nazw co u wtyczek sieci (wspólna funkcja
    `check_headers` w `crates/hejka-wasm/src/session/httpreq.rs`);
  - `body?` – tekst do 12 KiB (jak `http-post`; cała akcja do 16 KiB), typ treści w nagłówku `Content-Type`; przy `GET`
    treść jest błędem; `max?` – jak w `http-get` (domyślnie 64 KiB, najwięcej 256 KiB).
- ✅ **H2. Wynik** `{ status, headers, body }` z każdym kodem, także 3xx–5xx (ocenia wtyczka); `headers` – tylko nazwy
  przepuszczane wtyczkom sieci (`reply_header_allowed`), `body` – tekst UTF-8. Błąd akcji – tylko połączenie, limit
  czasu albo za duża odpowiedź. Wysyła istniejące `hejka_xmpp::http::request`.
- ✅ **H3. Granice**: bez przekierowań, ciasteczek i adresów lokalnych, pośrednik z ustawień sieci – jak w `http_call`;
  wartości nagłówków (tokeny) nie trafiają do komunikatów błędów ani dziennika; obowiązują ogólne limity akcji
  (20 naraz, 5 na sekundę). W teście okna zapytania wszystkich wtyczek JS idą na serwer testowy
  (`HEJKA_TEST_PLUGIN_HTTP`), dotąd robiło to tylko wysyłanie plików.
- ✅ **H4. Obiekt `hejka`** (`app/ui/plugins.js`): `hejka.http.request(url, { method, headers, body, max })`.
- ✅ **H5. Testy**: granica akcji (metoda, host spoza listy, `http://`, zabroniony nagłówek, znak sterujący w wartości,
  treść przy `GET`, za duża treść, brak uprawnienia), kod 4xx z treścią na serwerze testowym, brak tokenu w błędzie.

## SDK i wtyczka

- ✅ **H6. SDK** (`../Hejka-IM-SDK/docs/WTYCZKI.md`): tabela akcji, uprawnienie `http`, lista `hejka.*`, wersja programu,
  od której działa; potem `tools/sdk-site.py` i `tools/sync-sdk.py`.
- ◐ **H7. Gofile 1.3.0** (wydane z programem 0.9.34) (`../Hejka-IM-Gofile`), na programie z H1–H4: usuwanie pliku z Gofile z potwierdzeniem (tylko
  wpisy z identyfikatorem pliku, czyli od 1.2.0, i konto, które go wysłało), hasło i data wygaśnięcia folderu, token
  w nagłówku zamiast w adresie. Przy koncie gościa i bezpłatnym wygaśnięcie **trwale usuwa** folder z plikami – okno
  musi to napisać. Na starszym programie te przyciski są ukryte.
  Kod i testy bez sieci ✅, zapytania sprawdzone osobnym skryptem na prawdziwym Gofile ✅, test okna `wtyczki-pliki` ✅ (konto
  gościa przez `http-request`, plik z tokenem); ☐ okna listy, folderu i konta w programie
  i na telefonie. Gofile 1.3.0 jest na `main` repozytorium dodatku (wypchnięte 2026-12-25), a paczka
  jest dołączona do wydań 0.9.34 i 0.9.35.

## Decyzje użytkownika (2026-12-25)

- Uprawnienie bez zmian: `http` („Pobieranie i wysyłanie danych”) – hosty i tak pokazuje instalator, a paczkę z nieznanym
  uprawnieniem starszy program by odrzucił. Zainstalowane wtyczki dostają nowe metody bez pytania, tylko dla swoich hostów.
- Działa od najnowszej niewydanej wersji, czyli 0.9.28.
