"""Rysuje ikonę Hejka IM (granatowy kwadrat, złoty dymek z napisem „H!” i trzema kropkami – „H!…”,
skrót nazwy programu) do PNG 1024×1024.
Bez bibliotek zewnętrznych; wygładzanie przez nadpróbkowanie 4×4. Użycie: python3 make_icon.py wyjście.png
Potem: cargo tauri icon wyjście.png -o app/icons
Mała ikona powiadomień Androida (biały dymek bez tła, kropki wycięte – system maluje ją jednym kolorem):
python3 make_icon.py --status app/icons/android  →  drawable-*/ic_stat_hejka.png (24–96 px).
Ikona adaptacyjna Androida (maskowalna: tło – pełny granat, pierwszy plan – sam dymek w bezpiecznym kole
66/108 dp, warstwa jednobarwna do ikon motywowych Androida 13+; starsze systemy – kwadrat i koło):
python3 make_icon.py --android app/icons/android
"""
import struct, sys, zlib

N = 1024
NAVY = (0x25, 0x2B, 0x40)
GOLD = (0xFF, 0xC8, 0x00)


def in_rrect(x, y, x0, y0, x1, y1, r):
    cx = min(max(x, x0 + r), x1 - r)
    cy = min(max(y, y0 + r), y1 - r)
    return (x - cx) ** 2 + (y - cy) ** 2 <= r * r and x0 <= x <= x1 and y0 <= y <= y1


def in_tri(x, y, a, b, c):
    def s(p, q, r):
        return (p[0] - r[0]) * (q[1] - r[1]) - (q[0] - r[0]) * (p[1] - r[1])
    d1, d2, d3 = s((x, y), a, b), s((x, y), b, c), s((x, y), c, a)
    neg = d1 < 0 or d2 < 0 or d3 < 0
    pos = d1 > 0 or d2 > 0 or d3 > 0
    return not (neg and pos)


def ink(x, y):
    """Napis „H!” (pochylony jak pismo) i trzy kropki w dymku – współrzędne ikony (dymek: środek
    (0,5; 0,46), półosie 0,36 × 0,27)."""
    top, bottom = 0.355, 0.565
    # Pochylenie: im wyżej, tym bardziej w prawo.
    xs = x - 0.16 * (0.46 - y)
    if top <= y <= bottom:
        stroke = 0.046
        # „H”: dwie belki i poprzeczka.
        if 0.235 <= xs <= 0.235 + stroke or 0.365 <= xs <= 0.365 + stroke:
            return True
        if 0.235 <= xs <= 0.365 + stroke and 0.438 <= y <= 0.482:
            return True
        # „!”: belka zwężająca się ku dołowi i kropka.
        if y <= 0.505:
            half = 0.026 - 0.012 * (y - top) / (0.505 - top)
            if abs(xs - 0.47) <= half:
                return True
    if (xs - 0.47) ** 2 + (y - 0.548) ** 2 <= 0.021 ** 2:
        return True
    # Trzy kropki („…”) na linii napisu.
    for cx in (0.565, 0.65, 0.735):
        if (x - cx) ** 2 + (y - 0.535) ** 2 <= 0.03 ** 2:
            return True
    return False


def color(x, y):
    """(rgb, alfa) w punkcie (x, y) w układzie 0..1."""
    if not in_rrect(x, y, 0.04, 0.04, 0.96, 0.96, 0.2):
        return None
    bubble = ((x - 0.5) / 0.36) ** 2 + ((y - 0.46) / 0.27) ** 2 <= 1 or in_tri(
        x, y, (0.30, 0.62), (0.44, 0.70), (0.24, 0.84))
    if bubble:
        return NAVY if ink(x, y) else GOLD
    return NAVY


# Dymek na ikonie adaptacyjnej: skala i przesunięcie, żeby cały (z ogonkiem) mieścił się w kole o średnicy
# 66/108 płótna – tyle zostaje po każdym kształcie maski (koło, „squircle”, łza).
FG_SCALE = 0.66
FG_SHIFT = (0.0, -0.02)


def bubble_color(x, y):
    """Sam złoty dymek z granatowymi kropkami (współrzędne ikony), bez tła."""
    bubble = ((x - 0.5) / 0.36) ** 2 + ((y - 0.46) / 0.27) ** 2 <= 1 or in_tri(
        x, y, (0.30, 0.62), (0.44, 0.70), (0.24, 0.84))
    if not bubble:
        return None
    return NAVY if ink(x, y) else GOLD


def to_icon(x, y):
    """Punkt płótna 108 dp → punkt ikony (dymek pomniejszony do bezpiecznej strefy)."""
    return (0.5 + (x - 0.5) / FG_SCALE - FG_SHIFT[0], 0.5 + (y - 0.5) / FG_SCALE - FG_SHIFT[1])


