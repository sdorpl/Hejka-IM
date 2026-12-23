"""Sterownik myszy i klawiatury X11 (XTest przez ctypes) do testów okna na Xvfb.

Użycie:
  xtest.py click X Y          klik lewym przyciskiem w punkcie ekranu
  xtest.py rclick X Y         klik prawym przyciskiem (menu podręczne)
  xtest.py dclick X Y         podwójny klik lewym przyciskiem
  xtest.py ctrlclick X Y      klik z wciśniętym Ctrl (zaznaczanie kilku pozycji)
  xtest.py move X Y           ruch myszy bez kliku (np. podpowiedź po najechaniu)
  xtest.py drag X1 Y1 X2 Y2 [MS]  przeciągnięcie lewym przyciskiem (gest przesunięcia; MS – czas, domyślnie 300)
  xtest.py wheel X Y N         kółko myszy w punkcie: N ząbków w dół (ujemne – w górę)
  xtest.py hold X Y [MS]      przytrzymanie lewego przycisku (domyślnie 700 ms – przytrzymanie dotykowe)
  xtest.py type TEKST         wpisuje tekst (ASCII, układ US)
  xtest.py key NAZWA          naciska klawisz o nazwie keysym, np. Return, Tab, Escape;
                              z modyfikatorem: ctrl+w, shift+Tab
  xtest.py resize OKNO W H    zmienia rozmiar okna X o identyfikatorze OKNO (np. 0x400003) – niski ekran
  xtest.py raise OKNO         okno OKNO na wierzch (Xvfb bez menedżera okien)
  xtest.py place OKNO X Y     przesuwa okno OKNO w punkt ekranu (dwa programy obok siebie, Xvfb bez menedżera okien)
Bez zależności poza libX11 i libXtst.
"""
import ctypes
import sys
import time

x11 = ctypes.CDLL("libX11.so.6")
xt = ctypes.CDLL("libXtst.so.6")
x11.XOpenDisplay.restype = ctypes.c_void_p
x11.XOpenDisplay.argtypes = [ctypes.c_char_p]
x11.XFlush.argtypes = [ctypes.c_void_p]
x11.XStringToKeysym.restype = ctypes.c_ulong
x11.XStringToKeysym.argtypes = [ctypes.c_char_p]
x11.XKeysymToKeycode.restype = ctypes.c_ubyte
x11.XKeysymToKeycode.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
xt.XTestFakeMotionEvent.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_ulong]
xt.XTestFakeButtonEvent.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_int, ctypes.c_ulong]
xt.XTestFakeKeyEvent.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_int, ctypes.c_ulong]
x11.XResizeWindow.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_uint, ctypes.c_uint]
x11.XRaiseWindow.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
x11.XMoveWindow.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int, ctypes.c_int]

NAMES = {" ": "space", "@": "at", ".": "period", "-": "minus", "_": "underscore", "/": "slash", ":": "colon",
         ",": "comma", "<": "less", ">": "greater", "=": "equal", "'": "apostrophe", "{": "braceleft", "}": "braceright",
         "*": "asterisk"}
MODIFIERS = {"ctrl": "Control_L", "shift": "Shift_L", "alt": "Alt_L"}
SHIFT = set("@_:>{}*") | set("ABCDEFGHIJKLMNOPQRSTUVWXYZ")


def display():
    d = x11.XOpenDisplay(None)
    if not d:
        sys.exit("brak serwera X (DISPLAY)")
    return d


def flush(d, pause=0.05):
    x11.XFlush(d)
    time.sleep(pause)


def press(d, keysym, shift=False):
    kc = x11.XKeysymToKeycode(d, x11.XStringToKeysym(keysym.encode()))
    if not kc:
        sys.exit(f"nieznany klawisz: {keysym}")
    sh = x11.XKeysymToKeycode(d, x11.XStringToKeysym(b"Shift_L"))
    if shift:
        xt.XTestFakeKeyEvent(d, sh, 1, 0)
    xt.XTestFakeKeyEvent(d, kc, 1, 0)
    xt.XTestFakeKeyEvent(d, kc, 0, 0)
    if shift:
        xt.XTestFakeKeyEvent(d, sh, 0, 0)
    flush(d, 0.02)


