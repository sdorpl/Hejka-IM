#!/usr/bin/env python3
"""Serwer testowy wtyczki „Przekaźnik” (crates/hejka-net-demo) dla tools/screenshots.sh.

Wtyczka przekazuje zdarzenia programu wierszami JSON ({"event", "data"}), a wiersze serwera
({"action", "args"}) – programowi jako akcje wtyczki. Po „connect” serwer zgłasza połączenie,
listę kontaktów i okno wtyczki (API 3: pola, obrazek, tabela); każde zdarzenie zapisuje do
dziennika (jeden wiersz JSON), więc scenariusz sprawdza odpowiedź okna („dialog-reply”). Po odpowiedzi
okna – wiadomość zaczepu „przyklad/ping” do wtyczek JS (odpowiedź „przyklad/pong” wraca jako „hook”);
na „vcard-get” – wizytówka kontaktu; na „room-create” – konferencja „Narada” z wiadomością od bota; na wiadomość „Krotka” – odpowiedź
z obrazkiem (API 3, „images”) i plikiem „notatka.txt” („files”; po „file-accept” – dane i koniec),
po nim nagraniem „glos.wav” (odtwarzacz w oknie rozmowy). Lista pokoi (API 3 „room-list”): na początku
folder „Serwer testowy” i pokój „#hol”, w folderze – kanały w dwóch kategoriach; „room-join” – wejście
z pseudonimami uczestników („nick”). Drzewo kanałów (funkcja „channels”, od 0.9.5): po wejściu do „#c2” dwie
przestrzenie, kategorie, kanały z nieprzeczytanymi i wzmianką, wyciszony kanał, wątek i kanał głosowy.
Starsze wiadomości przy przewijaniu w górę (funkcja „history”, od 0.9.6): na pierwsze „history-request”
30 wiadomości i „more”, na drugie – 5 ostatnich.

Konto „stany” (od 0.9.34): grupa „Rodzina” z rolami, wiadomość do usunięcia u siebie, znikająca (na „Znikaj”),
rozmowa ukryta w innym programie, plik w grupie (na „Plik”) i utrata roli administratora (na „Rola”).

Konto „historia” (od 0.9.34): kanał z historią na powolnym serwerze (odpowiedź po 6 s).

Użycie: relay-peer.py PORT DZIENNIK
"""
import base64
import json
import socket
import struct
import sys
import time
import zlib



def png(width, height):
    """Obrazek PNG „kod z obrazka” (paski w dwóch kolorach) – bez bibliotek spoza Pythona."""
    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))
    rows = b""
    for y in range(height):
        row = b"\x00"
        for x in range(width):
            row += b"\x30\x60\xc0" if (x // 6 + y // 6) % 2 else b"\xf0\xf0\xf0"
        rows += row
    head = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    data = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows))
    return base64.b64encode(data + chunk(b"IEND", b"")).decode()


DIALOG = {
    "request": 1,
    "title": "Aktywne sesje",
    "text": "Konto jest zalogowane także w innych programach.\nPotwierdź kodem z obrazka.",
    "buttons": ["ok", "cancel"],
    "labels": {"ok": "Potwierdź"},
    "fields": [{"name": "kod", "label": "Kod z obrazka:", "max": 6},
               {"name": "zakres", "label": "Wyloguj:", "kind": "choice",
                "options": ["Tylko ten program", "Wszystkie inne sesje"]}],
    "image": png(120, 30),
    "table": {
        "columns": ["Adres", "Program", "Zalogowano"],
        "rows": [["192.0.2.10", "Przekaźnik 1.0", "2026-12-10 09:15"],
                 ["198.51.100.7", "<b>nie HTML</b>", "2026-12-09 21:40"]],
    },
}


NOTE = "Notatka z sieci Przekaźnik\n".encode()


def wav(seconds=1, rate=8000):
    """Krótkie nagranie WAV (8 kHz, 8 bitów, mono, ton 440 Hz)."""
    import math
    pcm = bytes(128 + int(60 * math.sin(2 * math.pi * 440 * i / rate)) for i in range(seconds * rate))
    fmt = struct.pack("<4sIHHIIHH", b"fmt ", 16, 1, 1, rate, rate, 1, 8)
    data = b"data" + struct.pack("<I", len(pcm)) + pcm
    return b"RIFF" + struct.pack("<I", 4 + len(fmt) + len(data)) + b"WAVE" + fmt + data


