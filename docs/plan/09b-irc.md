# Etap 9b – IRC (dodatek, ponad AQQ) ◐

Spis etapów: [PLAN.md](../PLAN.md)

Zlecenie użytkownika 2026-12-12 („na podstawie SDK 3 API zbuduj wtyczkę do obsługi sieci IRC”). AQQ 3.0 nie
ma sieci IRC – odstępstwo od zasady 1:1 z powodu prośby użytkownika; zachowanie dopasowane do okien programu
(konta, konferencje, wizytówka, wyszukiwanie), nie do wzoru. Dodatek „Sieć IRC” – **osobne repozytorium
`Hejka-IRC`** (obok tego, jak `Hejka-GG`; `irc.wasm` i paczka z jego `tools/build.sh`, tu – `tools/build-irc.sh`),
wtyczka protokołowa API 3 bez zmian w programie. Klient bez wejścia-wyjścia (`Client::handle`), testy bez sieci,
z serwerem testowym (`hejka-irc-testserver`), w wykonawcy wtyczek programu (`tests/host.rs` repozytorium IRC)
i w oknie (`tools/window-test.sh` repozytorium IRC – kopia programu, osobny katalog danych). Opis –
`docs/ANALIZA.md` § „Sieć IRC”.

- ✅ Połączenie TLS (serwer z konta, domyślnie Libera.Chat), CAP IRCv3, SASL PLAIN albo NickServ, zajęty nick,
  serwery bez CAP, sprawdzanie serwera, ponawianie po zerwaniu z powrotem na kanały.
- ✅ Rozmowy prywatne, `/me`, podział długich wiadomości, pisanie (`+typing`), CTCP, kolory mIRC, ISO-8859-2
  i Windows-1250.
- ✅ Kanały jako konferencje (`#kanał` → `kanał@rooms.irc`): uczestnicy, temat, wejścia i wyjścia, nicki,
  wyrzucenie, zaproszenia, „Konferencja IRC…” z kontaktami; „Wejdź na kanał…”, „Lista kanałów…”, „Zmień nick…”,
  „Polecenie IRC…”; polecenia `/join`, `/part`, `/nick`, `/topic`, `/msg`, `/notice`, `/invite`, `/away`, `/quote`.
- ✅ Lista kontaktów w danych dodatku (osobno dla konta), obecność z `MONITOR` albo `ISON`, nieobecność z opisem;
  własny stan → `AWAY`; blokowanie = ignorowanie; wizytówka z `WHOIS`; wyszukiwanie z `WHO`; stan konta na
  stronie dodatku.
- ✅ Test okna (2026-12-12, program 0.8.5 z drzewa roboczego): instalacja, nowe konto (Sieć: IRC, pole „Nick”),
  logowanie SASL, menu ikony sieci z podmenu „IRC”, okno wejścia, okno kanału z tematem i uczestnikami,
  rozmowa na kanale z archiwum, wyjście, lista kanałów.
- ✅ Dodatek 1.4.0 (2026-12-22): „Lista kanałów” i „Polecenie IRC” (z odpowiedziami serwera) jako widoki od
  programu 0.9.20, starszy – okna dialogowe; na kanałach identyfikatory i reakcje (od 0.9.6), odpowiedzi (od 0.9.14), temat
  przez `room-subject`, prawdziwe nicki uczestników. ☐ Test okna z programem 0.9.20
  (`tools/window-test.sh` repozytorium IRC klika jeszcze w dawne okno listy kanałów).
- ✅ Dodatek 1.5.0 (2026-12-30, bez wydania): przeczytane w innym programie – `server-time` i `draft/read-marker`; test
  z rdzeniem dopasowany do programu 0.9.35.
- ☐ Sprawdzenie na prawdziwej sieci (np. Libera.Chat) – tylko za zgodą użytkownika (testy łączą się wyłącznie
  z serwerem testowym).
- ☐ Decyzje użytkownika: jedno konto na nick (adres `nick@irc` nie zawiera sieci – drugie konto z tym samym
  nickiem na innej sieci program odrzuca jako duplikat); serwer bez portu w koncie program pomija (łączy
  z domyślnym serwerem sieci) – czy okno konta ma podpowiadać port; przesyłanie plików (DCC) wymagałoby
  połączeń przychodzących – poza API.
- ☐ Decyzja użytkownika (2026-12-30, zmiana API): po „Wejdź na kanał…” i `/join` z dodatku program dołącza do kanału,
  ale nie otwiera jego okna (`app/src/rooms.rs` otwiera okno tylko przy dołączaniu z okien programu). Propozycja:
  polecenie `open` z `window: "chat"` i polem `room`, z tym samym ograniczeniem co dziś – jedno okno na działanie
  użytkownika. Do tego czasu `tools/window-test.sh` pomija część z oknem kanału („POMINIĘTE”).
- ☐ Decyzja użytkownika: konto bez zapisanego hasła nigdy się nie łączy, choć w IRC hasło jest nieobowiązkowe
  (dotyczy też EmLan, etap 9c). Możliwości: sieć deklaruje w manifeście, że hasło nie jest potrzebne, albo dodatek
  zapisuje za użytkownika wartość zastępczą.
