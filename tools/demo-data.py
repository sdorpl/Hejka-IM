#!/usr/bin/env python3
"""Dane pokazowe do zrzutów na witrynę (docs/ZRZUTY-WITRYNY.md): serwer testowy z listą kontaktów i rozmówcy.

Użycie: tools/demo-data.py <katalog danych programu> [--server PLIK] [--port N] [--no-files]
Uruchamia hejka-xmpp-testserver (tylko 127.0.0.1), zapisuje w katalogu danych accounts.json i secrets.json
(konto jan@hejka.test) i czyta polecenia ze standardowego wejścia, każde kończy wierszem „OK <polecenie>”:
  rozmowa  – rozmowa Jana z Olą (Jan pisze z drugiego urządzenia, więc program ma mieć włączone kopie),
  marta    – dwie nieprzeczytane wiadomości od Marty,
  pokoj    – rozmowa w pokoju gory@muc.hejka.test (program powinien już w nim być),
  koniec   – zamknięcie serwera.
Wszystkie osoby, adresy, awatary i rysunki są zmyślone i rysowane tutaj (Pillow).
"""
import argparse
import base64
import hashlib
import io
import json
import re
import socket
import subprocess
import sys
import threading
import time
import urllib.request
from pathlib import Path
from xml.sax.saxutils import escape, quoteattr

try:
    from PIL import Image, ImageDraw
except ImportError:  # Windows: przenośny Python bez Pillow – rysunki gotowe z --draw (niżej)
    Image = ImageDraw = None

ART = Path(__file__).resolve().parent / "rysunki"
DOMAIN = "hejka.test"
ROOM = f"gory@muc.{DOMAIN}"
# login: (nazwa, grupa, show, opis, tło, włosy, bluza)
PEOPLE = {
    "ola": ("Ola", "Znajomi", "chat", "Na kawie, zaraz wracam", "#f2b84b", "#6b3a1e", "#c8443c"),
    "piotr": ("Piotr", "Znajomi", "away", "Spacer z psem", "#6fb08a", "#2c2420", "#2f5d8c"),
    "ewa": ("Ewa", "Znajomi", None, "", "#c59ad6", "#d9b064", "#4b3f72"),
    "marta": ("Marta", "Praca", "dnd", "Spotkanie do 15:00", "#ef8f7a", "#1d1a22", "#3a7d7a"),
    "tomek": ("Tomek", "Praca", "", "", "#7fa6e0", "#8a5a34", "#4a4f5c"),
    "jan": ("Jan", "", "", "", "#8d93b8", "#3b2b20", "#d08a2e"),
}


def png(im):
    b = io.BytesIO()
    im.save(b, "PNG")
    return b.getvalue()


def avatar(login, size=96):
    """Prosta rysowana głowa na barwnym tle."""
    if Image is None:
        return (ART / f"{login}.png").read_bytes()
    bg, hair, shirt = PEOPLE[login][4:]
    im = Image.new("RGB", (384, 384), bg)
    d = ImageDraw.Draw(im)
    skin = "#f3cda6"
    long_hair = login in ("ola", "ewa", "marta")
    if long_hair:
        d.rounded_rectangle((88, 70, 296, 300), 96, fill=hair)
    d.ellipse((40, 280, 344, 560), fill=shirt)
    d.rounded_rectangle((162, 240, 222, 310), 24, fill="#e3b88e")
    d.ellipse((112, 92, 272, 278), fill=skin)
    d.pieslice((104, 68, 280, 240), 180, 360, fill=hair)
    if long_hair:
        d.pieslice((60, 60, 250, 210), 290, 400, fill=hair)
    for x in (158, 214):
        d.ellipse((x, 176, x + 14, 192), fill="#2a2430")
    d.arc((160, 190, 226, 244), 25, 155, fill="#a4493d", width=7)
    if login == "tomek":
        for x in (142, 200):
            d.ellipse((x, 162, x + 46, 206), outline="#2a2430", width=6)
        d.line((188, 182, 200, 182), fill="#2a2430", width=6)
    return png(im.resize((size, size), Image.LANCZOS))


