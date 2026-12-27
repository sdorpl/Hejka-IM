# Plan aktualizacji zrzutów na witrynie

Dotyczy https://hejka-im.github.io/ (`site/index.html`, część „Zrzuty ekranu”). Stan planu: ◐ Linux i skórki z 0.9.34 (2026-12-27); Windows i Android z 0.9.20
gotowe (2026-12-22); zostały zrzuty dodatkowe („nowy” w tabeli) i publikacja.
Termin (decyzja użytkownika 2026-12-21): po wydaniu następnej wersji po 0.9.19, z paczek tego wydania.

## Co jest nie tak z obecnymi

| System | Stan | Problem |
|---|---|---|
| Windows (do 0.9.19) | 3 wycinki zrzutów z 2026-12-09 (0.5.1) | widać prywatne konto i pseudonimy osób z publicznego pokoju, stary wygląd rozmowy, mały rozmiar |
| Linux (do 0.9.19) | 2 podglądy skórki z Xvfb (2026-12-09) | jedna wiadomość „Hej, to podglad skorki”, brak widoku „Powiadomienia”, nie widać pulpitu Linuksa |
| Android (do 0.9.19) | 6 zrzutów z emulatora (0.9.6) | „Kontakt 20”, „Grupa 13”, stary interfejs; połowę ekranu zajmuje klawiatura |

Pełny pulpit Windows z ikonami innych programów zdjęto ze strony 2026-12-21, a wycinki okien podmieniono 2026-12-22.

## Zasady

- Tylko dane pokazowe z `hejka-xmpp-testserver` i osobny katalog danych (`HEJKA_DATA_DIR`; Android: `pl.hejka.im.test`).
  Żadnych prawdziwych kont, pseudonimów, adresów, zdjęć osób ani powiadomień innych programów.
- Jedno wydanie programu na wszystkich systemach, ta sama historia i godziny rozmów zbliżone do siebie.
- Skórka Standard 2.6-modern wszędzie. Jedyny wyjątek to zrzut „Wygląd systemowy”.
- Prawdziwe okna danego systemu: bez makiet i bez podpisywania zrzutu z Xvfb jako pulpitu.
- Tło pulpitu gładkie, granatowe (`#1c2135`), bez ikon i z czystym paskiem zadań.

## Dane pokazowe (jeden zestaw)

Konto `jan@hejka.test`, opis „Kawa i do roboty”. Kontakty z nazwami, opisami i rysowanymi awatarami:

| Grupa | Kontakt | Stan | Opis |
|---|---|---|---|
| Znajomi | Ola | Wolny | Na kawie, zaraz wracam |
| Znajomi | Piotr | Zaraz wracam | Spacer z psem |
| Znajomi | Ewa | Rozłączony | – |
| Praca | Marta | Nie przeszkadzać | Spotkanie do 15:00 |
| Praca | Tomek | Połączony | – |

- Rozmowa z Olą o wyjeździe w góry: 6–8 wiadomości, odpowiedź z cytatem, reakcja, obrazek (własny rysunek albo zdjęcie
  na wolnej licencji), emotikona, „przeczytane”.
- Pokój „Wyjazd w góry” z tematem i czterema uczestnikami. Dwie nieprzeczytane wiadomości od Marty.

## Lista zrzutów

Nazwa pliku to miejsce na stronie. „Jest” oznacza podmianę pliku, „nowy” wymaga dopisania w `index.html`.

| Plik w `site/assets/img/` | Co widać | Miejsce |
|---|---|---|
| `linux/okna.webp` | lista i rozmowa z Olą obok siebie (góra strony, `og:image`) | jest |
| `windows/lista.webp`, `windows/rozmowa.webp` | lista, rozmowa z Olą | jest |
| `windows/pokoj.webp`, `windows/powiadomienia.webp` | pokój, widok „Powiadomienia” | jest |
| `windows/wyglad-systemowy.webp` | lista i rozmowa w wyglądzie systemowym z Acrylic (Windows 11) | jest |
| `windows/ustawienia.webp` | Ustawienia, strona skórek | nowy |
| `linux/lista.webp` | lista z grupami, opisami i nieprzeczytanymi | jest |
| `linux/rozmowa.webp` | rozmowa z Olą: cytat, reakcja, obrazek | jest |
| `linux/pokoj.webp`, `linux/powiadomienia.webp` | pokój, widok „Powiadomienia” | jest |
| `linux/pulpit.webp` | cały pulpit z listą i rozmową, na prawdziwym środowisku | nowy |
| `linux/rozmowa-wideo.webp` | okno rozmowy wideo z obrazem testowym | nowy |
| `android/lista.webp` | Kontakty | jest |
| `android/rozmowa.webp` | rozmowa z Olą, klawiatura schowana | jest |
| `android/pokoj.webp` | pokój, klawiatura schowana | jest |
| `android/powiadomienia.webp` | widok „Powiadomienia” (od 0.9.19) | jest |
| `android/emotki.webp` | wybór emotikon | jest |
| `android/skorki.webp` | wybór skórki | jest |
| `skorki/*-lista.webp` | lista z tymi samymi danymi w 7 skórkach | jest |

