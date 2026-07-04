#!/usr/bin/env python3
"""Generate the game's editable data files from the original binary + curation.

Outputs (checked in, loaded by the game at runtime — the game no longer reads
CASTLE.RAN/EXE directly):
  assets/maps.txt      — 83 rooms: description, 24x18 map, exits
  assets/items.txt     — item table
  assets/monsters.txt  — monster table

Rooms come from CASTLE.RAN; item/monster tables come from src/data.rs (which
holds the values decoded from CASTLE.EXE + treasure/blocker curation). Run this
once to (re)generate the assets; after that, edit the .txt files to mod the game.
"""
import os
import re

HERE = os.path.dirname(__file__)
RAN = os.path.join(HERE, "..", "original", "castadv", "CASTLE.RAN")
DATA_RS = os.path.join(HERE, "..", "src", "data.rs")
ASSETS = os.path.join(HERE, "..", "assets")
CP437_FILE = os.path.join(HERE, "cp437_table.txt")

REC, W, H, G = 575, 24, 18, 432


def cp437_table():
    # Full CP437->Unicode, mirrored from src/cp437.rs (generated alongside).
    return list(open(CP437_FILE, encoding="utf-8").read())


def gen_maps(cp):
    d = open(RAN, "rb").read()
    out = ["# Castle Adventure — room maps. 1-based. Edit to mod. ▓ = wall.",
           "# Format per room: 'ROOM n | description', a bordered 24x18 map,",
           "# then 'EXITS' with N/S/E/W destinations. Regenerate: tools/gen_assets.py",
           ""]
    for i in range(83):
        rec = d[i * REC:(i + 1) * REC]
        tail = rec[G:].decode("cp437")
        # Exits include U/D staircases (e.g. "U23" = up-stairs to room 23).
        exits = re.findall(r"([NSEWUD])(\d+)", tail)
        desc = " ".join(re.sub(r"[NSEWUD]\d+", "", tail).split())
        out.append(f"ROOM {i+1} | {desc}")
        out.append("+" + "-" * W + "+")
        for r in range(H):
            row = "".join(cp[rec[r * W + c]] for c in range(W))
            out.append("|" + row + "|")
        out.append("+" + "-" * W + "+")
        out.append("EXITS " + " ".join(f"{dr}{n}" for dr, n in exits))
        out.append("")
    write("maps.txt", out)


def _rows(path):
    """Yield the `|`-delimited fields of each non-comment line."""
    for line in open(path, encoding="utf-8"):
        s = line.strip()
        if not s or s.startswith("#"):
            continue
        yield [c.strip() for c in s.split("|")]


def parse_existing():
    """Read the base columns from the current assets (items keep glyph as-is)."""
    items = []
    for f in _rows(os.path.join(ASSETS, "items.txt")):
        # NAME | room | glyph | row | col | concealed | treasure [| points]
        items.append((f[0], int(f[1]), f[2], int(f[3]), int(f[4]),
                      f[5] != "0", f[6] != "0"))
    mons = []
    for f in _rows(os.path.join(ASSETS, "monsters.txt")):
        mons.append((f[0], int(f[1]), f[2], int(f[3]), int(f[4]), int(f[5]), f[6] != "0"))
    return items, mons


# Score value per item, fully decoded from the endgame scoring loops in
# CASTLE.EXE (object index = DATA order; base score 100; full clear = 1550):
#   +100 : objects 1-8   (loop @0x93d9, const 0x1048=100.0)  = 800
#   +50  : objects 13-22 (loop @0x91b8, const 0x14f8=50.0)   = 500  (the treasures)
#   +50  : objects 2,3,12 "power items" HARP/NECKLACE/HOLY CROSS, as arr[0xc26]
#          slots 2/3/12 checked @0x9214/0x9270/0x92cc          = 150
# So HARP/NECKLACE get 100+50=150; HOLY CROSS gets 50; CRYSTAL BALL/HELMET/WINE
# FLASK are in no loop and score 0. See REVERSE.md.
POINTS = {
    "LAMP": 100, "HARP": 150, "NECKLACE": 150, "BOOK": 100,
    "MAGIC WAND": 100, "SWORD": 100, "KEY": 100, "EYE GLASSES": 100,
    "CRYSTAL BALL": 0, "HELMET": 0, "WINE FLASK": 0, "HOLY CROSS": 50,
    "DIAMOND": 50, "SILVER BARS": 50, "RUBYS": 50, "JADE FIGURINE": 50,
    "SCEPTER": 50, "HOURGLASS": 50, "LARGE GEM": 50, "GOLDBAR": 50,
    "FANCY GOBLET": 50, "CROWN": 50,
}


def gen_items():
    items, _ = parse_existing()
    out = ["# Items. Format: NAME | room | glyph | row | col | concealed | treasure | points",
           "# room 1-based; glyph a single display char; concealed/treasure = 0/1.",
           "# points = score value when collected (base score 100; full clear = 1550).",
           "# Concealed items are hidden on furniture until searched. Edit to mod.", ""]
    total = 0
    for name, room, glyph, row, col, conceal, treasure in items:
        pts = POINTS.get(name, 0)
        total += pts
        out.append(f"{name} | {room} | {glyph} | {row} | {col} | "
                   f"{int(conceal)} | {int(treasure)} | {pts}")
    assert 100 + total == 1550, f"points sum to {100+total}, expected 1550"
    write("items.txt", out)
    # monsters.txt needs no per-run changes (kills award no score); left as-is.


def write(name, lines):
    os.makedirs(ASSETS, exist_ok=True)
    path = os.path.join(ASSETS, name)
    open(path, "w", encoding="utf-8").write("\n".join(lines) + "\n")
    print(f"wrote {os.path.relpath(path)}  ({len(lines)} lines)")


if __name__ == "__main__":
    cp = cp437_table()
    gen_maps(cp)
    gen_items()