def mountains():
    """Rysunek gór o zachodzie – obrazek w rozmowie."""
    if Image is None:
        return (ART / "tatry.jpg").read_bytes()
    w, h = 1280, 640
    im = Image.new("RGB", (w, h))
    d = ImageDraw.Draw(im)
    top, low = (54, 74, 130), (250, 178, 120)
    for y in range(h):
        k = min(1, y / (h * 0.7))
        d.line((0, y, w, y), fill=tuple(int(a + (b - a) * k) for a, b in zip(top, low)))
    d.ellipse((860, 150, 990, 280), fill="#ffe9b8")
    layers = [
        ("#8c7fa6", [(0, 470), (160, 330), (300, 430), (480, 240), (640, 420), (820, 300), (1000, 440), (1150, 350), (1280, 450)]),
        ("#5d5f8c", [(0, 560), (200, 450), (380, 540), (560, 400), (760, 560), (960, 430), (1280, 580)]),
        ("#2f4a5c", [(0, 640), (240, 560), (520, 650), (820, 550), (1280, 670)]),
        ("#1d3338", [(0, 730), (400, 670), (800, 730), (1280, 690)]),
    ]
    for color, pts in layers:
        d.polygon([(0, h), *((x, y - 100) for x, y in pts), (w, h)], fill=color)
    d.polygon([(480, 140), (440, 196), (470, 190), (492, 210), (520, 188), (530, 196)], fill="#f7f2f5")
    d.polygon([(820, 200), (788, 226), (818, 222), (838, 234), (856, 222)], fill="#f7f2f5")
    for x in range(20, w, 74):
        y = 600 + (x * 37) % 40
        d.polygon([(x, y - 90), (x - 26, y), (x + 26, y)], fill="#14262a")
    im = im.crop((0, 100, w, h))
    b = io.BytesIO()
    im.save(b, "JPEG", quality=90)
    return b.getvalue()


class Client:
    """Najprostszy klient XMPP do serwera testowego (bez TLS, SASL PLAIN)."""

    def __init__(self, port, login, resource):
        self.login, self.buf, self.n = login, "", 0
        self.lock = threading.Condition()
        self.s = socket.create_connection(("127.0.0.1", port), timeout=10)
        self.s.settimeout(None)
        threading.Thread(target=self._read, daemon=True).start()
        head = (f"<?xml version='1.0'?><stream:stream to='{DOMAIN}' version='1.0' xmlns='jabber:client' "
                "xmlns:stream='http://etherx.jabber.org/streams'>")
        self.send(head)
        self.wait(r"</stream:features>")
        token = base64.b64encode(f"\0{login}\0{login}".encode()).decode()
        self.send(f"<auth xmlns='urn:ietf:params:xml:ns:xmpp-sasl' mechanism='PLAIN'>{token}</auth>")
        self.wait(r"<success")
        self.send(head)
        self.wait(r"</stream:features>")
        self.iq("set", f"<bind xmlns='urn:ietf:params:xml:ns:xmpp-bind'><resource>{resource}</resource></bind>")

    def _read(self):
        while True:
            try:
                data = self.s.recv(65536)
            except OSError:
                data = b""
            with self.lock:
                if not data:
                    self.buf += "\0"
                    self.lock.notify_all()
                    return
                self.buf = (self.buf + data.decode("utf-8", "replace"))[-300000:]
                self.lock.notify_all()

    def send(self, xml):
        self.s.sendall(xml.encode())

    def wait(self, pattern, timeout=10):
        with self.lock:
            if not self.lock.wait_for(lambda: re.search(pattern, self.buf, re.S), timeout):
                raise RuntimeError(f"{self.login}: brak odpowiedzi serwera: {pattern}")
            m = re.search(pattern, self.buf, re.S)
            self.buf = self.buf[m.end():]
            return m

    def iq(self, kind, payload, to=None):
        self.n += 1
        i = f"demo{self.n}"
        self.send(f"<iq type='{kind}' id='{i}'{f' to={quoteattr(to)}' if to else ''}>{payload}</iq>")
        return self.wait(rf"<iq[^>]*id=['\"]{i}['\"][^>]*?(?:/>|>.*?</iq>)")[0]

    def message(self, to, body, mid, extra="", kind="chat"):
        self.send(f"<message to={quoteattr(to)} type='{kind}' id='{mid}'><body>{escape(body)}</body>"
                  f"<origin-id xmlns='urn:xmpp:sid:0' id='{mid}'/>{extra}</message>")

    def close(self):
        self.send("</stream:stream>")
        time.sleep(0.2)
        self.s.close()


