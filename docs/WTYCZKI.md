# Wtyczki Hejka IM – SDK dla autorów

Wtyczka to dodatek rodzaju `plugin`: skrypt JavaScript z opisem w `addon.json`, pakowany jak każdy dodatek
w paczkę `.hjk` (format paczki i wspólne pola opisu – `docs/DODATKI.md`). Wtyczka działa na każdej platformie
programu (Linux, Windows, Android) i nie zależy od systemu.

Przykład: `docs/przyklady/autoodpowiedz/` – autoodpowiedź w stanie „Nieobecny”, z poleceniem w menu Program,
w menu kontaktu i przyciskiem w oknie rozmów, z ustawieniami i własnymi danymi. Paczka:
`python3 -I tools/pack-addon.py docs/przyklady/autoodpowiedz autoodpowiedz.hjk`.

## Jak działa wtyczka

- Skrypt działa w osobnym wątku (Web Worker okna listy kontaktów) – **bez dostępu do okien (DOM), plików, sieci
  i programu**. Jedyną drogą do programu jest obiekt `hejka`: wtyczka dostaje **zdarzenia** i odpowiada
  **akcjami**. Każdą akcję sprawdza i wykonuje program, nie wtyczka.
- Akcje i zdarzenia z treścią wymagają **uprawnień** zadeklarowanych w `addon.json`. Instalator pokazuje je przed
  instalacją; instalacja oznacza zgodę. W menedżerze wtyczek (Program → „Dodatki…”, zakładka „Wtyczki”, albo Ustawienia
  → Dodatki) użytkownik może je potem odebrać – akcja bez uprawnienia kończy się błędem
  (odrzucona obietnica), zdarzenie bez uprawnienia nie przychodzi.
- Interfejs wtyczki jest **deklaratywny**: polecenia (pozycje menu, przyciski) i pola ustawień opisuje
  `addon.json`, a rysuje je program – tylko jako tekst. Wtyczka nie dostarcza HTML ani CSS.
- Program pilnuje wtyczki: co kilka sekund sprawdza, czy odpowiada; zawieszona (np. pętla bez końca) jest
  zatrzymywana i wyłączana z komunikatem. Wyjątek w wtyczce nie psuje programu ani innych wtyczek – trafia do stanu
  wtyczki w menedżerze. Zbyt wiele wiadomości (ponad 50 na sekundę) albo za duża wiadomość (ponad 64 KiB) – też
  zatrzymanie albo odrzucenie.
- Tryb awaryjny: `hejka-im --bez-wtyczek` uruchamia program bez wtyczek. Gdy poprzednie uruchomienie przerwało się
  w trakcie startu wtyczek, program pyta przy następnym starcie, co zrobić z wtyczką, która nie zdążyła się
  uruchomić (wyłączyć – zalecane, usunąć albo zostawić).

## Opis `addon.json`

```json
{
  "format": 1,
  "kind": "plugin",
  "id": "autoodpowiedz",
  "name": "Autoodpowiedź",
  "version": "1.0",
  "plugin": {
    "api": 1,
    "script": "plugin.js",
    "permissions": ["messages.read", "messages.send", "status.read", "notify", "chat.insert", "storage"],
    "commands": [
      { "id": "licznik", "label": "Autoodpowiedź: licznik", "place": "program" },
      { "id": "wyslij", "label": "Wyślij autoodpowiedź", "place": "contact" },
      { "id": "wstaw", "label": "Autoodpowiedź", "place": "chat" }
    ],
    "settings": [
      { "id": "tekst", "label": "Treść odpowiedzi", "type": "text", "max": 500, "default": "Jestem nieobecny." },
      { "id": "raz", "label": "Odpowiadaj każdemu rozmówcy tylko raz", "type": "bool", "default": true },
      { "id": "ile", "label": "Ile razy", "type": "number", "min": 1, "max": 10, "default": 1 }
    ]
  }
}
```

| Pole `plugin` | Znaczenie |
|---|---|
| `api` | wersja API – dziś `1`; wtyczka dla innej wersji nie jest instalowana |
| `script` | plik `.js` w paczce, UTF-8, do 512 KiB |
| `permissions` | uprawnienia (niżej); nieznane – paczka odrzucona |
| `commands` | do 16 poleceń: `id` (jak identyfikator dodatku), `label` (do 64 znaków), `place`: `program` (menu Program, nad „Dodatki…”), `contact` (menu kontaktu), `chat` (przycisk na pasku okna rozmów) |
| `settings` | do 32 pól: `id`, `label`, `type`: `text` (`max` – długość, domyślnie 200, najwięcej 2000), `bool`, `number` (`min`, `max`, liczby całkowite); `default` musi pasować do pola |

