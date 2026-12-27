#!/usr/bin/env python3
"""Zestaw ikon skórki „Srebrna 7” z paczki Oxygen Icons (KDE, LGPL-3.0-or-later) – szklane, kolorowe
ikony z czasów Windows 7 / Vista. Rysuje je z oryginałów SVG w 96×96 px (telefon rysuje ikony na ok.
80–100 px, komputer na 16–64 px) i zapisuje PNG pod nazwami z kontraktu skórek do
docs/przyklady/srebrna-7/ikony/. Kule stanów to rysunek własny skórki (SVG).

Potrzebne: PyGObject z Rsvg 2.0, pycairo, Pillow z libimagequant. Użycie:
  curl -LO https://deb.debian.org/debian/pool/main/o/oxygen-icons/oxygen-icons_6.1.0+dfsg.orig.tar.xz
  tar xf oxygen-icons_*.tar.xz -C <katalog> --strip-components=1
  python3 -I tools/srebrna7-icons.py <katalog>

Przyciski ramki okna (frame-*.svg) i ramka/zamknij.svg to rysunek własny skórki – skrypt ich nie rusza.
"""
import gzip
import io
import os
import sys

import cairo
import gi
from PIL import Image

gi.require_version("Rsvg", "2.0")
from gi.repository import Rsvg  # noqa: E402

SIZE = 96
PLUS, MINUS, STOP = "actions/list-add", "actions/list-remove", "actions/dialog-cancel"
PEOPLE = ("places/user-identity", "apps/system-users", "actions/user-group-new", "actions/user-properties")

# nazwa z kontraktu → plik Oxygen w scalable/ (bez .svgz) albo (plik, znaczek w prawym dolnym rogu)
MAP = {
    "about": "status/dialog-information",
    "account": "places/user-identity",
    "account-add": ("places/user-identity", PLUS),
    "addons": "apps/preferences-plugin",
    "advanced": "categories/preferences-system",
    "attention": "status/dialog-warning",
    "avatar": "places/user-identity",
    "block": "actions/im-ban-user",
    "call": "actions/call-start",
    "call-end": "actions/call-stop",
    "call-video": "devices/camera-web",
    "camera": "devices/camera-photo",
    "camera-off": ("devices/camera-web", STOP),
    "close": "actions/window-close",
    "collapse": "actions/arrow-up-double",
    "command": "actions/system-run",
    "console": "apps/utilities-terminal",
    "contact-add": ("places/user-identity", PLUS),
    "copy": "actions/edit-copy",
    "delete": "places/user-trash",
    "disconnect": "actions/network-disconnect",
    "down": "actions/arrow-down",
    "edit": "actions/document-edit",
    "emoticons": "emotes/face-smile",
    "eraser": "actions/draw-eraser",
    "favorite": "actions/rating",
    "group-add": "actions/user-group-new",
    "help": "categories/system-help",
    "history": "actions/document-open-recent",
    "import-export": "apps/kontact-import-wizard",
    "keyboard": "devices/input-keyboard",
    "language": "actions/character-set",
    "link": "actions/insert-link",
    "mark-read": "status/mail-read",
    "message": "apps/telepathy-kde",
    "mic-off": ("devices/audio-input-microphone", STOP),
    "microphone": "devices/audio-input-microphone",
    "notice-error": "status/dialog-error",
    "notice-info": "status/dialog-information",
    "notice-ok": "actions/dialog-ok-apply",
    "notice-secure": "status/object-locked",
    "notice-wait": "actions/view-history",
    "notice-warning": "status/dialog-warning",
    "notify": "apps/preferences-desktop-notification-bell",
    "open": "status/folder-open",
    "privacy": "status/security-high",
    "proxy": "categories/preferences-system-network",
    "quit": "actions/system-shutdown",
    "refresh": "actions/view-refresh",
    "reopen": "actions/edit-undo",
    "room-add": ("apps/system-users", PLUS),
    "room-list": "actions/view-list-details",
    "rooms": "apps/system-users",
    "save": "actions/document-save",
    "search": "actions/edit-find",
    "services": "places/network-server",
    "settings": "categories/applications-system",
    "settings-accounts": "actions/user-properties",
    "settings-basic": "categories/applications-system",
    "settings-look": "apps/preferences-desktop-theme",
    "skin": "apps/preferences-desktop-color",
    "sort": "actions/view-sort-ascending",
    "sound": "apps/preferences-desktop-sound",
    "state-connecting": "actions/view-refresh",
    "state-unread": "status/mail-unread-new",
    "system-look": "apps/preferences-system-windows",
    "tab-list": "actions/view-list-text",
    "timer": "apps/clock",
    "transfers": "places/folder-downloads",
    "transport": "actions/network-connect",
    "typing-active": "apps/telepathy-kde",
    "typing-composing": "actions/document-edit",
    "typing-gone": "actions/dialog-close",
    "typing-inactive": "actions/system-suspend",
    "typing-paused": "actions/media-playback-pause",
    "up": "actions/arrow-up",
    "vcard": "apps/office-address-book",
    "view-contacts": "places/user-identity",
    "view-notifications": "apps/preferences-desktop-notification-bell",
    "view-rooms": "apps/system-users",
}

