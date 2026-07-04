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

## Disassembly (Ph3) — compiled BASIC internals
Full 16-bit disassembly toolchain in `tools/` (capstone-backed decode; all
analysis/annotation is ours). Key structural findings:

- **MZ image**: header 0x2c00 (704 para, 2726 relocs). Load module 0x2c00..0x11c56.
  Entry CS:IP 0000:001a → file 0x2c1a.
- **BASIC runtime** lives in far segment **0x7d6**; every `lcall 0x7d6:xxxx` is a
  library routine. Program startup = `lcall 0xe78:0` at entry.
- **DGROUP file base B = 0xdd00** (file offset of DS:0000). Established by aligning
  inline string descriptors with their text.
- **String constants**: stored as `[len:u16][ptr:u16][text]`; `ptr = (D+4)-B`
  points to the text right after the 4-byte descriptor. Code prints a string by
  loading the *descriptor's* DS offset into bx/ax/dx before a runtime call
  (`mov bx,0x14fc` → "You struck"). 424 descriptors mapped by `tools/strdb.py`.
- Strings/DATA are **not** referenced by direct text-offset immediates (so naive
  xref of a text offset finds nothing — must xref the descriptor offset). See
  dead_ends.md.

### Combat routine @ 0x4d80 (`combat_hit`)
- `0x4dd5` `lcall 0x7d6:0x26aa` then `jae` → decides **struck** (0x4ddf) vs
  **killed** (0x4e14). Compares a per-monster counter/strength against a value.
- Struck → "You struck the <name>!"; Killed → "You Killed the <name>!" + "Dead",
  then updates in-memory arrays at DS:0xe1a / DS:0xeee (stride-4 monster records).
- Exact damage math is a runtime-computed value → best pinned with the scriptable
  emulator (Ph5.5) or by identifying runtime routine 0x26aa's semantics.

### BASIC runtime routines — IDENTIFIED (far seg 0x7d6)
Confirmed by disassembling each body (files under 0xa960 = 0x7d6:0):
| off | file | routine |
|-----|------|---------|
| 0x2809 | 0xd169 | **RND** — 32-bit LCG, `seed*mult+inc`, seed @DS:0xc8 |
| 0x26aa | 0xd00a | **test float** zero/sign → ZF/CF (used for bool flags) |
| 0x1767 | 0xc0c7 | **float multiply** FAC *= var |
| 0x189f | 0xc1ff | **store FAC** → var[di] |
| 0x19ce | 0xc32e | **float compare** → flags |
| 0x273e | 0xd09e | **float↔int convert** (CINT/round) |
| 0x227f | 0xcbdf | **array element address** |
| 0xf62  | 0xb8c2 | **print** string desc[bx] at screen pos dx |
| 0xf98  | 0xb8f8 | **string concat** |

**FAC (floating accumulator) = DS:0xaa** (hardcoded in load/store routines).
MS Binary Format single precision (4 bytes, implicit-bit mantissa, exp @ byte 3).

### Combat @ 0x4c83 — control flow (decoded)
1. Monster strikes player first: `test si=DS:0xc4e (helmet)` → if helmet set,
   "The Helmet helped." (blocks); else "<Monster> Struck you!" / "has Killed you!".
