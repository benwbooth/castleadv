# Castle Adventure (1984) — Reverse Engineering Notes

Original by Kevin Bales (freeware). Ported to Rust from the eXoDOS release.

## Original files (`original/castadv/`)
- `CASTLE.EXE` (72960 b) — the game. **Compiled Microsoft/IBM BASIC** (runtime error
  strings "Syntax error", "RETURN without GOSUB", "Out of DATA", plus
  "Licensed Material - Program Property of IBM"). Game *logic* lives here.
- `CASTLE.RAN` (48512 b) — random-access data file: all 83 room screens + descriptions
  + exits. **Fully decoded, see below.**
- `CASTLE.FR` — French readme (text).
- `Castle.txt` — English readme. 83 rooms, 13 treasures. Two-word command parser.
- `Castle.tip.txt` — hints: documents items, monsters, verbs, and the win condition.

## CASTLE.RAN format  (decoded)
83 fixed-length records of **575 bytes** each (83 × 575 = 47725; file has 787
trailing bytes, purpose TBD — possibly high-score / padding).

Per-record layout:
| offset | size | meaning |
|--------|------|---------|
| 0      | 432  | room graphic: **24 cols × 18 rows** of CP437 bytes |
| 432    | ~120 | description text (fixed-width, space-padded) |
| ~552   | var  | exit codes: letter+room-number pairs, e.g. `N7S2E5W4` |

CP437 bytes seen: `0xB2` ▓ (wall), `0x20` space (floor), `0xCD` ═ / `0x20` gaps = doors.

Exit encoding: direction letter (`N`/`S`/`E`/`W`) followed by destination room
number (1-based), concatenated. Room 0 = Courtyard (`N2`, start room). Room 2 =
Welcome Hall (`N7S2E5W4`).

## Game mechanics (from Castle.tip.txt)
- Move with cursor keys; run into a visible item to pick it up; run into a monster
  (with weapon) to attack.
- Verbs: INVENTORY, GET, DROP, WAVE, READ, PLAY, LOOK, FIND, OPEN, SHOW, SAVE, LOAD, QUIT.
- 13 treasures: Hourglass, Jade Figurine, Diamond, Necklace, Gem, Rubys, Gold Bar,
  Goblet, Scepter, Crystal Ball, ... (see tip file).
- Tools: Helmet+Sword (combat), Cross (SHOW CROSS → vampire), Harp (PLAY HARP → fairie),
  Wand (WAVE → magician's mirror & king's passage), Lamp (dark rooms), Key (dungeon
  doors), Eyeglasses (READ book), Necklace (traps).
- Monsters: Ogres, Demons, Bat, Spiders, Snake (ram to kill, need helmet+sword).
  Vampire & Fairie block passages.
- Win: assemble key+necklace+wand+lamp → dungeon → winding passage → WAVE WAND →
  get Scepter → courtyard → wave scepter at gate to escape.

## Port status
- [x] Decode CASTLE.RAN room/exit format
- [ ] Extract all 83 rooms into a Rust data module
- [ ] Terminal renderer (raw ANSI escapes, CP437 → box-drawing/Unicode)
- [ ] Player movement + collision against wall bytes
- [ ] Two-word command parser
- [ ] Items, inventory, monsters, win condition (reconstruct from EXE + tip file)
