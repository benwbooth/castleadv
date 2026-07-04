# Modding Castle Adventure

The game loads all its content from plain-text files in `assets/`. Edit them and
re-run — **no rebuild needed** (the game reads the external files at startup,
falling back to a built-in copy only if a file is missing). Point the game at a
different data folder with the `CASTLE_DATA` environment variable.

These files are generated from the original game by `tools/gen_assets.py`; run it
to regenerate them from scratch.

## `assets/maps.txt` — the 83 rooms
Each room is a description, a bordered 24×18 grid, and its exits:

```
ROOM 1 | You are in the Castle Courtyard. ...
+------------------------+
|▓▓▓▓▓▓▓▓▓▓    ▓▓▓▓▓▓▓▓▓▓|
|▓                      ▓|
... 18 rows total ...
|▓▓▓▓▓▓▓▓▓▓════▓▓▓▓▓▓▓▓▓▓|
+------------------------+
EXITS N2
```

- `▓` is a wall (blocks movement); everything else is walkable floor/scenery.
- Rooms are numbered 1..83. `EXITS` lists `N`/`S`/`E`/`W` + the destination room
  (e.g. `N7 S2 E5 W4`). Omit a direction for no exit.
- Keep each map row 24 chars wide between the `|` borders (short rows are padded).

## `assets/items.txt` — objects
```
# NAME | room | glyph | row | col | concealed | treasure
LAMP | 17 | ♠ | 14 | 19 | 0 | 0
NECKLACE | 19 | § | 0 | 0 | 1 | 1
```
- `room` 1-based; `glyph` the display char; `row,col` its spot in the room.
- `concealed=1` → hidden on furniture until the player `SEARCH`es/`LOOK`s.
- `treasure=1` → counts toward the score (points auto-balance so a full clear = 1550).

## `assets/monsters.txt` — creatures
```
# NAME | room | glyph | row | col | strength | blocker
UGLY OGRE | 4 | ☺ | 9 | 13 | 80 | 0
VAMPIRE | 28 | ♣ | 10 | 24 | 1 | 1
FAIRY | 0 | ≈ | 0 | 0 | 1 | 1
```
- `strength` = hit points / kill value. `blocker=1` can't be fought with the sword
  (VAMPIRE needs `SHOW CROSS`, FAIRY needs `PLAY HARP`).
- `room 0` = placed dynamically (the FAIRY is put on the DIAMOND to guard it).

## Human-readable reference
`docs/maps.txt` (from `tools/export_maps.py`) is a richer read-only dump: every
room with its items, monsters, and a full room-connectivity adjacency list.