Rozmiary: okna Linuksa przy skali 200% (szerokość okna rozmowy ok. 1300 px), Windows przy skali 100% (ekran komputera), pulpit 1920×1080, telefon 1080×2400
zmniejszony do 720×1600. Na stronie trzeba wtedy poprawić `width` i `height`.

Film na stronie: `film/hejka-im.mp4` (1280×720, ok. 4 MB, pobiera się dopiero po kliknięciu) z okładką
`film/okladka.webp`. Wersja 1920×1080, rolka 9:16 i źródła animacji są poza repozytorium
(`Hejka-IM-wydania/promocja-2026-12`). Po zmianie wyglądu programu film trzeba złożyć od nowa.

## Kolejność

1. ✅ **Dane.** `tools/demo-data.py`: serwer testowy z nazwami kontaktów (`--contact nazwa:jid:Grupa:Nazwa`), rozmówcy,
   rysowane awatary i obrazek; polecenia `rozmowa`, `marta`, `pokoj`, `koniec` ze standardowego wejścia.
2. ◐ **Linux.** `tools/site-shots.sh <hejka-im> <katalog>` (Xvfb, skala 200%, program z paczki wydania): `lista`,
   `rozmowa`, `pokoj`, `powiadomienia`; `okna.webp` to lista i rozmowa obok siebie (góra strony i `og:image`).
   ☐ `pulpit.webp` (KDE Plasma w osobnej sesji, sposób niesprawdzony) i `rozmowa-wideo.webp`.
3. ✅ **Skórki.** To samo z `HEJKA_SITE_SKIN=docs/przyklady/<skórka>` i ustawieniem `{"skin": "<id>"}`.
   Podglądy w programie (`tools/skin-previews.sh`) mają nadal stare dane.
4. ✅ **Android.** Emulator `medium_phone` z `-read-only -no-snapshot` (nic się nie zapisuje, więc można wgrać prawdziwą paczkę
   `x86_64` jako `pl.hejka.im`), `adb reverse` do serwera i do jego portu plików, `--no-files --own-avatar 44
   --file-host pliki.localhost`. Konto dodane w oknie programu, nowy interfejs telefonu włączony w ustawieniach.
   Pasek stanu: tryb demo systemu, strefa: `adb shell cmd alarm set-timezone Etc/GMT…`.
5. ✅ **Windows.** Prawdziwy Windows 11 użytkownika przez RustDesk (Wine nie odtworzy okien WebView2). Program z paczki
   `zip` wydania, `hejka-xmpp-testserver` zbudowany dla Windows, Python i rysunki (`demo-data.py --draw`) w jednym katalogu
   tymczasowym; skrypt `tools/site-shots.ps1` uruchamia je obok zwykłej instalacji (własny katalog danych i profil
   WebView2), zasłania pulpit tłem i robi zrzuty na miejscu, bo obraz z okna RustDeska jest skompresowany.
   - Wygląd systemowy: `Start-Backdrop jasne`, `Start-App '{"appearance":{"system":true,"fluent":"acrylic"}}'`.
     Robić na Windows 11: Windows 10 maluje Acrylic także na niewidocznym brzegu okna i widać wokół niego jasny
     pas 7 px (☐ do poprawy w programie). Efekt ma tylko aktywne okno.
   - Windows 11: konsolę otwierać przez `conhost.exe powershell` (skrypt nie steruje oknem Windows Terminal).
   - Godziny na zrzutach to prawdziwa pora ich robienia: strefy nie da się podmienić zmienną `TZ` ani flagą WebView2.
   - Po pracy: `Stop-All` i usunięcie katalogu.
6. ◐ **Obróbka.** PNG bez strat zostaje poza repozytorium, na stronę idzie WebP:
   `magick zrzut.png -strip -quality 90 plik.webp`. Cel: do 150 KB na plik, do 1,5 MB na całą galerię.
7. ◐ **Strona.** Dopisać nowe pliki w `site/index.html`, poprawić rozmiary i opisy `alt`, uzupełnić tłumaczenia (`site/_jezyki/build.py --update`), uruchomić `tools/build-site.sh`
   (przerywa, gdy brakuje pliku), obejrzeć stronę przy 390, 820 i 1360 px.
8. ☐ **Publikacja.** Commit i push, potem `gh workflow run pages.yml -R Hejka-IM/hejka-im.github.io`
   (bez tego strona przebuduje się sama raz na dobę).

Bez użytkownika: wszystko poza zrzutem Acrylic/Mica, o ile powiodą się próby z kroków 2 i 5. Telefon użytkownika
nie jest potrzebny, wystarczy emulator. Publikacja (krok 8) po zgodzie użytkownika.

## Odbiór i odświeżanie

- Na żadnym zrzucie nie ma prawdziwych danych, błędów programu ani tekstu zastępczego.
- Każdy system ma co najmniej listę i rozmowę, wszystkie z tego samego wydania; tekst na zrzucie da się przeczytać
  po powiększeniu na stronie.
- Nowe zrzuty robimy, gdy zmieni się wygląd listy, rozmowy, telefonu albo skórki Standard, nie przy każdym wydaniu.
