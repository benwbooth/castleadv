#!/usr/bin/env python3
"""Convert an int10h 'Bm' Windows bitmap font (.FON) into a flat glyph .bin.

Reads the embedded FNT resource from the .FON (NE executable), extracts all 256
CP437 glyphs, and writes a simple row-major bitmap: for each char 0..255, `H`
rows of `ceil(W/8)` bytes (MSB = leftmost pixel). The header (W, H) is the first
two bytes so the renderer knows the cell size.

Usage: python3 tools/gen_font.py <font.FON> <out.bin>
Default font: Bm437_IBM_VGA_8x16-2x (16x16) — the DOS VGA text font (matches the game screenshot).
"""
import sys
import struct
import math


def load_fnt(path):
    d = open(path, "rb").read()
    ne = struct.unpack_from("<H", d, 0x3C)[0]
    assert d[ne:ne + 2] == b"NE", "not an NE .FON"
    rsc = ne + struct.unpack_from("<H", d, ne + 0x24)[0]
    shift = struct.unpack_from("<H", d, rsc)[0]
    p = rsc + 2
    fnt = None
    while True:
        tid = struct.unpack_from("<H", d, p)[0]
        if tid == 0:
            break
        cnt = struct.unpack_from("<H", d, p + 2)[0]
        p += 8
        for _ in range(cnt):
            if tid == 0x8008 and fnt is None:  # RT_FONT
                fnt = struct.unpack_from("<H", d, p)[0] << shift
            p += 12
    return d, fnt


def main():
    src = sys.argv[1] if len(sys.argv) > 1 else \
        "Bm437_IBM_VGA_8x16-2x.FON"
    out = sys.argv[2] if len(sys.argv) > 2 else "assets/font.bin"
    d, fnt = load_fnt(src)

    pw = struct.unpack_from("<H", d, fnt + 0x56)[0]
    ph = struct.unpack_from("<H", d, fnt + 0x58)[0]
    first, last = d[fnt + 0x5F], d[fnt + 0x60]
    ct = fnt + 0x76  # FNT v2 char table: (width:WORD, offset:WORD) per char
    bytes_per_row = math.ceil(pw / 8)

    blob = bytes([pw, ph])  # 2-byte header
    for ch in range(256):
        if first <= ch <= last:
            w, off = struct.unpack_from("<HH", d, ct + (ch - first) * 4)
            go = fnt + off
            for row in range(ph):
                for bc in range(bytes_per_row):
                    # FNT is column-major (byte-columns of ph bytes each).
                    b = d[go + bc * ph + row] if (bc * 8) < w else 0
                    blob += bytes([b])
        else:
            blob += bytes(ph * bytes_per_row)

    open(out, "wb").write(blob)
    print(f"{src} -> {out}: {pw}x{ph}, {len(blob)} bytes "
          f"(2 header + 256*{ph}*{bytes_per_row})")


if __name__ == "__main__":
    main()
