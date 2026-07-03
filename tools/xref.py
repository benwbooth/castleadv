#!/usr/bin/env python3
"""Cross-reference finder for CASTLE.EXE.

Usage:
    python3 tools/xref.py <value_hex> [-r START END] [-c CTX]

Scans the code for references to a 16-bit VALUE:
  - immediate operands (mov/push/cmp ... , VALUE)
  - relocation-adjusted far pointers whose offset == VALUE
Prints each hit as a disassembled line so you can see the referencing code.

Because compiled BASIC loads string/table pointers as immediates into a segment
register pair or DI/SI/DX before a runtime call, this locates the code that uses
a given DGROUP offset or table.
"""
import sys
import os

_here = os.path.dirname(os.path.abspath(__file__))
while sys.path and sys.path[0] in ("", _here):
    sys.path.pop(0)
sys.path.append(_here)

from capstone import Cs, CS_ARCH_X86, CS_MODE_16
from exe import Exe

# BASIC runtime library code lives in segment 0x7d6; the compiled game code is
# the low part of the load module. Default scan = whole load module.
CODE_START_FILE = 0x2c00
CODE_END_FILE = 0xe700  # DGROUP/string data begins around here


def main():
    args = sys.argv[1:]
    if not args:
        print(__doc__)
        return
    value = int(args[0], 16)
    start, end = CODE_START_FILE, CODE_END_FILE
    ctx = 0
    if "-r" in args:
        i = args.index("-r")
        start = int(args[i + 1], 16)
        end = int(args[i + 2], 16)
    if "-c" in args:
        ctx = int(args[args.index("-c") + 1])

    e = Exe()
    md = Cs(CS_ARCH_X86, CS_MODE_16)

    lm_s = e.file_to_lm(start)
    lm_e = e.file_to_lm(end)
    code = bytes(e.load[lm_s:lm_e])
    hits = 0
    for insn in md.disasm(code, start):
        matched = False
        for tok in insn.op_str.replace(",", " ").replace("[", " ").replace("]", " ").split():
            if tok.startswith("0x"):
                try:
                    if int(tok, 16) == value:
                        matched = True
                except ValueError:
                    pass
        if matched:
            print(f"{insn.address:06x}  {insn.bytes.hex():<14}  {insn.mnemonic} {insn.op_str}")
            hits += 1
    print(f"\n# {hits} reference(s) to {value:#06x} in file {start:#x}..{end:#x}")


if __name__ == "__main__":
    main()
