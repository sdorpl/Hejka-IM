"""Rysuje ikonę Hejka IM (granatowy kwadrat, złoty dymek z trzema kropkami) do PNG 1024×1024.
Bez bibliotek zewnętrznych; wygładzanie przez nadpróbkowanie 4×4. Użycie: python3 make_icon.py wyjście.png
Potem: cargo tauri icon wyjście.png -o app/icons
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


def color(x, y):
    """(rgb, alfa) w punkcie (x, y) w układzie 0..1."""
    if not in_rrect(x, y, 0.04, 0.04, 0.96, 0.96, 0.2):
        return None
    bubble = ((x - 0.5) / 0.36) ** 2 + ((y - 0.46) / 0.27) ** 2 <= 1 or in_tri(
        x, y, (0.30, 0.62), (0.44, 0.70), (0.24, 0.84))
    if bubble:
        for cx in (0.36, 0.5, 0.64):
            if (x - cx) ** 2 + (y - 0.46) ** 2 <= 0.045 ** 2:
                return NAVY
        return GOLD
    return NAVY


def main(out):
    ss = 4
    rows = []
    for py in range(N):
        row = bytearray([0])
        for px in range(N):
            acc = [0, 0, 0, 0]
            for sy in range(ss):
                for sx in range(ss):
                    c = color((px + (sx + 0.5) / ss) / N, (py + (sy + 0.5) / ss) / N)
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

    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", N, N, 8, 6, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(b"".join(rows), 9)) + chunk(b"IEND", b"")
    with open(out, "wb") as f:
        f.write(png)


if __name__ == "__main__":
    main(sys.argv[1])
