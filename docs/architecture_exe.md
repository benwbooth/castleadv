# CASTLE.EXE — Binary Architecture

Compiled Microsoft/IBM BASIC (IBM BASIC Compiler). 16-bit real-mode DOS MZ.

## Image layout
| Region | File range | Notes |
|--------|-----------|-------|
| MZ header + relocations | 0x0000..0x2c00 | 704 paragraphs, 2726 relocs |
| Compiled game code | 0x2c00..~0xa960 | user program, far-calls into runtime |
| BASIC runtime library | ~0xa960..0xdd00 | far segment 0x7d6 (file 0xa960 = 0x7d6:0) |
| DGROUP data | 0xdd00..0x11c56 | DS:0 = file 0xdd00; strings, consts, vars |

Entry: CS:IP 0000:001a → file 0x2c1a. Startup `lcall 0xe78:0` (B$START).

## Segments / bases
- **Code**: compiled program at low load offsets; near-calls within.
- **Runtime**: segment **0x7d6** — all `lcall 0x7d6:off` are library routines.
- **DGROUP base B = 0xdd00** (DS:0000). DS offset = file − 0xdd00.
- **FAC** (float accumulator, MS Binary Format single): **DS:0xaa**.

## Runtime routine map (0x7d6:off → file)
| off | file | routine |
|-----|------|---------|
| 0xf62 | 0xb8c2 | print string desc[bx] at pos dx |
| 0xf98 | 0xb8f8 | string concat |
| 0xfd2 | — | string compare (returns ZF) |
| 0xffd | 0xb95d | LOCATE row |
| 0x1017 | 0xb977 | LOCATE col |
| 0x10a3 | 0xba03 | copy FAC → var[di] (4 bytes) |
| 0x10a6 | 0xba06 | copy var[si] → var[di] (4 bytes) |
| 0x175a/0x1767/0x1772 | 0xc0ba+ | float load / multiply |
| 0x189f | 0xc1ff | store FAC → var (normalized) |
| 0x19ce | 0xc32e | float compare → flags |
| 0x227f | 0xcbdf | array element address |
| 0x26aa | 0xd00a | test float zero/sign → ZF/CF |
| 0x273e | 0xd09e | float↔int convert |
| 0x2809 | 0xd169 | RND (32-bit LCG, seed @DS:0xc8) |
| 0x2d6a | 0xbfca | number → string |

## Call graph (game logic, file offsets)
```
_entry 0x2c1a
  └─ B$START (0xe78:0)  runtime init, DATA read into arrays
  └─ main loop (TBD: input → parse → dispatch)
       ├─ combat_hit 0x4c83 ......... ram monster
       │    ├─ test flag_helmet DS:0xc4e / flag_weapon DS:0xc3e
       │    ├─ RND 0x2809 → damage (const 50.0 @DS:0x14f8)
       │    ├─ struck  0x4ddf  "You struck the <name>!"
       │    └─ killed  0x4e14  "You Killed ..." + score, arr @DS:0xe1a/0xeee
       ├─ command handlers (TBD): GET/LOOK/WAVE/READ/PLAY/SHOW/OPEN/...
       └─ endgame_win 0x9303
            ├─ list_treasures 0x933d   (arr_collected DS:0xeee, arr_names DS:0xea2)
            ├─ list_monsters  0x9447
            └─ show_score 0x94c4       (var_score DS:0xfda, perfect 1550 @DS:0x26ea)
```

## Data tables (DGROUP / from DATA statements)
- Item table @ file 0x11021: `room,"NAME",glyph,row,col` (room>100 = concealed).
- Monster table @ file 0x11258: `room,"NAME",glyph,row,col,strength`.
- 424 string descriptors `[len][ptr][text]` throughout DGROUP (tools/strdb.py).
- In-memory game state arrays (stride 4, indexed by object #):
  DS:0xeee collected-flags, DS:0xea2 names, DS:0xe1a/0xe0a monster state,
  DS:0xfda score, DS:0xf32 loop idx.

## Open (see REVERSE.md ## Next Tasks)
- Main loop / keyboard input / two-word parser + verb dispatch table.
- Exact combat damage arithmetic (FAC dataflow) & per-treasure point values.
- Which objects are the 13 treasures (treasure flag/index range; list starts idx 20).
