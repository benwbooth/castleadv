#!/usr/bin/env python3
"""Export all 83 castle rooms to a human-readable, moddable text file.

Reads CASTLE.RAN (the authentic room database) plus the item/monster tables
from src/data.rs, and writes docs/maps.txt: each room's 24x18 map (Unicode
CP437), its description, exits, and any items/monsters, followed by a full
room-connectivity adjacency list.
"""
import os
import re

HERE = os.path.dirname(__file__)
RAN = os.path.join(HERE, "..", "original", "castadv", "CASTLE.RAN")
DATA_RS = os.path.join(HERE, "..", "src", "data.rs")
OUT = os.path.join(HERE, "..", "docs", "maps.txt")

REC, W, H, G = 575, 24, 18, 432
# CP437 -> Unicode for the glyphs that appear in room maps.
CP = {0xB2: "▓", 0x20: " ", 0xCD: "═", 0xBA: "║", 0xC9: "╔", 0xBB: "╗",
      0xC8: "╚", 0xBC: "╝", 0xB0: "░", 0xB1: "▒", 0xDB: "█", 0xB3: "│",
      0xC4: "─", 0xDA: "┌", 0xBF: "┐", 0xC0: "└", 0xD9: "┘", 0xC3: "├"}


def glyph(b):
    return CP.get(b, chr(b) if 32 <= b < 127 else "·")


def parse_rooms():
    d = open(RAN, "rb").read()
    rooms = []
    for i in range(83):
        rec = d[i * REC:(i + 1) * REC]
        grid = rec[:G]
        tail = rec[G:].decode("cp437")
        exits = re.findall(r"([NSEW])(\d+)", tail)
        desc = " ".join(re.sub(r"[NSEW]\d+", "", tail).split())
        rooms.append((grid, desc, exits))
    return rooms


def parse_data_rs():
    """Pull item/monster (name, room) pairs from src/data.rs."""
    src = open(DATA_RS).read()
    items, monsters = {}, {}
    for m in re.finditer(r'item\("([^"]+)",\s*(\d+),.*?(true|false),\s*(true|false)\)', src):
        name, room, conceal, treasure = m.groups()
        items.setdefault(int(room), []).append(
            f"{name}{' (treasure)' if treasure=='true' else ''}"
            f"{' [hidden]' if conceal=='true' else ''}")
    for m in re.finditer(r'mon\("([^"]+)",\s*(\d+),.*?(\d+),\s*(true|false)\)', src):
        name, room, strength, blocker = m.groups()
        if int(room):
            monsters.setdefault(int(room), []).append(
                f"{name} (str {strength}{', blocker' if blocker=='true' else ''})")
    return items, monsters


DIRNAME = {"N": "north", "S": "south", "E": "east", "W": "west"}


def main():
    rooms = parse_rooms()
    items, monsters = parse_data_rs()
    lines = []
    lines.append("CASTLE ADVENTURE — ROOM MAPS")
    lines.append("=" * 48)
    lines.append("83 rooms, each a 24x18 grid. ▓ = wall, ═/gap = door/opening.")
    lines.append("Rooms are 1-based (as the game numbers them). Source: CASTLE.RAN.")
    lines.append("")

    for i, (grid, desc, exits) in enumerate(rooms):
        num = i + 1
        lines.append("-" * 48)
        lines.append(f"ROOM {num}")
        lines.append(desc)
        lines.append("+" + "-" * W + "+")
        for r in range(H):
            row = "".join(glyph(grid[r * W + c]) for c in range(W))
            lines.append("|" + row + "|")
        lines.append("+" + "-" * W + "+")
        ex = ", ".join(f"{DIRNAME[d]}->room {int(n)}" for d, n in exits) or "(none)"
        lines.append(f"exits: {ex}")
        if num in items:
            lines.append("items: " + ", ".join(items[num]))
        if num in monsters:
            lines.append("monsters: " + ", ".join(monsters[num]))
        lines.append("")

    # Connectivity adjacency list.
    lines.append("=" * 48)
    lines.append("ROOM CONNECTIVITY (adjacency list)")
    lines.append("=" * 48)
    for i, (_, _, exits) in enumerate(rooms):
        ex = "  ".join(f"{d}:{int(n)}" for d, n in exits) or "(no exits)"
        lines.append(f"room {i+1:2}: {ex}")

    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    open(OUT, "w").write("\n".join(lines) + "\n")
    print(f"wrote {OUT}  ({len(rooms)} rooms, {sum(len(v) for v in items.values())} items, "
          f"{sum(len(v) for v in monsters.values())} monsters)")


if __name__ == "__main__":
    main()
