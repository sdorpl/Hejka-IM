<p align="center">
  <a href="https://hejka-im.github.io/"><img src="docs/readme/baner-pl.webp" alt="Hejka IM – komunikator, który pamięta, jak wyglądał dobry komunikator. Jabber/XMPP na Windows, Linuksa i Androida." width="100%"></a>
</p>

<p align="center"><b>Polski</b> · <a href="README.en.md">English</a></p>

<p align="center">
  <a href="https://github.com/sdorpl/Hejka-IM/releases/latest"><img alt="Najnowsze wydanie" src="https://img.shields.io/github/v/release/sdorpl/Hejka-IM?style=flat-square&label=wydanie&labelColor=23283a&color=ffd600"></a>
  <a href="https://github.com/sdorpl/Hejka-IM/releases"><img alt="Liczba pobrań" src="https://img.shields.io/github/downloads/sdorpl/Hejka-IM/total?style=flat-square&label=pobrania&labelColor=23283a&color=2f5f96"></a>
  <a href="LICENSE"><img alt="Licencja: GPL-3.0" src="https://img.shields.io/badge/licencja-GPL--3.0-2f5f96?style=flat-square&labelColor=23283a"></a>
</p>

<p align="center">
  <a href="https://github.com/sdorpl/Hejka-IM/releases/latest"><b>Pobierz</b></a> · <a href="https://hejka-im.github.io/">Strona</a> · <a href="https://hejka-im.github.io/assets/film/hejka-im.mp4">Film (1 min)</a> · <a href="#dodatki">Dodatki</a> · <a href="#dla-programistów">Dla programistów</a>
</p>

**Hejka!** 👋 Hejka IM to wolny komunikator z klasyczną listą kontaktów, opisami, emotikonami i skórkami, wzorowany na AQQ 3.0.
Pod spodem działa współczesny XMPP: rozmowy głosowe i wideo, szyfrowanie OMEMO i te same rozmowy na wszystkich urządzeniach.

XMPP to otwarta sieć, w której sam wybierasz serwer, tak jak przy poczcie. Porozmawiasz z każdym, kto ma konto Jabber/XMPP,
niezależnie od jego programu.

## Co oferuje

<table>
<tr>
<td width="50%" valign="top">

<img src="docs/readme/ikony/message.svg" width="40" height="40" alt="">

**Rozmowy**<br>
Zakładki, cytaty, reakcje, poprawianie i wycofywanie wiadomości. Widać, czy wiadomość doszła i czy została przeczytana.

</td>
<td width="50%" valign="top">

<img src="docs/readme/ikony/rooms.svg" width="40" height="40" alt="">

**Pokoje**<br>
Rozmowy grupowe z listą uczestników, tematem i przeglądarką pokoi na serwerze.

</td>
</tr>
<tr>
<td width="50%" valign="top">

<img src="docs/readme/ikony/call-video.svg" width="40" height="40" alt="">

**Rozmowy głosowe i wideo**<br>
Na wszystkie urządzenia rozmówcy albo na jedno wybrane. Mikrofon i kamerę sprawdzisz wcześniej w ustawieniach.

</td>
<td width="50%" valign="top">

<img src="docs/readme/ikony/transfers.svg" width="40" height="40" alt="">

**Pliki, zdjęcia i nagrania**<br>
Podgląd zdjęć, galeria i wiadomości głosowe. Przed wysłaniem ze zdjęć znika położenie GPS i inne metadane.

</td>
</tr>
<tr>
<td width="50%" valign="top">

<img src="docs/readme/ikony/privacy.svg" width="40" height="40" alt="">

**Szyfrowanie OMEMO**<br>
Od końca do końca: rozmowy jeden na jeden, pokoje dla członków i pliki. Odciski urządzeń potwierdzasz w osobnym oknie.

</td>
<td width="50%" valign="top">

<img src="docs/readme/ikony/account.svg" width="40" height="40" alt="">

**Wiele kont i urządzeń**<br>
Do 32 kont naraz. Rozmowa zaczęta na telefonie jest też na komputerze.

</td>
</tr>
<tr>
<td width="50%" valign="top">

<img src="docs/readme/ikony/history.svg" width="40" height="40" alt="">

**Archiwum i szukanie**<br>
Rozmowy zapisują się na Twoim urządzeniu, a szukasz w całej historii.

</td>
<td width="50%" valign="top">

<img src="docs/readme/ikony/notify.svg" width="40" height="40" alt="">

**Powiadomienia**<br>
Nieprzeczytane rozmowy, kanały RSS i Atom oraz nowa poczta IMAP w jednym widoku.

</td>
</tr>
</table>

