#!/usr/bin/env python3
"""Zrzut okien z Acrylic (site-shots.ps1, tło `jasne`) bez jasnego pasa wokół okien.

Windows 10 maluje Acrylic także na niewidocznym brzegu okna do zmiany rozmiaru (7 px). Okna są wycinane wzdłuż ramki
i układane na tym samym gradiencie; ich zawartość się nie zmienia.

Użycie: site-acrylic.py zrzut.png wynik.png X,Y L,T,R,B [L,T,R,B…]
  X,Y – położenie zrzutu na ekranie 1920×1080, L,T,R,B – ramki okien na zrzucie (R i B poza oknem).
"""
import sys
from math import cos, radians, sin

from PIL import Image, ImageDraw, ImageFilter

A, B, W, H, KAT = (70, 130, 220), (240, 150, 110), 1920, 1080, radians(35)  # jak w Start-Backdrop


def tlo(size, x0, y0):
    dl = W * cos(KAT) + H * sin(KAT)
    img = Image.new("RGB", size)
    px = img.load()
    for y in range(size[1]):
        for x in range(size[0]):
            t = ((x + x0 - W / 2) * cos(KAT) + (y + y0 - H / 2) * sin(KAT)) / dl + 0.5
            px[x, y] = tuple(round(a + (b - a) * t) for a, b in zip(A, B))
    return img


def main():
    src, dst, pos, *okna = sys.argv[1:]
    if not okna:
        sys.exit(__doc__)
    img = Image.open(src).convert("RGB")
    out = tlo(img.size, *map(int, pos.split(",")))
    w, h = img.size
    rogi = [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)]
    print("różnica tła w rogach:", max(abs(a - b) for r in rogi for a, b in zip(img.getpixel(r), out.getpixel(r))))
    okna = [tuple(map(int, o.split(","))) for o in okna]
    cien = Image.new("L", img.size)
    for l, t, r, b in okna:
        ImageDraw.Draw(cien).rectangle((l, t + 4, r - 1, b + 3), fill=95)
    out.paste((0, 0, 0), (0, 0), cien.filter(ImageFilter.GaussianBlur(9)))
    for o in okna:
        out.paste(img.crop(o), o[:2])
    out.save(dst)


main()