def sign_in(port, login, resource="Hejka"):
    c = Client(port, login, resource)
    name, _, show, status = PEOPLE[login][:4]
    photo = avatar(login)
    c.iq("set", f"<vCard xmlns='vcard-temp'><FN>{name}</FN><PHOTO><TYPE>image/png</TYPE>"
                f"<BINVAL>{base64.b64encode(photo).decode()}</BINVAL></PHOTO></vCard>")
    c.extra = (f"<x xmlns='vcard-temp:x:update'><photo>{hashlib.sha1(photo).hexdigest()}</photo></x>"
               + (f"<show>{show}</show>" if show else "") + (f"<status>{escape(status)}</status>" if status else ""))
    if show is not None:
        c.send(f"<presence>{c.extra}</presence>")
    return c


def upload(c, name, data, host):
    xml = c.iq("get", f"<request xmlns='urn:xmpp:http:upload:0' filename='{name}' size='{len(data)}' "
                      "content-type='image/jpeg'/>", f"upload.{DOMAIN}")
    put = re.search(r"<put[^>]*url=['\"]([^'\"]+)", xml)[1]
    get = re.search(r"<get[^>]*url=['\"]([^'\"]+)", xml)[1]
    auth = re.search(r"<header[^>]*>([^<]+)</header>", xml)[1]
    req = urllib.request.Request(put, data, {"Authorization": auth}, method="PUT")
    urllib.request.urlopen(req, timeout=10).close()
    return get.replace("127.0.0.1", host)


def talk(port, peers, host):
    """Rozmowa z Olą. `<` – Ola, `>` – Jan (z drugiego urządzenia)."""
    ola, me = peers["ola"], Client(port, "jan", "Telefon")
    jan = f"jan@{DOMAIN}"
    her = f"ola@{DOMAIN}"
    url = upload(ola, "tatry.jpg", mountains(), host)
    ola.message(jan, "Hej! Jedziemy w góry w sobotę?", "o1")
    time.sleep(0.7)
    me.message(her, "Jasne, o której ruszamy?", "j1")
    time.sleep(0.7)
    ola.message(jan, "Pociąg jest o 6:40. Wiem, wcześnie :)", "o2")
    time.sleep(0.7)
    quote = "> Pociąg jest o 6:40. Wiem, wcześnie :)\n"
    me.message(her, quote + "Dam radę, wezmę termos z kawą.", "j2",
               f"<reply xmlns='urn:xmpp:reply:0' to='{her}' id='o2'/><fallback xmlns='urn:xmpp:fallback:0' "
               f"for='urn:xmpp:reply:0'><body start='0' end='{len(quote)}'/></fallback>")
    time.sleep(0.7)
    ola.send(f"<message to='{jan}' type='chat' id='r1'><reactions id='j2' xmlns='urn:xmpp:reactions:0'>"
             "<reaction>👍</reaction></reactions><store xmlns='urn:xmpp:hints'/></message>")
    ola.message(jan, url, "o3", f"<x xmlns='jabber:x:oob'><url>{url}</url></x>")
    time.sleep(0.7)
    ola.message(jan, "Taki widok był tam rok temu", "o4")
    time.sleep(0.7)
    me.message(her, "Piękny! Kupuję bilety.", "j3")
    time.sleep(0.7)
    ola.send(f"<message to='{jan}' type='chat' id='d1'><displayed xmlns='urn:xmpp:chat-markers:0' id='j3'/></message>")
    me.close()