def main(argv):
    if len(argv) < 2:
        sys.exit(__doc__)
    d = display()
    cmd = argv[1]
    if cmd in ("click", "rclick") and len(argv) == 4:
        button = 1 if cmd == "click" else 3
        xt.XTestFakeMotionEvent(d, -1, int(argv[2]), int(argv[3]), 0)
        flush(d)
        xt.XTestFakeButtonEvent(d, button, 1, 0)
        xt.XTestFakeButtonEvent(d, button, 0, 0)
        flush(d, 0.2)
    elif cmd == "dclick" and len(argv) == 4:
        xt.XTestFakeMotionEvent(d, -1, int(argv[2]), int(argv[3]), 0)
        flush(d)
        for _ in range(2):
            xt.XTestFakeButtonEvent(d, 1, 1, 0)
            xt.XTestFakeButtonEvent(d, 1, 0, 0)
            flush(d, 0.05)
        flush(d, 0.2)
    elif cmd == "ctrlclick" and len(argv) == 4:
        # Klik z wciśniętym Ctrl (zaznaczanie kilku pozycji listy).
        ctrl = x11.XKeysymToKeycode(d, x11.XStringToKeysym(b"Control_L"))
        xt.XTestFakeMotionEvent(d, -1, int(argv[2]), int(argv[3]), 0)
        flush(d)
        xt.XTestFakeKeyEvent(d, ctrl, 1, 0)
        flush(d, 0.03)
        xt.XTestFakeButtonEvent(d, 1, 1, 0)
        xt.XTestFakeButtonEvent(d, 1, 0, 0)
        flush(d, 0.03)
        xt.XTestFakeKeyEvent(d, ctrl, 0, 0)
        flush(d, 0.2)
    elif cmd == "drag" and len(argv) in (6, 7):
        x1, y1, x2, y2 = (int(a) for a in argv[2:6])
        ms = int(argv[6]) if len(argv) == 7 else 300
        steps = max(4, ms // 16)
        xt.XTestFakeMotionEvent(d, -1, x1, y1, 0)
        flush(d)
        xt.XTestFakeButtonEvent(d, 1, 1, 0)
        flush(d, 0.03)
        for i in range(1, steps + 1):
            xt.XTestFakeMotionEvent(d, -1, x1 + (x2 - x1) * i // steps, y1 + (y2 - y1) * i // steps, 0)
            flush(d, ms / steps / 1000)
        xt.XTestFakeButtonEvent(d, 1, 0, 0)
        flush(d, 0.2)
    elif cmd == "hold" and len(argv) in (4, 5):
        ms = int(argv[4]) if len(argv) == 5 else 700
        xt.XTestFakeMotionEvent(d, -1, int(argv[2]), int(argv[3]), 0)
        flush(d)
        xt.XTestFakeButtonEvent(d, 1, 1, 0)
        flush(d, ms / 1000)
        xt.XTestFakeButtonEvent(d, 1, 0, 0)
        flush(d, 0.2)
    elif cmd == "wheel" and len(argv) == 5:
        n = int(argv[4])
        xt.XTestFakeMotionEvent(d, -1, int(argv[2]), int(argv[3]), 0)
        flush(d)
        for _ in range(abs(n)):
            b = 5 if n > 0 else 4
            xt.XTestFakeButtonEvent(d, b, 1, 0)
            xt.XTestFakeButtonEvent(d, b, 0, 0)
            flush(d, 0.05)
        flush(d, 0.3)
    elif cmd == "move" and len(argv) == 4:
        xt.XTestFakeMotionEvent(d, -1, int(argv[2]), int(argv[3]), 0)
        flush(d, 0.2)
    elif cmd == "type" and len(argv) == 3:
        for ch in argv[2]:
            if not ch.isascii():
                sys.exit(f"tylko ASCII: {ch!r}")
            press(d, NAMES.get(ch, ch.lower() if ch.isupper() else ch), ch in SHIFT)
    elif cmd == "key" and len(argv) == 3:
        *mods, key = argv[2].split("+")
        codes = []
        for m in mods:
            if m.lower() not in MODIFIERS:
                sys.exit(f"nieznany modyfikator: {m}")
            codes.append(x11.XKeysymToKeycode(d, x11.XStringToKeysym(MODIFIERS[m.lower()].encode())))
        for c in codes:
            xt.XTestFakeKeyEvent(d, c, 1, 0)
        press(d, key)
        for c in reversed(codes):
            xt.XTestFakeKeyEvent(d, c, 0, 0)
        flush(d)
    elif cmd == "resize" and len(argv) == 5:
        w, hgt = int(argv[3]), int(argv[4])
        if not (50 <= w <= 4000 and 50 <= hgt <= 4000):
            sys.exit("rozmiar poza zakresem 50–4000")
        x11.XResizeWindow(d, int(argv[2], 0), w, hgt)
        flush(d, 0.5)
    elif cmd == "raise" and len(argv) == 3:
        x11.XRaiseWindow(d, int(argv[2], 0))
        flush(d, 0.5)
    elif cmd == "place" and len(argv) == 5:
        x, y = int(argv[3]), int(argv[4])
        if not (0 <= x <= 4000 and 0 <= y <= 4000):
            sys.exit("położenie poza zakresem 0–4000")
        x11.XMoveWindow(d, int(argv[2], 0), x, y)
        flush(d, 0.5)
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv)