Innych pól w części `plugin` być nie może (paczka zostanie odrzucona).

## Uprawnienia

| Uprawnienie | Daje |
|---|---|
| `messages.read` | zdarzenia `message-in`, `message-out` |
| `messages.send` | akcja `send-message` |
| `contacts.read` | zdarzenie `contact-status` |
| `status.read` | zdarzenia `own-status`, `account-connected`; własny stan w `start` |
| `status.write` | akcja `set-status` |
| `notify` | akcja `notify` |
| `chat.insert` | akcja `insert-text` |
| `storage` | akcje `storage-get`, `storage-set` |

Bez uprawnień wtyczka dostaje `start`, `command` (kliknięcie jej polecenia) i `settings`, i może pisać do dziennika
(`log`).

## Obiekt `hejka`

```js
hejka.on(nazwa, (dane) => { … })      // zdarzenie; funkcja może być async
hejka.settings                        // bieżące wartości pól ustawień (aktualizowane przed zdarzeniem „settings”)
hejka.plugin                          // { id, name, version, permissions } – uprawnienia zatwierdzone
hejka.call(akcja, argumenty)          // dowolna akcja → Promise (wynik albo błąd z opisem)
hejka.sendMessage(do, treść, konto?)  // = call("send-message", { to, body, account })
hejka.notify(tekst, tytuł?)           // = call("notify", { text, title })
hejka.setStatus(stan?, opis?)         // = call("set-status", { status, description })
hejka.insertText(konto, jid, tekst)   // = call("insert-text", { account, jid, text })
hejka.storage.get(klucz)              // = call("storage-get", { key }) → tekst albo null
hejka.storage.set(klucz, wartość)     // = call("storage-set", { key, value }); null usuwa
hejka.log(tekst)                      // = call("log", { text }) – dziennik programu i menedżer wtyczek
```

### Zdarzenia

| Zdarzenie | Dane | Uprawnienie |
|---|---|---|
| `start` | `{ own?: { status, description } }` (`own` – z `status.read`) | – |
| `command` | `{ command, account, jid }` (`account`, `jid` – `null` dla miejsca `program`) | – |
| `settings` | wartości wszystkich pól | – |
| `message-in` | `{ account, from, body }` – wiadomość w rozmowie (nie w pokoju) | `messages.read` |
| `message-out` | `{ account, to, body }` – wysłana z okna albo przez inną wtyczkę | `messages.read` |
| `contact-status` | `{ account, jid, status, description }` | `contacts.read` |
| `own-status` | `{ account, status, description }` (`account` – `null` dla wszystkich kont) | `status.read` |
| `account-connected` | `{ account, jid }` | `status.read` |

Stany: `available` (Połączony), `chatty` (Wolny), `away` (Oddalony), `extended_away` (Nieobecny), `busy` (Zajęty),
`unavailable` (Rozłączony). `account` to numer konta w programie.

### Akcje

| Akcja | Argumenty | Uprawnienie | Uwagi |
|---|---|---|---|
| `send-message` | `to`, `body`, `account?` | `messages.send` | tylko rozmowa (nie pokój); bez `account` – pierwsze połączone konto; wiadomość widać w oknie rozmów i archiwum |
| `notify` | `text` (do 400 znaków), `title?` | `notify` | dymek z nazwą wtyczki (Android – powiadomienie systemu); wg ustawień powiadomień |
| `set-status` | `status?`, `description?` | `status.write` | wszystkie konta, jak menu stanów |
| `insert-text` | `account`, `jid`, `text` (do 2000 znaków) | `chat.insert` | otwiera rozmowę i dopisuje tekst w polu; nie wysyła |
| `storage-get` | `key` | `storage` | klucz: litery, cyfry, `.`, `_`, `-`, do 64 znaków |
| `storage-set` | `key`, `value` (tekst do 16 KiB albo `null`) | `storage` | razem do 256 kluczy i 64 KiB; dane znikają z wtyczką |
| `log` | `text` (do 300 znaków) | – | |

Akcje są ograniczone do 20 naraz i 5 na sekundę – częstsze kończą się błędem „Za dużo akcji naraz”. Akcja ponad
16 KiB jest odrzucana.