VOICE = wav()



def square(rgb, size=32):
    """Kwadrat PNG w jednym kolorze z jasną przekątną (obrazek przestrzeni i konferencji w zrzutach)."""
    rows = b"".join(b"\0" + b"".join(bytes((255, 255, 255) if abs(x - y) < 3 else rgb) for x in range(size))
                    for y in range(size))
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    head = struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0)
    data = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")
    return base64.b64encode(data).decode()

# Animacja Lottie: czerwone koło przesuwa się po płótnie.
LOTTIE = base64.b64encode(json.dumps({
    "v": "5.7", "fr": 30, "ip": 0, "op": 60, "w": 320, "h": 320, "assets": [], "layers": [{
        "ddd": 0, "ind": 1, "ty": 4, "nm": "kropka", "sr": 1, "ao": 0, "ip": 0, "op": 60, "st": 0, "bm": 0,
        "ks": {"o": {"a": 0, "k": 100}, "r": {"a": 0, "k": 0}, "a": {"a": 0, "k": [0, 0, 0]},
               "s": {"a": 0, "k": [100, 100, 100]},
               "p": {"a": 1, "k": [{"t": 0, "s": [80, 160, 0], "i": {"x": 0.5, "y": 1}, "o": {"x": 0.5, "y": 0}},
                                   {"t": 59, "s": [240, 160, 0]}]}},
        "shapes": [{"ty": "gr", "it": [
            {"ty": "el", "p": {"a": 0, "k": [0, 0]}, "s": {"a": 0, "k": [120, 120]}},
            {"ty": "fl", "c": {"a": 0, "k": [0.93, 0.26, 0.27, 1]}, "o": {"a": 0, "k": 100}},
            {"ty": "tr", "p": {"a": 0, "k": [0, 0]}, "a": {"a": 0, "k": [0, 0]}, "s": {"a": 0, "k": [100, 100]},
             "r": {"a": 0, "k": 0}, "o": {"a": 0, "k": 100}}]}]}]}).encode()).decode()

POLL = {"question": "Kiedy wydanie?", "multi": False, "answers": [
    {"id": 1, "text": "Dziś", "votes": 3}, {"id": 2, "text": "Jutro, razem z dodatkami", "votes": 1}]}


def send(conn, action, args):
    conn.sendall((json.dumps({"action": action, "args": args}) + "\n").encode())


def shared_states(conn, msg):
    """Konto „stany”: stany rozmów wspólne z siecią, role i znikające wiadomości (API 3, od 0.9.34)."""
    event, d = msg.get("event"), msg.get("data") or {}
    if event == "connect":
        send(conn, "connection", {"state": "online"})
        send(conn, "roster", {"contacts": [{"id": "ola", "name": "Ola"}, {"id": "adam", "name": "Adam"}]})
        send(conn, "room-joined", {"room": "g1", "title": "Rodzina", "participants": ["ola", "adam"], "nick": "Ja"})
        for who, nick, role in (("stany", "Ja", "admin"), ("ola", "Ola", "owner"), ("adam", "Adam", "member")):
            send(conn, "room-participant", {"room": "g1", "id": who, "nick": nick, "present": True, "role": role})
        send(conn, "room-message", {"room": "g1", "from": "adam", "nick": "Adam", "id": "g-1", "body": "Obiad o 14"})
        send(conn, "message", {"from": "adam", "id": "a-1", "body": "Stara sprawa"})
        send(conn, "chat-archive", {"to": "adam", "archived": True})
        send(conn, "message", {"from": "ola", "id": "o-1", "body": "Do usunięcia u mnie"})
        send(conn, "message", {"from": "ola", "id": "o-2", "body": "Ta zostaje"})
    if event == "send-message" and d.get("body") == "Znikaj":
        send(conn, "message", {"from": "ola", "id": "o-3", "body": "Zniknę za chwilę", "expires": int(time.time()) + 6})
    if event == "room-send" and d.get("body") == "Plik":
        send(conn, "file-offer", {"transfer": 7, "from": "ola", "room": "g1", "nick": "Ola", "name": "kot.png",
                                  "size": len(base64.b64decode(png(90, 60)))})
    if event == "file-accept":
        send(conn, "file-data", {"transfer": 7, "data": png(90, 60)})
        send(conn, "file-done", {"transfer": 7})
    if event == "room-send" and d.get("body") == "Rola":
        send(conn, "room-participant", {"room": "g1", "id": "stany", "nick": "Ja", "present": True, "role": "member"})


