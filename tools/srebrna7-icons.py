#!/usr/bin/env python3
"""Zestaw ikon skórki „Srebrna 7” z paczki Fugue Icons (Yusuke Kamiyamane, CC BY 3.0) – ikony
w stylu Windows 7 / Vista. Bierze wersję 32×32 (fugue-2x-icons, ostra na ekranach HiDPI, program
rysuje ją w 16 px) i zapisuje PNG pod nazwami z kontraktu skórek do docs/przyklady/srebrna-7/ikony/.

Użycie:
  git clone --depth 1 https://github.com/chrisjbillington/fugue-2x-icons.git <katalog>
  python3 -I tools/srebrna7-icons.py <katalog fugue-2x-icons>

Przyciski ramki okna (frame-*.svg) i ramka/zamknij.svg to rysunek własny skórki – skrypt ich nie rusza.
"""
import os
import sys

from PIL import Image

# nazwa z kontraktu → plik Fugue (bez .png)
MAP = {
    "state-available": "status",
    "state-chatty": "balloon-smiley",
    "state-away": "status-away",
    "state-busy": "status-busy",
    "state-unavailable": "status-offline",
    "state-connecting": "arrow-circle-double-135",
    "state-unread": "mail",
    "view-contacts": "user",
    "view-rooms": "users",
    "view-notifications": "bell",
    "emoticons": "smiley",
    "eraser": "eraser",
    "microphone": "microphone",
    "mic-off": "microphone--minus",
    "call": "telephone",
    "call-video": "webcam",
    "call-end": "telephone--minus",
    "camera-off": "webcam--minus",
    "history": "clock-history",
    "attention": "bell--exclamation",
    "notify": "bell",
    "contact-add": "user--plus",
    "account-add": "user--plus",
    "rooms": "balloons",
    "room-add": "balloon--plus",
    "room-list": "balloons-box",
    "tab-list": "application-list",
    "vcard": "card-address",
    "settings": "gear",
    "settings-basic": "gear",
    "settings-accounts": "user--pencil",
    "settings-look": "palette",
    "console": "application-terminal",
    "command": "application-terminal",
    "services": "server",
    "transport": "plug",
    "disconnect": "plug-disconnect",
    "quit": "door-open-out",
    "close": "cross",
    "message": "balloon",
    "favorite": "star",
    "search": "magnifier",
    "block": "prohibition",
    "refresh": "arrow-circle-315",
    "reopen": "arrow-return-180-left",
    "edit": "pencil",
    "copy": "document-copy",
    "delete": "bin",
    "open": "folder-open",
    "save": "disk",
    "help": "question",
    "about": "information",
    "addons": "puzzle",
    "privacy": "shield",
    "notice-info": "information",
    "notice-warning": "exclamation",
    "notice-error": "cross-circle",
    "notice-wait": "hourglass",
    "notice-secure": "lock",
    "notice-ok": "tick-circle",
    "advanced": "wrench-screwdriver",
    "transfers": "drive-download",
    "avatar": "user-silhouette",
    "system-look": "application-blue",
    "sort": "sort",
    "import-export": "folder-import",
    "mark-read": "mail-open",
    "timer": "clock",
    "keyboard": "keyboard",
    "link": "chain",
    "account": "user",
    "proxy": "globe-network",
    "skin": "paint-brush",
    "sound": "speaker-volume",
}


def main():
    src = sys.argv[1]
    icons = os.path.join(src, "icons-2x")
    out = os.path.join(os.path.dirname(__file__), "..", "docs", "przyklady", "srebrna-7", "ikony")
    os.makedirs(out, exist_ok=True)

    def load(name):
        return Image.open(os.path.join(icons, name + ".png")).convert("RGBA")

    def save(name, im):
        path = os.path.join(out, name + ".png")
        im.save(path, optimize=True)
        assert os.path.getsize(path) <= 64 * 1024, path

    for name, fugue in MAP.items():
        save(name, load(fugue))
    # Złożone jak warianty Fugue „--minus”: kula „zaraz wracam” z nakładką minus.
    xa = load("status-away")
    xa.alpha_composite(Image.open(os.path.join(src, "overlays", "minus.png")).convert("RGBA"), (18, 18))
    save("state-extended-away", xa)
    # Stan nieznany: szara kula z małym pytajnikiem w rogu.
    unknown = load("status-offline")
    q = load("question-small").crop((8, 8, 24, 24))
    unknown.alpha_composite(q, (16, 16))
    save("state-unknown", unknown)
    print(len(MAP) + 2, "ikon w", os.path.normpath(out))


main()
