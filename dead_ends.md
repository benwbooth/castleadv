# Dead ends — approaches that failed, so we don't repeat them

## Xref by direct string/text file-offset immediate (session 1)
**Tried:** searching code for a 16-bit immediate equal to a string's DS text
offset (e.g. CASTLE.RAN text at DS:0x748) to find the printing code.
**Why it failed:** compiled MS/IBM BASIC references string *descriptors*
`[len][ptr]`, not the text directly. Code loads the descriptor's DS offset
(text_offset − 4) into a register, then calls a runtime print routine.
**Better approach:** xref the descriptor offset instead. `tools/strdb.py` builds
the full descriptor map; `tools/dis.py` annotates immediates with the string.

## find_dgroup.py immediate-alignment histogram (session 1)
**Tried:** histogram (string_start − code_immediate) to guess DGROUP base.
**Why it failed:** noisy — code doesn't hold text offsets as immediates (see
above), so votes were spurious. The paragraph-alignment constraint plus the
inline-descriptor arithmetic (text − ptr) gave the real base B = 0xdd00 directly.

## Exact combat-damage & score-accumulation numerics via static analysis (session 1)
**Tried:** trace float dataflow through var DS:0x1048 and runtime float routines
(0x189f, 0x1767, 0x273e, 0x2809 RND) to derive damage-per-ram and score points.
**Why it failed:** compiled BASIC reuses DS:0x1048 as an expression temp AND the
final-score source, and the FAC float routines are ambiguous statically:
- 0x189f body adds exponents+multiplies mantissas => FLOAT MULTIPLY, so combat
  computes RND*100 into 0x1048 (transient damage), contradicting the endgame's
  `score = var[0x1048]`. So the real score accumulator/formula lives at the win
  trigger (wave-scepter), computed just before the endgame copy — not yet located.
Three passes gave three different meanings for 0x1048. This is exactly the
"runtime-computed value" case the RE phases flag for a scriptable emulator.
**Better approach:** either (a) build the targeted Ph5.5 emulator to run combat/
win code and read the real values, or (b) locate the wave-scepter win handler and
trace the score formula there specifically (narrower static target), or (c) accept
approximate numerics (RND*100 damage, monster HP=strength) and tune to behavior.
Control flow, messages, vocabulary, data tables are ALL fully decoded regardless.

### UPDATE — decisive resolution of the 0x189f/0x1048 ambiguity (session 1)
Fully traced rt_189f (0xc1ff): its exit stores to [0xac]/[0xaa] = the FAC, NOT to
var[di]. So **0x189f = FMUL, result in FAC, di = READ operand** (not a store).
Consequence:
- Combat `mov di,0x1048; call 0x189f` READS 0x1048 as a multiply operand:
  damage = RND * var[0x1048]  (0x1048 acting as the constant 100 → damage 0..100).
  Combat does NOT write 0x1048.
- Win `mov si,0x1048; call 0x10a6` copies var[0x1048] → final score var[0xfda].
The SAME cell 0x1048 is thus both "constant 100 damage-scale" (combat) and "final
score" (win). Statically irreconcilable — its meaning depends on the runtime value
at each point, which only execution reveals. CONCLUSION: the exact damage & score
numbers cannot be pinned by static reading; needs the Ph5.5 emulator (run combat
and a winning game, read 0x1048/0xfda) OR accept: damage≈RND*100, monster HP=str,
score model tuned to perfect=1550. STOP further static grinding on these numerics.

### CORRECTION — the combat/score numerics ARE statically resolvable (later session)
The earlier "irreconcilable" conclusion was WRONG — it was two tracing errors, not
a real limit. MBF (Microsoft Binary Format, 4-byte float) is fully deterministic.
1. Mislabeled the 0x1767/0x1772 family as MULTIPLY. Their shared core (0xc0d2)
   does `cmp ch,ah` to ALIGN exponents => it's floating ADD/SUBTRACT. Proof: the
   endgame loop increments its index via `di=0x1040(1.0); si=0x1e(idx); 0x1772;
   store` = idx+1. (The real MULTIPLY is the separate routine 0x189f @0xc1ff,
   which ADDS exponents.)
2. Read the win's `score(0xfda) = var[0x1048]` as the FINAL score. It's the BASE:
   0x1048 = 100.0, copied to the score on win, then the endgame loops ADD points.
Recovered: base score = 100; treasure display loop (0x93d9) adds +100 per
collected treasure; two other endgame loops (0x91b8, 0x923c) add +50 (0x14f8=50.0)
per qualifying object; combat damage = CINT(RND*100) (0x189f multiply was right).
Exact perfect-score breakdown just needs tracing the 2-3 loops' bounds/conditions.