def shared_channel(conn, msg):
    """Konto „historia”: kanał, którego serwer odpowiada po 6 s – wiersze z archiwum programu widać wcześniej.

    Po ponownym połączeniu na serwerze jest nowa wiadomość, a jedna dawna ma zmienioną treść."""
    event, d = msg.get("event"), msg.get("data") or {}
    if event == "connect":
        shared_channel.logins += 1
        send(conn, "connection", {"state": "online"})
        send(conn, "roster", {"contacts": [{"id": "ola", "name": "Ola"}]})
        send(conn, "room-joined", {"room": "k1", "title": "Kanał", "participants": [], "nick": "Ja"})
        send(conn, "message", {"from": "ola", "id": f"p-{shared_channel.logins}", "body": "Zajrzyj na kanał"})
    if event == "history-request":
        again = shared_channel.logins > 1
        items = [{"from": "ola", "nick": "Ola", "id": f"k-{i}", "time": 1790000000 + i * 600,
                  "body": f"Wiadomość {i} z serwera"} for i in range(1, 7 if again else 6)]
        if again:
            items[3]["body"] = "Wiadomość 4 poprawiona"
        if d["before"]:
            items = []
        time.sleep(6)
        send(conn, "history-page", {"request": d["request"], "items": items, "more": False})


shared_channel.logins = 0


