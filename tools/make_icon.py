#!/usr/bin/env python3
"""Genere icons/icon.ico (PNG 256x256 embarque dans un conteneur ICO).

Pas de dependance externe : zlib + struct suffisent.
Motif : hexagone orange FICSIT avec un eclaire sombre.
"""
import struct
import zlib

SIZE = 256
SS = 4  # supersampling
ORANGE = (242, 140, 28)
DARK = (19, 21, 25)

HEXAGON = [(0.25, 0.0), (0.75, 0.0), (1.0, 0.5),
           (0.75, 1.0), (0.25, 1.0), (0.0, 0.5)]

# viewBox 24x24 -> normalise
BOLT = [(13, 2), (4, 14), (10, 14), (9, 22), (18, 10), (12, 10), (13, 2)]
BOLT = [(x / 24.0, y / 24.0) for x, y in BOLT]

# marge pour que l'eclair ne touche pas les bords
MARGIN = 0.16
SCALE = 1.0 - 2 * MARGIN


def scaled(poly):
    return [((x * SCALE + MARGIN), (y * SCALE + MARGIN)) for x, y in poly]


HEXAGON = scaled(HEXAGON)
BOLT = scaled(BOLT)


def inside(poly, px, py):
    """Ray casting."""
    inside_ = False
    j = len(poly) - 1
    for i in range(len(poly)):
        xi, yi = poly[i]
        xj, yj = poly[j]
        if (yi > py) != (yj > py):
            x_int = (xj - xi) * (py - yi) / (yj - yi) + xi
            if px < x_int:
                inside_ = not inside_
        j = i
    return inside_


def coverage(poly, x, y):
    hits = 0
    for sy in range(SS):
        for sx in range(SS):
            px = (x + (sx + 0.5) / SS) / SIZE
            py = (y + (sy + 0.5) / SS) / SIZE
            if inside(poly, px, py):
                hits += 1
    return hits / (SS * SS)


def build_png():
    raw = bytearray()
    for y in range(SIZE):
        raw.append(0)  # filtre None
        for x in range(SIZE):
            a_hex = coverage(HEXAGON, x, y)
            a_bolt = coverage(BOLT, x, y) * a_hex
            # melange : hexagone orange, puis eclair sombre par-dessus
            r = ORANGE[0] * (1 - a_bolt) + DARK[0] * a_bolt
            g = ORANGE[1] * (1 - a_bolt) + DARK[1] * a_bolt
            b = ORANGE[2] * (1 - a_bolt) + DARK[2] * a_bolt
            raw.extend((int(r), int(g), int(b), int(a_hex * 255)))

    def chunk(tag, data):
        c = tag + data
        return struct.pack(">I", len(data)) + c + struct.pack(
            ">I", zlib.crc32(c) & 0xFFFFFFFF)

    ihdr = struct.pack(">IIBBBBB", SIZE, SIZE, 8, 6, 0, 0, 0)
    png = (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr)
           + chunk(b"IDAT", zlib.compress(bytes(raw), 9)) + chunk(b"IEND", b""))
    return png


def main():
    png = build_png()
    # ICO : entree unique, PNG embarque (largeur/hauteur 0 = 256)
    header = struct.pack("<HHH", 0, 1, 1)
    entry = struct.pack("<BBBBHHII", 0, 0, 0, 0, 1, 32, len(png), 22)
    with open("icons/icon.ico", "wb") as f:
        f.write(header + entry + png)
    with open("icons/icon.png", "wb") as f:
        f.write(png)
    print("icons/icon.ico", len(header + entry + png), "octets")


if __name__ == "__main__":
    main()
