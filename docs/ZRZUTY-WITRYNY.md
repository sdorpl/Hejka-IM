# Plan aktualizacji zrzutów na witrynie

Dotyczy https://hejka-im.github.io/ (`site/index.html`, część „Zrzuty ekranu”). Stan planu: ☐ do zrobienia, 2026-12-21.
Termin (decyzja użytkownika 2026-12-21): po wydaniu następnej wersji po 0.9.19, z paczek tego wydania.

## Co jest nie tak z obecnymi

| System | Stan | Problem |
|---|---|---|
| Windows | 3 wycinki zrzutów z 2026-12-09 (0.5.1) | widać prywatne konto i pseudonimy osób z publicznego pokoju, stary wygląd rozmowy, mały rozmiar |
| Linux | 2 podglądy skórki z Xvfb (2026-12-09) | jedna wiadomość „Hej, to podglad skorki”, brak widoku „Powiadomienia”, nie widać pulpitu Linuksa |
| Android | 6 zrzutów z emulatora (0.9.6) | „Kontakt 20”, „Grupa 13”, stary interfejs; połowę ekranu zajmuje klawiatura |

Pełny pulpit Windows z ikonami innych programów zdjęto ze strony 2026-12-21; zostały wycinki samych okien.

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
| `windows/lista-rozmowa.webp` | lista i rozmowa z Olą obok siebie (także obrazek dla odnośników, `og:image`) | jest |
| `windows/pokoj.webp` | pokój z listą uczestników | jest |
| `windows/wyglad-systemowy.webp` | wygląd systemowy z Acrylic (Windows 10) albo Mica (11) | jest |
| `windows/ustawienia.webp` | Ustawienia, strona skórek | nowy |
| `linux/lista.webp` | lista z grupami, opisami i nieprzeczytanymi | jest |
| `linux/rozmowa.webp` | rozmowa z Olą: cytat, reakcja, obrazek | jest |
| `linux/pulpit.webp` | cały pulpit z listą i rozmową, na prawdziwym środowisku | nowy |
| `linux/rozmowa-wideo.webp` | okno rozmowy wideo z obrazem testowym | nowy |
| `android/lista.webp` | Kontakty | jest |
| `android/rozmowa.webp` | rozmowa z Olą, klawiatura schowana | jest |
| `android/pokoj.webp` | pokój, klawiatura schowana | jest |
| `android/powiadomienia.webp` | widok „Powiadomienia” (od 0.9.19) | nowy, zamiast `dodatki.webp` |
| `android/emotki.webp` | wybór emotikon | jest |
| `android/skorki.webp` | wybór skórki | jest |
| `skorki/*-lista.webp` | lista z tymi samymi danymi w 7 skórkach | jest |

Rozmiary: okna komputera przy skali 200% (szerokość okna rozmowy ok. 1300 px), pulpit 1920×1080, telefon 1080×2400
zmniejszony do 720×1600. Na stronie trzeba wtedy poprawić `width` i `height`.

## Kolejność

1. ☐ **Przygotowanie danych.** Serwer testowy przyjmuje w `--contact` adres i grupę, ale nie nazwę: dopisać nazwę.
   Skrypt `tools/demo-data.sh` uruchamia serwer (`--user`, `--contact`, `--room`), rozmówców przez `tools/xmpp-peer.py`
   (`--status`, `--message`, `--stanza` na cytat, reakcję i awatar) i tworzy `accounts.json` z `secrets.json`.
2. ☐ **Linux.** Okna: nowy scenariusz `witryna` w `tools/screenshots.sh` (Xvfb, da się powtarzać przy każdym wydaniu).
   `pulpit.webp`: KDE Plasma w osobnej, niewidocznej sesji (`kwin_wayland --virtual`, własna magistrala D-Bus
   i katalog ustawień), bez ruszania pulpitu użytkownika. ☐ Sposób niesprawdzony; zapas – pulpit użytkownika. Wideo: na bazie scenariusza `rozmowa-wideo`.
3. ☐ **Skórki.** Te same dane w `tools/skin-previews.sh`; przy okazji odświeżają się podglądy w programie.
4. ☐ **Android.** Emulator `medium_phone` z `-gpu host`, kopia `pl.hejka.im.test`, `adb reverse` do serwera testowego.
   Czysty pasek stanu: tryb demo systemu (`adb shell settings put global sysui_demo_allowed 1`, potem
   `am broadcast -a com.android.systemui.demo` z `clock`, `battery` i `notifications`). Zrzut: `adb exec-out screencap -p`.
5. ☐ **Windows.** Okna WebView2 nie odtworzy Wine, potrzebny jest prawdziwy Windows. Serwer testowy słucha tylko na
   `127.0.0.1`, więc trzeba go zbudować dla Windows i uruchomić obok programu (`zip`, nowy katalog `HEJKA_DATA_DIR`).
   - Najpierw próba na maszynie GitHub Actions (`windows-latest`, osobny przepływ uruchamiany ręcznie): program z wydania,
     serwer, zrzuty skryptem PowerShell, wynik jako artefakt. ☐ Niesprawdzone; to Windows Server, więc Acrylic i Mica
     mogą nie działać.
   - Zapas i zrzut `wyglad-systemowy.webp`: komputer użytkownika z Windows przez RustDesk. Zrzuty robić na nim
     (`Alt`+`Print Screen`, PNG) i przesłać plikiem; obraz z okna RustDeska jest skompresowany.
6. ☐ **Obróbka.** PNG bez strat zostaje poza repozytorium, na stronę idzie WebP:
   `magick zrzut.png -strip -quality 90 plik.webp`. Cel: do 150 KB na plik, do 1,5 MB na całą galerię.
7. ☐ **Strona.** Dopisać nowe pliki w `site/index.html`, poprawić rozmiary i opisy `alt`, uzupełnić tłumaczenia (`site/_jezyki/build.py --update`), uruchomić `tools/build-site.sh`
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