## Protokół wiadomości (API 1)

Obiekt `hejka` to cienka warstwa nad wiadomościami Workera; ten sam protokół obsłuży w przyszłości wykonawca WASM.
Każda wiadomość ma pole `api: 1` – inna wersja jest odrzucana.

- Program → wtyczka: `{api, type: "start", plugin, settings, context}`, `{api, type: "event", name, data}`,
  `{api, type: "ping", n}`, `{api, type: "result", id, ok, value | error}`.
- Wtyczka → program: `{api, type: "pong", n}`, `{api, type: "action", id, name, args}`,
  `{api, type: "error", text}`.

Pierwsza odpowiedź na `ping` oznacza, że skrypt się wykonał (wtyczka „działa”); brak odpowiedzi przez 10 s po
starcie albo 8 s później – wtyczka zawieszona.

## Cykl życia

1. Instalacja paczki (instalator pokazuje uprawnienia; „Włącz wtyczkę po instalacji”).
2. Start programu albo włączenie wtyczki: nowy Worker, wykonanie skryptu (rejestracja `hejka.on`), zdarzenie
   `start`.
3. Zdarzenia i akcje. Zmiana ustawień w menedżerze – zdarzenie `settings` (bez ponownego uruchomienia).
4. Wyłączenie, usunięcie, zmiana uprawnień albo nowa wersja – Worker jest zatrzymywany (i uruchamiany od nowa, gdy
   wtyczka nadal jest włączona). Stan w pamięci wtyczki ginie – trwałe dane trzymaj w `storage`.

## Wtyczki protokołowe (WASM)

Wtyczka protokołowa dodaje do Hejki **inną sieć** (np. GG – `crates/hejka-gg`, paczka z `tools/build-gg.sh`).
To moduł WebAssembly (`.wasm`) uruchamiany w rdzeniu przez interpreter `wasmi` – na Linuxie, Windowsie
i Androidzie tak samo. Konto tej sieci użytkownik dodaje w oknie „Nowe konto” (wybór „Sieć”) albo w Ustawienia →
Konta; dla każdego połączonego konta rdzeń uruchamia osobną instancję modułu. Kontakty, rozmowy, archiwum
i powiadomienia działają jak dla kont Jabber.

### Opis w `addon.json`

```json
"plugin": {
  "api": 1,
  "module": "gg.wasm",
  "permissions": ["network"],
  "protocol": {
    "name": "GG",
    "domain": "gg",
    "login": { "label": "Numer GG", "digits": true, "max": 10 },
    "icons": { "available": "icons/available.svg", "unavailable": "icons/unavailable.svg" },
    "links": { "register": "https://login.gg.pl/register/", "password": "https://login.gg.pl/przypomnij-haslo-gg/" },
    "network": [
      { "host": "appmsg.gadu-gadu.pl", "port": 80, "plain": true },
      { "host": "*.gadu-gadu.pl", "port": 443 }
    ]
  }
}
```

- `module` zamiast `script` (jedno z dwóch); plik binarny WebAssembly do 8 MiB.
- `protocol.name` – nazwa sieci w oknach; `domain` – część identyfikatora konta i kontaktów (`login@domain`,
  jedna etykieta DNS bez kropek, do 32 znaków); `login` – etykieta pola, `digits` (tylko cyfry, zera na początku
  pomijane), `max` – najdłuższy login.
- `protocol.network` – jedyne adresy, z którymi wtyczka może się łączyć (do 16): nazwa DNS (bez adresów IP),
  dokładna albo `*.domena` (co najmniej dwie etykiety po `*.`), port, `plain: true` – połączenie bez TLS. Lista
  wymaga uprawnienia `network` i odwrotnie; instalator i menedżer ją pokazują. Odebrane uprawnienie = brak sieci.
- `protocol.icons` – własne ikony stanów sieci (stan → plik w paczce): `available`, `chatty`, `away`,
  `extended_away`, `busy`, `invisible`, `unavailable`, `connecting`. PNG albo SVG do 64 KiB; SVG bez skryptów,
  `foreignObject`, encji i odwołań do innych plików (`href` tylko `#id`). Program pokazuje je przy kontaktach
  sieci (adresy `…@domena`), w kartach okna rozmów i na pasku stanu przy koncie tej sieci; stan bez ikony –
  ikona stanu ze skórki.
