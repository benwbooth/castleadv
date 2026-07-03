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

## CASTLE.EXE contents (compiled BASIC — DATA kept as readable ASCII)
The compiler stored `DATA` statements verbatim. Everything below is extracted
byte-accurately (see `docs/strings.txt` for the full string catalog).

### Item / monster DATA table (~0x11021)
Format (comma-separated ASCII):
- **Item:** `<room>,"<NAME>",<glyph>,<row>,<col>`
  - `room > 100` ⇒ *concealed on furniture*; real room = `room - 100`, and the two
    trailing numbers are furniture draw-chars, **not** a position.
  - `glyph` / draw chars are CP437 codes. `row` 0-17, `col` 0-23 (a couple are
    1-based / on a border; place onto nearest floor when porting).
- **Monster:** `<room>,"<NAME>",<glyph>,<row>,<col>,<strength>`

Items (21): LAMP r17, HARP r65, MAGIC WAND r24, SWORD r12, CRYSTAL BALL r66
(reveal via LOOK MIRROR), HELMET r22, HOLY CROSS r37, DIAMOND r57 (behind fairy),
SILVER BARS r26, RUBYS r60, JADE FIGURINE r29 (behind vampire), SCEPTER r83,
HOURGLASS r20, GOLDBAR r74 (maze), FANCY GOBLET r8, CROWN r14 (throne).
Concealed-on-furniture: NECKLACE r19 (king statue), BOOK r58 (library shelves),
KEY r56 (study desk), EYE GLASSES r40 (yellow room), WINE FLASK r10 (chef desk),
LARGE GEM r18 (garden fountain).

Monsters (10): UGLY OGRE r4 & r21 (str80), ANGRY DEMON r14 & r24 (str120),
BIG SPIDER r73 (str80), SMALL SPIDER r70 (str40), BAT r68 (str10), SNAKE r17
(str60), VAMPIRE r28 (str1, blocks passage — SHOW CROSS), FAIRY r0/dynamic (str1,
blocks passage — PLAY HARP). All rooms cross-checked against descriptions ✔.

### Verbs (parser vocabulary, ~0x0ef00)
QUIT, LOOK, SEARCH, EXAMINE, DROP, THROW, FILL, TAKE/GET, WEAR, PLAY, WAVE, RUB,
CLEAN, OPEN, UNLOCK, CLOSE, LOCK, DRINK, READ, JUMP, SLEEP, POUR, CLIMB, KILL,
SHOW, SAVE, LOAD, INVENTORY, FIND, PET. Nouns include furniture: TABLE, DESK,
BEDS, SHELF/SHELVES, THRONE, FOUNTAIN, STATUE, BARREL(S), CHAIN(S), WALL, ROOF,
FLOOR, CEILING, ARCHWAY(S), GARDEN, STAIRS, BALCONY, GATE, DOOR, MIRROR, BOOK, etc.

### Scoring / win
Perfect score 1550; high score persisted in CASTLE.RAN trailing record ("750").
Win: read book (needs EYE GLASSES) → "Wave Scepter"; assemble KEY+NECKLACE+WAND+
LAMP → dungeon → winding passage, WAVE WAND reveals secret passage → get SCEPTER →
courtyard, WAVE SCEPTER at gate → escape. Traps (drown) unless NECKLACE worn.
Music: intro + harp tune stored as BASIC PLAY strings (~0x0fd05, 0x10620).

## Port status
- [x] Decode CASTLE.RAN room/exit format
- [ ] Extract all 83 rooms into a Rust data module
- [ ] Terminal renderer (raw ANSI escapes, CP437 → box-drawing/Unicode)
- [ ] Player movement + collision against wall bytes
- [ ] Two-word command parser
- [ ] Items, inventory, monsters, win condition (reconstruct from EXE + tip file)