def main():
    port, log = int(sys.argv[1]), sys.argv[2]
    srv = socket.socket()
    srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    srv.bind(("127.0.0.1", port))
    srv.listen(4)
    while True:
        conn, _ = srv.accept()
        buf = b""
        states = False  # konto „stany”
        slow = False  # konto „historia”
        pages = {}  # ile stron historii dostała rozmowa albo konferencja
        with conn, open(log, "a", encoding="utf-8") as out:
            while True:
                data = conn.recv(65536)
                if not data:
                    break
                buf += data
                while b"\n" in buf:
                    line, buf = buf.split(b"\n", 1)
                    try:
                        msg = json.loads(line)
                    except ValueError:
                        continue
                    out.write(json.dumps(msg, ensure_ascii=False) + "\n")
                    out.flush()
                    states = states or (msg.get("event") == "connect" and msg["data"].get("login") == "stany")
                    if states:
                        shared_states(conn, msg)
                        continue
                    slow = slow or (msg.get("event") == "connect" and msg["data"].get("login") == "historia")
                    if slow:
                        shared_channel(conn, msg)
                        continue
                    if msg.get("event") == "connect":
                        send(conn, "connection", {"state": "online"})
                        send(conn, "roster", {"contacts": [{"id": "bot", "name": "Bot sieci"}]})
                        send(conn, "presence", {"id": "bot", "status": "available"})
                        send(conn, "dialog", DIALOG)
                    if msg.get("event") == "vcard-get":
                        send(conn, "vcard", {"id": msg["data"]["id"], "card": {
                            "full_name": "Bot sieci Przekaźnik", "nickname": "bot",
                            "url": "https://example.net/bot",
                            "home": {"locality": "Kraków", "country": "Polska"}}})
                    if msg.get("event") == "send-message" and msg["data"].get("body") == "Krotka":
                        send(conn, "message", {"from": "bot", "body": "Obrazek: {image:kot.png}",
                                               "images": [{"name": "kot.png", "type": "image/png",
                                                           "data": png(90, 60)}]})
                        send(conn, "file-offer", {"transfer": 5, "from": "bot", "name": "notatka.txt",
                                                  "size": len(NOTE)})
                    if msg.get("event") == "file-accept" and msg["data"].get("transfer") == 5:
                        send(conn, "file-data", {"transfer": 5, "data": base64.b64encode(NOTE).decode()})
                        send(conn, "file-done", {"transfer": 5})
                        send(conn, "file-offer", {"transfer": 6, "from": "bot", "name": "glos.wav",
                                                  "size": len(VOICE)})
                    if msg.get("event") == "file-accept" and msg["data"].get("transfer") == 6:
                        send(conn, "file-data", {"transfer": 6, "data": base64.b64encode(VOICE).decode()})
                        send(conn, "file-done", {"transfer": 6})
                    if msg.get("event") == "room-create":
                        send(conn, "room-joined", {"room": "k1", "title": "Narada",
                                                   "participants": msg["data"]["participants"]})
                        send(conn, "room-message", {"room": "k1", "from": "bot",
                                                    "body": "Witaj w konferencji"})
                    if msg.get("event") == "room-list":
                        d = msg["data"]
                        if d.get("folder") is None:
                            items = [{"id": "srv1", "name": "Serwer testowy", "folder": True, "count": 3},
                                     {"id": "hol", "name": "#hol", "count": 2}]
                        else:
                            items = [{"id": "c1", "name": "#ogolny", "group": "Ogólne", "count": 4},
                                     {"id": "c2", "name": "#pomoc", "group": "Ogólne"},
                                     {"id": "c3", "name": "#gry", "group": "Rozrywka", "topic": "Wieczorem"}]
                        send(conn, "room-list", {"request": d["request"], "items": items})
                    if msg.get("event") == "history-request":
                        d = msg["data"]
                        # Karta z wierszami pyta o najnowszą stronę (od 0.9.34) – tu nic nowego.
                        if d.get("room") and not d["before"]:
                            send(conn, "history-page", {"request": d["request"], "items": [], "more": True})
                            continue
                        pages[d.get("room") or d["to"]] = page = pages.get(d.get("room") or d["to"], 0) + 1
                        start = (d["before"] or {"time": int(time.time())})["time"]
                        count = 30 if page == 1 else 5
                        items = [{"from": "bot", "nick": "Bot z serwera", "id": f"h{page}-{i}",
                                  "time": start - (count - i) * 400,
                                  "body": f"Starsza wiadomość {i + 1} ze strony {page}"} for i in range(count)]
                        items[3] = {"sent": True, "body": "Moja dawna odpowiedź", "id": f"h{page}-3",
                                    "time": items[3]["time"]}
                        time.sleep(1.5)  # okno pokazuje „Wczytywanie…”
                        send(conn, "history-page", {"request": d["request"], "items": items, "more": page == 1})
                    if msg.get("event") == "room-join":
                        room = msg["data"]["room"]
                        send(conn, "room-joined", {"room": room, "title": f"#{room} – Serwer testowy",
                                                   "participants": [], "nick": "Ja na serwerze", "typing": True})
                        send(conn, "room-message", {"room": room, "from": "bot", "nick": "Bot z serwera",
                                                    "id": f"w-{room}", "body": "Witaj na kanale"})
                        if room == "c2":
                            # Własne emoji sieci (API 3, od 0.9.23): dwa zestawy do okna wyboru.
                            send(conn, "emoji-set", {"set": "srv2", "name": "Gry", "items": [
                                {"id": "e3", "name": "pad"}]})
                            send(conn, "emoji-set", {"set": "srv1", "name": "Serwer testowy", "items": [
                                {"id": "e1", "name": "kot"}, {"id": "e2", "name": "pies"}]})
                            send(conn, "gif-support", {"name": "Test", "favorites": True})
                            # Naklejki: zestaw serwera (obrazek i animacja Lottie) i ulubione.
                            send(conn, "sticker-set", {"set": "srv1", "name": "Serwer testowy", "items": [
                                {"id": "s1", "name": "Śpiący kot", "tags": "sen"}, {"id": "s2", "name": "Kropka"}]})
                            send(conn, "sticker-set", {"set": "ulubione", "name": "Ulubione", "favorites": True,
                                                       "items": [{"id": "s1", "name": "Śpiący kot"}]})
                            send(conn, "channels", {"items": [
                                {"id": "srv1", "kind": "space", "name": "Serwer testowy"},
                                {"id": "srv2", "kind": "space", "name": "Gry"},
                                {"id": "cat1", "kind": "category", "parent": "srv1", "name": "Ogólne"},
                                {"id": "c1", "kind": "channel", "parent": "cat1", "name": "ogolny", "unread": 4},
                                {"id": "c2", "kind": "channel", "parent": "cat1", "name": "pomoc", "unread": 2, "mentions": 1},
                                {"id": "t1", "kind": "thread", "parent": "c2", "name": "błąd logowania"},
                                {"id": "cat2", "kind": "category", "parent": "srv1", "name": "Rozrywka"},
                                {"id": "c3", "kind": "channel", "parent": "cat2", "name": "gry", "unread": 9, "muted": True},
                                {"id": "v1", "kind": "voice", "parent": "cat2", "name": "Salon"},
                                {"id": "g1", "kind": "channel", "parent": "srv2", "name": "turnieje"}] + [
                                # Wiele serwerów – szyna dłuższa niż okno przewija się, nie rozciąga go.
                                {"id": f"srv{i}", "kind": "space", "name": f"Serwer {i}"} for i in range(3, 31)]})
                            # Obrazki spoza kontaktów (API 3, od 0.9.6): przestrzeń i konferencja.
                            for kind, oid, rgb in (("space", "srv1", (88, 101, 242)), ("room", "c2", (59, 165, 93))):
                                send(conn, "avatar", {"kind": kind, "id": oid, "version": "v1",
                                                      "data": square(rgb)})
                    if msg.get("event") == "emoji-get":
                        rgb = {"e1": (237, 66, 69), "e2": (254, 231, 92)}.get(msg["data"]["id"], (59, 165, 93))
                        send(conn, "emoji-image", {"id": msg["data"]["id"], "data": square(rgb, 48)})
                    # GIF-y: popularne i szukanie (dwa podglądy, trzeci bez pliku), „brak” – pusty wynik.
                    if msg.get("event") == "gif-search":
                        d = msg["data"]
                        items = [] if d["query"] == "brak" else [
                            {"id": f"g{i}", "url": f"https://gify.pl/{i}", "name": f"Kot {i}", "width": 160, "height": 120}
                            for i in (1, 2, 3)]
                        send(conn, "gif-results", {"request": d["request"], "items": items})
                    if msg.get("event") == "gif-get":
                        gid = msg["data"]["id"]
                        data = {"g1": square((87, 171, 90), 120), "g2": square((230, 160, 60), 120)}.get(gid)
                        send(conn, "gif-image", {"id": gid, "data": data})
                    if msg.get("event") == "sticker-get":
                        sid = msg["data"]["id"]
                        data = {"s1": square((88, 101, 242), 160), "s2": LOTTIE}.get(sid)
                        send(conn, "sticker-image", {"id": sid, "data": data})
                    # Naklejka z okna wyboru: odpowiedź naklejkami, sama i z tekstem oraz podrobionym znacznikiem.
                    if msg.get("event") == "room-send" and msg["data"].get("sticker"):
                        send(conn, "room-message", {"room": "c2", "from": "bot", "nick": "Bot z serwera", "id": "nk1",
                                                    "body": "", "stickers": [{"id": "s2", "name": "Kropka"}]})
                        send(conn, "room-message", {
                            "room": "c2", "from": "bot", "nick": "Bot z serwera", "id": "nk2",
                            "body": "Podrobiona {sticker:s2:x} i prawdziwa:", "stickers": [{"id": "s1", "name": "Śpiący kot"}]})
                        continue
                    # Od 0.9.26: ankieta (głos wraca „poll-vote”), powód przy własnej wiadomości, kto pisze.
                    if msg.get("event") == "room-send" and msg["data"].get("body") == "Ankieta":
                        send(conn, "room-message", {"room": "c2", "from": "bot", "nick": "Bot z serwera", "id": "an1",
                                                    "body": "Ankieta: Kiedy wydanie?", "poll": POLL})
                        send(conn, "message-error", {"room": "c2", "id": msg["data"]["id"],
                                                     "text": "Brak uprawnień do pisania"})
                        send(conn, "chat-state", {"room": "c2", "from": "ola", "nick": "Ola", "state": "composing"})
                        continue
                    # Od 0.9.27: nazwa konferencji w treści prowadzi do niej i do wskazanej wiadomości.
                    if msg.get("event") == "room-send" and msg["data"].get("body") == "Kanaly":
                        send(conn, "room-message", {
                            "room": "c2", "from": "bot", "nick": "Bot z serwera", "id": "od1",
                            "body": "Zapraszam na #gry wieczorem",
                            "styles": [{"start": 13, "end": 17, "room": "c3", "message": "w-c3",
                                        "time": int(time.time())}]})
                        continue
                    if msg.get("event") == "poll-vote":
                        poll = json.loads(json.dumps(POLL))
                        for a in poll["answers"]:
                            if a["id"] in msg["data"]["answers"]:
                                a.update(votes=a["votes"] + 1, mine=True)
                        send(conn, "poll-update", {"room": "c2", "id": msg["data"]["id"], "poll": poll})
                    if msg.get("event") == "room-send" and msg["data"].get("room") == "c2":
                        send(conn, "room-message", {
                            "room": "c2", "from": "bot", "nick": "Bot z serwera", "id": "em1", "emojis": ["e1", "e2"],
                            "body": "Kot {emoji:e1:kot} i pies {emoji:e2:pies}, podrobiony {emoji:e3:pad}"})
                        send(conn, "message-react", {"room": "c2", "id": "em1", "reactions": ["{emoji:e2:pies}", "👍"]})
                    # Rozmowa grupowa (od 0.9.29): „bot” dzwoni, po wejściu dwa łącza spięte ze sobą – program
                    # rozmawia sam ze sobą, więc oba się łączą. Przy okazji kłódka i wzmianka w pokoju.
                    if msg.get("event") == "room-send" and msg["data"].get("body") == "Grupa":
                        send(conn, "chat-encryption", {"room": "c2", "state": "on", "text": "Kanał szyfrowany"})
                        send(conn, "room-message", {"room": "c2", "from": "bot", "nick": "Bot z serwera", "id": "wz1",
                                                    "body": "Ja na serwerze: dzwonię do ciebie"})
                        send(conn, "group-call", {"room": "c2", "active": True, "video": True,
                                                  "participants": ["bot"], "ring": "bot"})
                    if msg.get("event") == "group-call-join":
                        send(conn, "group-call", {"room": "c2", "active": True, "video": True, "participants": ["bot", "ola"]})
                        send(conn, "group-call-peer", {"room": "c2", "call": 41, "id": "bot", "offer": True})
                        send(conn, "group-call-peer", {"room": "c2", "call": 42, "id": "ola", "offer": False})
                    if msg.get("event") == "call-servers" and msg["data"].get("call") in (41, 42):
                        send(conn, "call-servers", {"call": msg["data"]["call"], "servers": []})
                    # Pusty kandydat (koniec listy) idzie tylko do wtyczki – w drugą stronę program go odrzuca.
                    if msg.get("event") in ("call-sdp", "call-candidate") and msg["data"].get("call") in (41, 42) \
                            and msg["data"].get("candidate") != "":
                        d = dict(msg["data"], call=83 - msg["data"]["call"])
                        if msg["event"] == "call-sdp":
                            d["offer"] = d["call"] == 42
                        send(conn, msg["event"], d)
                    if msg.get("event") == "group-call-leave":
                        send(conn, "group-call", {"room": "c2", "active": False})
                    # Po odpowiedzi okna – zaczepy (API 3): czeka na „przyklad/pong”, pyta „przyklad/ping”.
                    if msg.get("event") == "dialog-reply":
                        send(conn, "hook-register", {"name": "przyklad/pong"})
                        send(conn, "hook-send", {"name": "przyklad/ping", "data": {"n": 7}})


if __name__ == "__main__":
    main()