- `protocol.links` – strony sieci: `register` (rejestracja – okno „Rejestracja w sieci …” i odnośnik w oknie
  nowego konta), `password` (przypomnienie hasła), `account` (konto na stronie sieci – menu ikony sieci na pasku
  stanu i edycja konta). Tylko `https://` z nazwą domeny, do 300 znaków. Okno prosi rdzeń o rodzaj strony,
  a adres bierze rdzeń z opisu – innego adresu przez to nie otworzy.
- Wtyczka WASM może prosić tylko o `network` i nie ma poleceń (`commands`).

### ABI modułu

Moduł eksportuje `memory`, `hejka_alloc(len: i32) -> i32` (bufor na wiadomość od programu) i
`hejka_message(ptr: i32, len: i32)` (wiadomość gotowa w buforze). Jedyny import: `hejka.send(ptr: i32, len: i32)`
– wysłanie wiadomości do programu (wolno wołać wiele razy w trakcie `hejka_message`). Wiadomości to JSON w UTF-8
z tym samym protokołem co wtyczki JS: program → wtyczka `{api: 1, type: "start" | "event", …}`, wtyczka →
program `{api: 1, type: "action", name, args}`. Wtyczka działa tylko w odpowiedzi na wiadomość – czekanie
(na dane, na czas) to akcje gniazd i zegarów.

Limity na jedno zdarzenie: paliwo `wasmi` – 5 mld jednostek, ok. 1,5 s pracy (pętla bez końca = przerwanie),
pamięć do 64 MiB, do 16 384 akcji (stany całej listy kontaktów naraz), do 2 MiB na wiadomość; do 4 gniazd i 16 zegarów na konto. Przekroczenie, pułapka WebAssembly albo zły JSON – koniec
sesji konta z komunikatem i stan „błąd” w menedżerze.

### Zdarzenia (program → wtyczka)

| Nazwa | Dane | Kiedy |
|---|---|---|
| `start` (typ `start`) | `plugin {id, name, version}`, `settings` | uruchomienie instancji |
| `connect` | `login`, `password`, `status`, `description`, `server` (`{host, port}` albo `null` – domyślny sieci) | połączenie konta |
| `set-status` | `status` (`available`, `chatty`, `away`, `extended_away`, `busy`), `description` | zmiana własnego stanu |
| `send-message` | `to` (login kontaktu), `body` (tekst) | wiadomość z okna rozmowy |
| `chat-state` | `to`, `state` (`composing`, `paused`, `active`…) | stan pisania |
| `disconnect` | – | rozłączenie konta (potem instancja jest zamykana) |
| `socket-open` | `socket` | gniazdo połączone (TLS gotowe) |
| `socket-data` | `socket`, `data` (base64) | dane z gniazda (do 64 KiB naraz) |
| `socket-closed` | `socket`, `error` (tekst albo `null`) | gniazdo zamknięte albo błąd połączenia |
| `timer` | `timer` | minął czas zegara |

### Akcje (wtyczka → program)

| Nazwa | Argumenty | Działanie |
|---|---|---|
| `socket-open` | `socket` (własny numer), `host`, `port`, `tls` | połączenie – tylko z adresem z `protocol.network` (serwer wpisany w koncie: z TLS albo na tym komputerze) |
| `socket-send` | `socket`, `data` (base64) | wysłanie danych |
| `socket-close` | `socket` | zamknięcie |
| `timer-set` / `timer-clear` | `timer`, `ms` | zegar jednorazowy (ustawienie zastępuje poprzedni o tym numerze) |
| `connection` | `state`: `connecting`, `online`, `retrying` (`reason`, `retry_in` w s), `auth-failed` (`reason`), `closed` | stan konta w pasku stanu i zasobniku |
| `roster` | `contacts`: `[{id, name, groups}]` | cała lista kontaktów (zastępuje poprzednią) |
| `presence` | `id`, `status` (jak w `set-status` albo `unavailable`), `description` | stan kontaktu |
| `message` | `from`, `body` (tekst) | wiadomość do okna rozmowy, archiwum i powiadomień |
| `chat-state` | `from`, `state` | kontakt pisze / przestał |
| `error` | `text` | komunikat dla użytkownika |
| `log` | `text` | ostatni komunikat w menedżerze |

Certyfikat serwera, który nie przeszedł weryfikacji, kończy połączenie oknem „Weryfikacja certyfikatu” jak dla
XMPP. Hasło konta trafia do wtyczki tylko w `connect` i nie jest zapisywane w logach.
