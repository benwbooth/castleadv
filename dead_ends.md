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