WHITE = 'fill="none" stroke="#fff" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"'
# stan → (jasny, ciemny kolor kuli, znak na kuli)
STATES = {
    "state-available": ("#8fe07a", "#1f8a1c", ""),
    "state-chatty": ("#8fe07a", "#1f8a1c",
                     '<g fill="#fff"><circle cx="9.5" cy="16" r="2.2"/><circle cx="16" cy="16" r="2.2"/>'
                     '<circle cx="22.5" cy="16" r="2.2"/></g>'),
    "state-away": ("#ffe066", "#d99a00", f'<path d="M16 9.5V16l4.5 3" {WHITE}/>'),
    "state-extended-away": ("#ffb84d", "#c46200", f'<path d="M16 9.5V16l4.5 3" {WHITE}/>'),
    "state-busy": ("#ff8a75", "#b81d10", f'<path d="M10 16h12" {WHITE}/>'),
    "state-unavailable": ("#dfe5ec", "#7f8b99", f'<path d="M12 12l8 8M20 12l-8 8" {WHITE}/>'),
    "state-unknown": ("#dfe5ec", "#7f8b99",
                      f'<path d="M12.5 12.8a3.6 3.6 0 1 1 5.3 3.2c-1.3.7-1.8 1.3-1.8 2.6" {WHITE}/>'
                      '<circle cx="16" cy="23" r="1.9" fill="#fff"/>'),
}


def orb(light, dark, mark):
    # Pod znakiem słabszy połysk i ciemny cień, żeby biały znak był wyraźny także w 16 px.
    gloss = ".4" if mark else ".85"
    shadow = mark.replace("#fff", dark)
    shadow = f'<g transform="translate(0 1)">{shadow}</g>' if mark else ""
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><defs>'
        f'<radialGradient id="k" cx="16" cy="25" r="20" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="{light}"/>'
        f'<stop offset="1" stop-color="{dark}"/></radialGradient>'
        '<linearGradient id="p" x1="0" y1="3" x2="0" y2="16" gradientUnits="userSpaceOnUse">'
        f'<stop offset="0" stop-color="#fff" stop-opacity="{gloss}"/><stop offset="1" stop-color="#fff" stop-opacity=".1"/>'
        '</linearGradient></defs>'
        f'<circle cx="16" cy="16" r="13" fill="url(#k)" stroke="{dark}" stroke-width="1.5"/>'
        '<ellipse cx="16" cy="9.8" rx="9.5" ry="6" fill="url(#p)"/>'
        f'{shadow}{mark}</svg>\n')


def render(src, name, size):
    base = os.path.join(src, "scalable", name)
    path = next(p for p in (base + ".svgz", base + ".svg") if os.path.exists(p))
    with open(path, "rb") as f:
        data = f.read()
    if data[:2] == b"\x1f\x8b":
        data = gzip.decompress(data)
    handle = Rsvg.Handle.new_from_data(data)
    surface = cairo.ImageSurface(cairo.FORMAT_ARGB32, size, size)
    area = Rsvg.Rectangle()
    area.x = area.y = 0
    area.width = area.height = size
    handle.render_document(cairo.Context(surface), area)
    out = io.BytesIO()
    surface.write_to_png(out)
    return Image.open(out).convert("RGBA")


def blue_shirt(im):
    """Postacie Oxygen mają białe koszulki – na białej liście kontaktów giną, więc barwimy je na niebiesko."""
    px = im.load()
    for y in range(im.height * 45 // 100, im.height):
        for x in range(im.width):
            r, g, b, a = px[x, y]
            if a and max(r, g, b) > 90 and max(r, g, b) - min(r, g, b) < 26:
                px[x, y] = (r * 96 // 255, g * 156 // 255, b * 226 // 255, a)
    return im


def icon(src, spec):
    name, mark = (spec, None) if isinstance(spec, str) else spec
    im = render(src, name, SIZE)
    if name in PEOPLE:
        im = blue_shirt(im)
    if not mark:
        return im
    small = SIZE // 2
    im.alpha_composite(render(src, mark, small), (SIZE - small, SIZE - small))
    return im


def main():
    src = sys.argv[1]
    out = os.path.join(os.path.dirname(__file__), "..", "docs", "przyklady", "srebrna-7", "ikony")
    if len(sys.argv) > 2:
        out = sys.argv[2]
    os.makedirs(out, exist_ok=True)
    total = 0
    for name, spec in MAP.items():
        path = os.path.join(out, name + ".png")
        # Paleta 256 barw z płynną przezroczystością (libimagequant): plik 3 razy mniejszy, bez smug pod cieniami.
        icon(src, spec).quantize(256, Image.Quantize.LIBIMAGEQUANT).save(path, optimize=True)
        assert os.path.getsize(path) <= 64 * 1024, path
        total += os.path.getsize(path)
    for name, spec in STATES.items():
        with open(os.path.join(out, name + ".svg"), "w", encoding="utf-8") as f:
            f.write(orb(*spec))
    print(len(MAP) + len(STATES), "ikon w", os.path.normpath(out), f"({total // 1024} KiB PNG)")


main()