> [!NOTE]
> OMEMO w pokojach działa tylko tam, gdzie wchodzą sami członkowie i widać ich adresy. Reakcje, wycofania i potwierdzenia
> przeczytania nie są szyfrowane. Nowszej wersji OMEMO 2 program nie obsługuje. Interfejs jest po polsku i po angielsku (Ustawienia → Język). Bieżący stan prac: [`docs/PLAN.md`](docs/PLAN.md).

## Skórki

Osiem wbudowanych skórek, własne kolory, zestawy emotikon i dźwięków. Skórka zmienia się od razu. Wolisz wygląd systemu? Program przejmie jego barwy, a w Windows także efekty Acrylic i Mica.

<p align="center"><img src="docs/readme/skorki.webp" alt="Lista kontaktów w ośmiu wbudowanych skórkach: Standardowa, Różana, Neonowa, Srebrna 7, Grafitowa, Linie, Nocny granat i Standard 0.3" width="100%"></p>

## Na telefonie

Android z połączeniem utrzymywanym w tle. Na zrzutach jest nowy interfejs telefonu (eksperyment), który włączasz w ustawieniach.

<p align="center"><img src="docs/readme/telefon.webp" alt="Hejka IM na Androidzie: kontakty, rozmowa, pokój, powiadomienia i emotikony" width="100%"></p>

## Pobierz

Wszystkie paczki są w **[najnowszym wydaniu](https://github.com/sdorpl/Hejka-IM/releases/latest)**, razem z sumami SHA-256.

| System | Plik | Instalacja |
|---|---|---|
| **Windows** 10, 11 | `…-setup.exe` albo `.zip` | instalator albo jeden plik programu bez instalacji |
| **Debian, Ubuntu, Mint** | `.deb` | `sudo apt install ./hejka-im_<wersja>_amd64.deb` |
| **Fedora** | `.rpm` | `sudo dnf install ./hejka-im-<wersja>-1.x86_64.rpm` |
| **Inne Linuksy** | `.AppImage` albo `.tar.gz` | `chmod +x Hejka-IM_<wersja>_amd64.AppImage` i uruchom |
| **Android** | `…_arm.apk` | otwórz plik na telefonie (`…_x86_64.apk` jest na emulator) |

Wersje dla komputera są 64-bitowe (x86_64). Na Linuksie rozmowy głosowe i wideo wymagają GStreamera.

## Dodatki

Dodatek to jeden plik `.hjk`. Otwierasz go albo upuszczasz na okno programu, a Hejka IM najpierw pokazuje, o jakie
uprawnienia prosi. Paczki są dołączone do [wydania](https://github.com/sdorpl/Hejka-IM/releases/latest).

- **Inne sieci:** Gadu-Gadu, IRC, Discord i EmLan (czat w sieci lokalnej) na tej samej liście kontaktów.
- **Narzędzia:** Makra i wysyłka plików przez Gofile.
- **Własne:** skórkę zrobisz z kilku kolorów w jednym pliku, a wtyczkę w JavaScripcie, bez kompilacji.
  Zobacz [poradnik skórek](https://hejka-im.github.io/skorki.html), [opis API](https://hejka-im.github.io/sdk.html)
  i [Hejka-IM-SDK](https://github.com/sdorpl/Hejka-IM-SDK).

## Dla programistów

Rdzeń jest w Ruście, okna w Tauri 2. Na Linuksie wystarczy Rust (co najmniej 1.88) i biblioteki Tauri ([lista](docs/BUDOWA.md#budowa)):

```bash
git clone https://github.com/sdorpl/Hejka-IM.git
cd Hejka-IM
cargo build --release -p hejka-app   # program: target/release/hejka-im
cargo test
```

| Dokument | Co opisuje |
|---|---|
| [`docs/BUDOWA.md`](docs/BUDOWA.md) | wymagania, paczki dla każdego systemu, serwery testowe, układ kodu, dane użytkownika |
| [`docs/PLAN.md`](docs/PLAN.md) | stan prac i kolejne etapy |
| [`docs/ANALIZA.md`](docs/ANALIZA.md) | ustalenia o zachowaniu okien |
| [`docs/DODATKI.md`](docs/DODATKI.md) | format paczek i skórek |

Błąd albo pomysł? [Napisz zgłoszenie](https://github.com/sdorpl/Hejka-IM/issues).

## Licencja

GPL-3.0-or-later ([`LICENSE`](LICENSE)). Szyfrowanie OMEMO korzysta z libsignal (AGPL-3.0-only), więc program w całości podlega
warunkom AGPL-3.0 (GPL-3.0 §13 pozwala na takie połączenie). Ikony funkcji: [Flat Color Icons](https://github.com/icons8/flat-color-icons) (Icons8, MIT) i [Phosphor](https://phosphoricons.com) (MIT).