2. `test DS:0xc3e (weapon)` → if not set: "You have no Weapon!" end turn.
3. Damage calc @0x4cf0: `RND` → var DS:0x1048; `CINT`, constant 170 (0xaa);
   float compare (0x19ce) drives a branch; then compare monster HP (0x26aa) →
   **struck** (0x4ddf, "You struck the X!") or **killed** (0x4e14, "You Killed
   the X!" + "Dead", updates monster arrays @DS:0xe1a/0xeee).
- TODO: trace exact arithmetic (RND*170 → damage vs monster HP) — the FAC
  dataflow across ~5 float routines. Ingredients known; constants pending.

### Scoring / endgame @ 0x9303 (decoded)
- Win → prints "You've Escaped the Castle!", then two loops list collected
  **treasures** (0x933d) and killed **monsters** (0x9447) by iterating object
  arrays (collected-flags DS:0xeee, names DS:0xea2), then **show_score** (0x94c4).
- **Score var = DS:0xfda** (single float). **Perfect = 1550.0** (DS:0x26ea, verified).
  score==1550 → "PERFECT!"; score<1550 → "(1550 is perfect)".
- Victory jingles are BASIC PLAY strings @DS:0x2690 / 0x26be.

### Parser & movement @ 0x38c4 (decoded)
Input handler reads a key/line into DS:0xfba (key) / DS:0xf96 (typed word).
**Movement = 8-directional** via INKEY$ extended scancode letters, each setting
row-delta DS:0xfbe and col-delta DS:0xfc2 then jumping to move_exec @0x3c3e:
| key | scancode | dir | (drow, dcol) |
|-----|----------|-----|--------------|
| G | 71 Home | NW | (-1,-1) |
| H | 72 Up   | N  | (-1, 0) |
| I | 73 PgUp | NE | (-1,+1) |
| K | 75 Left | W  | ( 0,-1) |
| M | 77 Right| E  | ( 0,+1) |
| O | 79 End  | SW | (+1,-1) |
| P | 80 Down | S  | (+1, 0) |
| Q | 81 PgDn | SE | (+1,+1) |
| U / D | — | up/down **stairs** | (matches U/D glyphs in room graphics) |

Deltas are floats: -1.0 @DS:0x1062, 0.0 @DS:0x115e, 1.0 @DS:0x1040.

**Two-word parser**: `verb_dispatch @0x4160` compares the first word (DS:0xf96)
against verb constants via runtime strcmp 0x7d6:0xfd2, branching to each handler.
Full vocabulary (171 strcmp sites mapped by tools/find_strcmp.py):
- Verbs: LOOK SEARCH EXAMINE DROP THROW FILL GET TAKE WEAR PLAY WAVE RUB CLEAN
  SAY OPEN CLOSE LOCK UNLOCK DRINK EAT READ JUMP SLEEP POUR CLIMB KILL SHOW SAVE
  LOAD INV QUIT.
- Nouns/furniture: TABLE DESK BED(S) SHELF/SHELVES THRONE FOUNTAIN STATUE MIRROR
  BARREL(S) CHAIN(S) WALL(S) ROOF FLOOR CEILING ARCHWAY(S) GARDEN STAIR(S)
  STAIRCASE BALCONY GATE DOOR BLOOD WATER.
- QUIT handler @0x4067: prints "You've ended the game!", score=var[0x1088], →endgame.

## Next Tasks
### RE Investigation
- [x] Identify runtime routines (RND, float ops, print, LOCATE, array-index)
- [x] Find score routine + perfect constant (1550 @DS:0xfda / DS:0x26ea)
- [ ] Find where DS:0xfda (score) is WRITTEN → per-treasure / per-kill point values
- [ ] Determine the 13 treasures (treasure flag array / object index range; list
      loop starts at idx 20 @DS:0x25c2)
- [ ] Locate main loop + keyboard input + two-word parser + verb dispatch
- [ ] Trace exact combat damage arithmetic (FAC dataflow; threshold 50.0) — the
      one item where static analysis is least certain (candidate for emulator)

## Score/combat numerics — RESOLVED (were NOT irreconcilable)
The earlier "statically irreconcilable" call was wrong (two tracing errors; see
dead_ends.md). MBF (Microsoft Binary Format, 4-byte float) is deterministic and
fully analyzable. Confirmed from the endgame disassembly:
- **Base score = 100** (`var[0x1048]=100.0`, copied into the score var 0xfda at
  win @0x9161). The SAME constant 100 is combat's damage scale — no contradiction.
- **Monster kills award 0 points** — the endgame monster loop (0x9447) lists them
  but never adds to 0xfda. Only items score.
- Items score via MBF float **adds** of `+100` (0x1048, loop @0x93d9) and `+50`
  (0x14f8, loops @0x91b8/0x923c); a full clear sums to **1550** (perfect).
- Routine family `0x1767/0x1772` = float **ADD** (shared core 0xc0d2 aligns
  exponents); the real MULTIPLY is `0x189f` (adds exponents). RND = LCG @0x2809.
- **Combat damage/ram = INT(RND*100)+1 = 1..100** (0x189f multiply → 0x273e CINT
  → +1). The Rust port already matched this.

### Exact per-item score values — RESOLVED
The DATA-read loop @0x2d00 fills the object arrays in DATA order, so object index
= item-table order. The three score contributions:
- **Loop @0x93d9** (objects 1-8): +100 each — LAMP, HARP, NECKLACE, BOOK, MAGIC
  WAND, SWORD, KEY, EYE GLASSES. (8×100 = 800)
- **Loop @0x91b8** (objects 13-22): +50 each — the 10 treasures DIAMOND, SILVER
  BARS, RUBYS, JADE, SCEPTER, HOURGLASS, LARGE GEM, GOLDBAR, GOBLET, CROWN. (10×50 = 500)
- **3 bonus flags** @0x9214/0x9270/0x92cc: +50 each (150). These read
  `arr[0xc26]` (the item-location array — the GET handler @0x6b6f checks it too)
  at fixed slots **2, 3, 12** = objects **HARP, NECKLACE, HOLY CROSS** — the three
  "power" items (harp→fairy, cross→vampire, necklace→traps). Slots: 0xc2e=0xc26+8
  (obj 2), 0xc32 (obj 3), 0xc56=0xc26+48 (obj 12).
Total: **100 (base) + 800 + 500 + 150 = 1550** ✓. Final per-item values: HARP &
NECKLACE 150 (100+50); LAMP/BOOK/WAND/SWORD/KEY/EYE GLASSES 100; HOLY CROSS 50;
the 10 treasures 50; CRYSTAL BALL/HELMET/WINE FLASK 0. Baked into
assets/items.txt `points`; the game sums collected items' points. **Fully exact.**

## (Historical) Decision: numerics approximated (per user)
Static disassembly decoded ALL structure (map, items, monsters, vocabulary,
8-dir movement, parser, combat/score control flow, messages). The two
runtime-computed numerics — per-ram combat damage and per-treasure score points —
are statically irreconcilable (see dead_ends.md) and were **approximated** for
the Rust port rather than emulated:
- Combat: monster HP = DATA strength; player strike damage ≈ random 1..=100
  (RND*100 scale seen in combat); HELMET blocks/reduces the monster's counter-hit;
  SWORD required to attack. VAMPIRE/FAIRY unhurtable (need CROSS/HARP).
- Score: perfect = 1550 (verified). Model = Σ(monster strength on kill) +
  per-treasure points chosen so all treasures + all kills = 1550.

## Movement, collision & monster AI (decoded, @0x3c3e / @0x48b8)
- **Collision (move_exec @0x3c3e)**: the target cell char must equal the floor
  char `var[0x10ca] = 32` (space) to walk. `U`/`D` cells trigger stair
  transitions; any other char (wall/gate/fountain/furniture) blocks and beeps
  (`SOUND 50` @0x3d8b). Room dims `var[0x1074]=18` rows, `var[0x107e]=24` cols;
  crossing an edge wraps the crossing coordinate to the far edge, preserving the
  other — so you re-enter lined up with the door.
- **Stairs**: rooms carry `U<room>`/`D<room>` exits (e.g. room 7 `U23`), and the
  33 `U` + 33 `D` glyphs in the graphics are the staircase tiles.
- **Monster AI (@0x48b8)**: a per-turn counter `var[0xfb6]` counts to
  `var[0x113a]=200`, then runs the chase routine: for each alive, non-blocker
  monster whose room `arr[0xd96]` == current, step its (row `arr[0xdc2]`, col)
  one cell toward the player by the sign of (player − monster). Real-time chasing
  (INKEY$ polled between ticks). VAMPIRE/FAIRY are static blockers.

## Port status (Rust)
- [x] Decode CASTLE.RAN room/exit format; embed + parse (rooms.rs)
- [x] Item/monster DATA tables (data.rs) from disassembly
- [x] Terminal renderer (raw ANSI, CP437→Unicode); items/monsters/player overlay
- [x] 8-directional movement + wall collision + door/room transitions
- [x] Two-word command parser: GET/TAKE, DROP/THROW, LOOK/SEARCH, INVENTORY, QUIT
- [x] Item pickup on contact; concealed items via search; inventory
- [x] Combat (sword/helmet gates, approx damage); monster HP=strength; blockers
- [x] Scoring (treasures + kills tuned to perfect 1550); HP; win/lose/quit end
- [x] Verbs: WAVE/SHOW/PLAY/READ/WEAR/OPEN/UNLOCK/JUMP (+ Stage A verbs)
- [x] Item effects & puzzles: lamp/dark rooms, key+necklace locked dungeon door,
      SHOW CROSS→vampire, PLAY HARP→fairy (reveals diamond), WAVE WAND→secret
      passage, READ BOOK needs EYE GLASSES, LOOK BALL hint, JUMP trap
- [x] Win sequence: KEY+NECKLACE open dungeon → WAVE WAND in winding passage →
      SCEPTER (room 83) → WAVE SCEPTER in courtyard → escape. Topology from map.
- [x] SAVE/LOAD; high-score persistence; intro screen + music (optional polish)
- [x] Authentic title castle (from the title draw routine @0x9793), verbatim
      instructions, intro tune (exact MML → WAV → system player)
- [x] Data-driven: game loads assets/maps.txt, items.txt, monsters.txt at
      runtime (moddable, external-override). Generated by tools/gen_assets.py;
      see MODDING.md. Game no longer reads the binary.
- [ ] Optional: refine combat/score numerics (currently approximated)
