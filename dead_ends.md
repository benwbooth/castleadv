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
