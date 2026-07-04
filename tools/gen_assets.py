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
        exits = re.findall(r"([NSEW])(\d+)", tail)
        desc = " ".join(re.sub(r"[NSEW]\d+", "", tail).split())
        out.append(f"ROOM {i+1} | {desc}")
        out.append("+" + "-" * W + "+")
        for r in range(H):
            row = "".join(cp[rec[r * W + c]] for c in range(W))
            out.append("|" + row + "|")
        out.append("+" + "-" * W + "+")
        out.append("EXITS " + " ".join(f"{dr}{n}" for dr, n in exits))
        out.append("")
    write("maps.txt", out)


def parse_data_rs_items():
    src = open(DATA_RS).read()
    items = []
    for m in re.finditer(
        r'item\("([^"]+)",\s*(\d+),\s*(\d+),\s*(\d+),\s*(\d+),\s*(true|false),\s*(true|false)\)', src):
        name, room, glyph, row, col, conceal, treasure = m.groups()
        items.append((name, int(room), int(glyph), int(row), int(col),
                      conceal == "true", treasure == "true"))
    mons = []
    for m in re.finditer(
        r'mon\("([^"]+)",\s*(\d+),\s*(\d+),\s*(\d+),\s*(\d+),\s*(\d+),\s*(true|false)\)', src):
        name, room, glyph, row, col, strength, blocker = m.groups()
        mons.append((name, int(room), int(glyph), int(row), int(col),
                     int(strength), blocker == "true"))
    return items, mons


def gen_items(cp):
    items, mons = parse_data_rs_items()
    out = ["# Items. Format: NAME | room | glyph | row | col | concealed | treasure",
           "# room is 1-based; glyph is a single display char; concealed/treasure = 0/1.",
           "# Concealed items are hidden on furniture until searched. Edit to mod.", ""]
    for name, room, glyph, row, col, conceal, treasure in items:
        out.append(f"{name} | {room} | {cp[glyph]} | {row} | {col} | "
                   f"{int(conceal)} | {int(treasure)}")
    write("items.txt", out)

    out = ["# Monsters. Format: NAME | room | glyph | row | col | strength | blocker",
           "# room 1-based (0 = placed dynamically). blocker=1 can't be fought",
           "# (VAMPIRE needs SHOW CROSS, FAIRY needs PLAY HARP). Edit to mod.", ""]
    for name, room, glyph, row, col, strength, blocker in mons:
        out.append(f"{name} | {room} | {cp[glyph]} | {row} | {col} | "
                   f"{strength} | {int(blocker)}")
    write("monsters.txt", out)


def write(name, lines):
    os.makedirs(ASSETS, exist_ok=True)
    path = os.path.join(ASSETS, name)
    open(path, "w", encoding="utf-8").write("\n".join(lines) + "\n")
    print(f"wrote {os.path.relpath(path)}  ({len(lines)} lines)")


if __name__ == "__main__":
    cp = cp437_table()
    gen_maps(cp)
    gen_items(cp)
