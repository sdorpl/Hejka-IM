"""Drugi klient do testu okna: loguje się na serwer testowy (bez TLS, SASL PLAIN, tylko 127.0.0.1),
odpowiada na pytania o wersję programu, wysyła wiadomość po zadanym czasie i trzyma połączenie.

Użycie: xmpp-peer.py PORT NAZWA HASŁO DOMENA [--message DO TEKST OPÓŹNIENIE] [--stay SEKUNDY]
                     [--resource ZASÓB] [--priority LICZBA] [--status OPIS] [--stanza OPÓŹNIENIE XML]… [--displayed]
                     [--print-bodies] [--print-stanzas]
--stanza wysyła gotową strofę po zadanym czasie (można powtarzać); --displayed odpowiada na każdą
wiadomość z treścią znacznikiem „przeczytane” (XEP-0333); --print-bodies wypisuje treść każdej
otrzymanej wiadomości („treść: …”); --print-stanzas – każdą otrzymaną strofę iq i message („strofa: …”).
Tylko do serwera testowego (hejka-xmpp-testserver) – bez szyfrowania, minimalny odczyt XML.
"""
import base64
import re
import socket
import sys
import time
from xml.sax.saxutils import escape, quoteattr


def main(argv):
    if len(argv) < 5:
        sys.exit(__doc__)
    port, user, password, domain = int(argv[1]), argv[2], argv[3], argv[4]
    message = None
    stay = 30.0
    resource = "Peer"
    status = ""
    priority = 0
    stanzas = []
    displayed = False
    print_bodies = False
    print_stanzas = False
    rest = argv[5:]
    while rest:
        if rest[0] == "--message" and len(rest) >= 4:
            message = (rest[1], rest[2], float(rest[3]))
            rest = rest[4:]
        elif rest[0] == "--stay" and len(rest) >= 2:
            stay = float(rest[1])
            rest = rest[2:]
        elif rest[0] == "--resource" and len(rest) >= 2:
            resource = rest[1]
            rest = rest[2:]
        elif rest[0] == "--priority" and len(rest) >= 2:
            priority = max(-128, min(127, int(rest[1])))
            rest = rest[2:]
        elif rest[0] == "--status" and len(rest) >= 2:
            status = rest[1]
            rest = rest[2:]
        elif rest[0] == "--stanza" and len(rest) >= 3:
            stanzas.append((float(rest[1]), rest[2]))
            rest = rest[3:]
        elif rest[0] == "--print-bodies":
            print_bodies = True
            rest = rest[1:]
        elif rest[0] == "--print-stanzas":
            print_stanzas = True
            rest = rest[1:]
        elif rest[0] == "--displayed":
            displayed = True
            rest = rest[1:]
        else:
            sys.exit(__doc__)
    s = socket.create_connection(("127.0.0.1", port), timeout=10)
    buf = ""

    def send(x):
        s.sendall(x.encode())

    def read_until(pattern, timeout=10):
        nonlocal buf
        end = time.time() + timeout
        while not re.search(pattern, buf, re.S):
            if time.time() > end:
                sys.exit(f"brak odpowiedzi serwera: {pattern}")
            s.settimeout(max(0.1, end - time.time()))
            data = s.recv(65536)
            if not data:
                sys.exit("serwer zamknął połączenie")
            buf += data.decode("utf-8", "replace")
        m = re.search(pattern, buf, re.S)
        buf = buf[m.end():]
        return m

    header = (f"<?xml version='1.0'?><stream:stream to={quoteattr(domain)} version='1.0' "
              "xmlns='jabber:client' xmlns:stream='http://etherx.jabber.org/streams'>")
    send(header)
    read_until(r"</stream:features>")
    token = base64.b64encode(f"\0{user}\0{password}".encode()).decode()
    send(f"<auth xmlns='urn:ietf:params:xml:ns:xmpp-sasl' mechanism='PLAIN'>{token}</auth>")
    read_until(r"<success[^>]*/>|<success[^>]*>.*?</success>")
    send(header)
    read_until(r"</stream:features>")
    send(f"<iq type='set' id='b1'><bind xmlns='urn:ietf:params:xml:ns:xmpp-bind'><resource>{escape(resource)}</resource></bind></iq>")
    read_until(r"<iq[^>]*id=['\"]b1['\"].*?</iq>")
    prio = f"<priority>{priority}</priority>" if priority else ""
    send(f"<presence><status>{escape(status)}</status>{prio}</presence>" if status else f"<presence>{prio}</presence>")
    start = time.time()
    sent = False
    while time.time() - start < stay:
        if message and not sent and time.time() - start >= message[2]:
            send(f"<message to={quoteattr(message[0])} type='chat'><body>{escape(message[1])}</body></message>")
            sent = True
        while stanzas and time.time() - start >= stanzas[0][0]:
            send(stanzas.pop(0)[1])
        try:
            s.settimeout(0.2)
            data = s.recv(65536)
            if not data:
                break
            buf += data.decode("utf-8", "replace")
        except socket.timeout:
            pass
        if print_stanzas:
            for m in re.finditer(r"<(iq|message)\b[^>]*?(?:/>|>.*?</\1>)", buf, re.S):
                print(f"strofa: {m.group(0)}", flush=True)
        # Odpowiedzi na pytania o wersję (XEP-0092).
        for m in re.finditer(r"<iq\b([^>]*)>(.*?)</iq>", buf, re.S):
            attrs, body = m.group(1), m.group(2)
            if "jabber:iq:version" in body and re.search(r"type=['\"]get['\"]", attrs):
                iq_id = re.search(r"id=['\"]([^'\"]+)['\"]", attrs).group(1)
                frm = re.search(r"from=['\"]([^'\"]+)['\"]", attrs).group(1)
                send(f"<iq type='result' id={quoteattr(iq_id)} to={quoteattr(frm)}><query xmlns='jabber:iq:version'>"
                     "<name>Peer</name><version>1.0</version><os>Test</os></query></iq>")
        # Znacznik „przeczytane” dla wiadomości z treścią (XEP-0333).
        for m in re.finditer(r"<message\b([^>]*)>(.*?)</message>", buf, re.S):
            attrs, body = m.group(1), m.group(2)
            mid = re.search(r"\bid=['\"]([^'\"]+)['\"]", attrs)
            frm = re.search(r"from=['\"]([^'\"]+)['\"]", attrs)
            got = re.search(r"<body>(.*?)</body>", body, re.S)
            if print_bodies and got:
                print(f"treść: {got.group(1)}", flush=True)
            if displayed and mid and frm and "<body" in body:
                send(f"<message to={quoteattr(frm.group(1))} type='chat'><displayed xmlns='urn:xmpp:chat-markers:0' "
                     f"id={quoteattr(mid.group(1))}/></message>")
        if "</message>" in buf:
            buf = re.sub(r".*</message>", "", buf, flags=re.S)
        buf = re.sub(r".*</iq>", "", buf, flags=re.S) if "</iq>" in buf else buf[-65536:]
    send("</stream:stream>")
    s.close()


if __name__ == "__main__":
    main(sys.argv)