def room_talk(peers):
    lines = [("ola", "Hej wszystkim! Widzimy się w sobotę na dworcu."),
             ("piotr", "Mogę zabrać psa?"),
             ("ola", "Pewnie, na tym szlaku wolno :)"),
             ("tomek", "Zarezerwowałem schronisko na sześć osób."),
             ("piotr", "Super. Biorę mapę i czekoladę."),
             ("tomek", "Zapowiadają słońce, ale weźcie kurtki.")]
    for i, (who, text) in enumerate(lines):
        peers[who].message(ROOM, text, f"p{i}", kind="groupchat")
        time.sleep(0.5)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    root = Path(__file__).resolve().parent.parent
    ap.add_argument("data")
    ap.add_argument("--server", default=root / "target/release/hejka-xmpp-testserver")
    ap.add_argument("--port", type=int, default=15397)
    ap.add_argument("--no-files", action="store_true", help="bez zapisu kont (katalog danych na telefonie)")
    ap.add_argument("--file-host", default="127.0.0.1", help="nazwa serwera plików w odnośnikach (musi wskazywać 127.0.0.1)")
    # Karta konta w 0.9.20 nie skaluje awatara – obrazek w rozmiarze pola (komputer 32, telefon 44).
    ap.add_argument("--own-avatar", type=int, default=32, help="bok awatara Jana w pikselach")
    ap.add_argument("--draw", action="store_true", help="tylko zapis rysunków do katalogu danych (dla Pythona bez Pillow)")
    a = ap.parse_args()
    if a.draw:
        out = Path(a.data)
        out.mkdir(parents=True, exist_ok=True)
        for login in PEOPLE:
            (out / f"{login}.png").write_bytes(avatar(login, a.own_avatar if login == "jan" else 96))
        (out / "tatry.jpg").write_bytes(mountains())
        return
    if not a.no_files:
        data = Path(a.data)
        data.mkdir(parents=True, exist_ok=True)
        (data / "accounts.json").write_text(json.dumps({"accounts": [{
            "id": 1, "jid": f"jan@{DOMAIN}", "resource": "Hejka", "priority": 0, "host": "127.0.0.1",
            "port": a.port, "auto_connect": True, "tls": "none"}]}))
        (data / "secrets.json").write_text('{"passwords": {"1": "jan"}}')
        (data / "secrets.json").chmod(0o600)
    cmd = [str(a.server), "--port", str(a.port), "--room", "gory:Wyjazd w góry"]
    for login, (name, group, *_) in PEOPLE.items():
        cmd += ["--user", f"{login}:{login}"]
        if group:
            cmd += ["--contact", f"jan:{login}@{DOMAIN}:{group}:{name}", "--contact", f"{login}:jan@{DOMAIN}:Znajomi:Jan"]
    server = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL)
    try:
        time.sleep(1)
        peers = {login: sign_in(a.port, login) for login in PEOPLE if login != "jan"}
        peers.pop("ewa").close()
        me = Client(a.port, "jan", "Telefon")  # awatar Jana na serwerze
        photo = base64.b64encode(avatar("jan", a.own_avatar)).decode()
        me.iq("set", f"<vCard xmlns='vcard-temp'><FN>Jan</FN><PHOTO><TYPE>image/png</TYPE><BINVAL>{photo}</BINVAL></PHOTO></vCard>")
        me.close()
        for login in ("ola", "piotr", "tomek"):
            nick = PEOPLE[login][0]
            peers[login].send(f"<presence to='{ROOM}/{nick}'><x xmlns='http://jabber.org/protocol/muc'/>{peers[login].extra}</presence>")
            time.sleep(0.2)
        peers["ola"].send(f"<message to='{ROOM}' type='groupchat'><subject>Sobota, 6:40, peron 2</subject></message>")
        print("OK start", flush=True)
        for line in sys.stdin:
            c = line.strip()
            if c == "koniec":
                break
            if c == "rozmowa":
                talk(a.port, peers, a.file_host)
            elif c == "marta":
                for i, t in enumerate(("Cześć, masz chwilę po spotkaniu?", "Wysłałam Ci plan na przyszły tydzień.")):
                    peers["marta"].message(f"jan@{DOMAIN}", t, f"m{i}")
                    time.sleep(0.4)
            elif c == "pokoj":
                room_talk(peers)
            else:
                print(f"nieznane polecenie: {c}", file=sys.stderr)
            print(f"OK {c}", flush=True)
    finally:
        server.terminate()


if __name__ == "__main__":
    main()