def fg_color(x, y):
    return bubble_color(*to_icon(x, y))


def mono_color(x, y):
    """Warstwa jednobarwna: biały dymek z wyciętymi kropkami (system barwi ją kolorem motywu)."""
    c = bubble_color(*to_icon(x, y))
    return (255, 255, 255) if c == GOLD else None


def round_color(x, y):
    """Starsze Androidy (ikona okrągła): granatowe koło z dymkiem jak na ikonie adaptacyjnej."""
    if (x - 0.5) ** 2 + (y - 0.5) ** 2 > 0.46 ** 2:
        return None
    return fg_color(x, y) or NAVY


def status_color(x, y):
    """Sylwetka dymku (biała) z wyciętymi kropkami, z marginesem; tło przezroczyste."""
    x, y = 0.08 + x * 0.84, 0.1 + y * 0.84
    bubble = ((x - 0.5) / 0.4) ** 2 + ((y - 0.44) / 0.3) ** 2 <= 1 or in_tri(
        x, y, (0.28, 0.62), (0.44, 0.70), (0.20, 0.88))
    if not bubble:
        return None
    # Napis i kropki wycięte (współrzędne tego dymku → dymku ikony).
    if ink(0.5 + (x - 0.5) * 0.36 / 0.4, 0.46 + (y - 0.44) * 0.27 / 0.3):
        return None
    return (255, 255, 255)


def main(out, size=N, paint=color):
    ss = 4
    rows = []
    for py in range(size):
        row = bytearray([0])
        for px in range(size):
            acc = [0, 0, 0, 0]
            for sy in range(ss):
                for sx in range(ss):
                    c = paint((px + (sx + 0.5) / ss) / size, (py + (sy + 0.5) / ss) / size)
                    if c:
                        acc[0] += c[0]; acc[1] += c[1]; acc[2] += c[2]; acc[3] += 1
            n = acc[3]
            if n:
                row += bytes((acc[0] // n, acc[1] // n, acc[2] // n, 255 * n // (ss * ss)))
            else:
                row += b"\0\0\0\0"
        rows.append(bytes(row))

    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)

    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(b"".join(rows), 9)) + chunk(b"IEND", b"")
    with open(out, "wb") as f:
        f.write(png)


if __name__ == "__main__":
    if sys.argv[1] == "--status":
        import os
        for dpi, size in (("mdpi", 24), ("hdpi", 36), ("xhdpi", 48), ("xxhdpi", 72), ("xxxhdpi", 96)):
            d = os.path.join(sys.argv[2], f"drawable-{dpi}")
            os.makedirs(d, exist_ok=True)
            main(os.path.join(d, "ic_stat_hejka.png"), size, status_color)
    elif sys.argv[1] == "--android":
        import os
        out = sys.argv[2]
        for dpi, legacy, adaptive in (("mdpi", 48, 108), ("hdpi", 72, 162), ("xhdpi", 96, 216),
                                      ("xxhdpi", 144, 324), ("xxxhdpi", 192, 432)):
            d = os.path.join(out, f"mipmap-{dpi}")
            os.makedirs(d, exist_ok=True)
            main(os.path.join(d, "ic_launcher_foreground.png"), adaptive, fg_color)
            main(os.path.join(d, "ic_launcher_monochrome.png"), adaptive, mono_color)
            main(os.path.join(d, "ic_launcher.png"), legacy, color)
            main(os.path.join(d, "ic_launcher_round.png"), legacy, round_color)
        os.makedirs(os.path.join(out, "mipmap-anydpi-v26"), exist_ok=True)
        with open(os.path.join(out, "mipmap-anydpi-v26", "ic_launcher.xml"), "w") as f:
            f.write("""<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
  <background android:drawable="@color/ic_launcher_background"/>
  <foreground android:drawable="@mipmap/ic_launcher_foreground"/>
  <monochrome android:drawable="@mipmap/ic_launcher_monochrome"/>
</adaptive-icon>
""")
        with open(os.path.join(out, "mipmap-anydpi-v26", "ic_launcher_round.xml"), "w") as f:
            f.write(open(os.path.join(out, "mipmap-anydpi-v26", "ic_launcher.xml")).read())
        os.makedirs(os.path.join(out, "values"), exist_ok=True)
        with open(os.path.join(out, "values", "ic_launcher_background.xml"), "w") as f:
            f.write("""<?xml version="1.0" encoding="utf-8"?>
<resources>
  <color name="ic_launcher_background">#%02X%02X%02X</color>
</resources>
""" % NAVY)
    else:
        main(sys.argv[1])
