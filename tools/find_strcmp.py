#!/usr/bin/env python3
"""Map the command parser: find every string-compare call and its operands.

The runtime string-compare is at 0x7d6:0xfd2 (`lcall` bytes 9a d2 0f d6 07).
The compiler emits `mov bx,<descA>` (and often `mov ax,<descB>`) before it, then
a je/jne branch. We scan the code for the call, walk back a few instructions to
grab the descriptor immediates, annotate with strdb, and show the branch after.
"""
import sys
import os

_here = os.path.dirname(os.path.abspath(__file__))
while sys.path and sys.path[0] in ("", _here):
    sys.path.pop(0)
sys.path.append(_here)

from capstone import Cs, CS_ARCH_X86, CS_MODE_16
from exe import Exe
import strdb

CALL_BYTES = bytes.fromhex("9ad20fd607")  # lcall 0x7d6:0xfd2
CODE_START, CODE_END = 0x2c00, 0xa960


def main():
    e = Exe()
    md = Cs(CS_ARCH_X86, CS_MODE_16)
    data = bytes(e.load)
    # collect call-site file offsets
    sites = []
    i = e.file_to_lm(CODE_START)
    end = e.file_to_lm(CODE_END)
    while True:
        j = data.find(CALL_BYTES, i, end)
        if j < 0:
            break
        sites.append(e.lm_to_file(j))
        i = j + 1
    print(f"# {len(sites)} string-compare (0xfd2) call sites\n")
    for site in sites:
        # disassemble a window ending just after the call to capture context
        win_start = site - 16
        code = bytes(e.load[e.file_to_lm(win_start):e.file_to_lm(site) + 12])
        insns = list(md.disasm(code, win_start))
        # find the call insn and the two preceding mov-immediates
        strs = []
        branch = ""
        for k, insn in enumerate(insns):
            if insn.address == site:
                for prev in insns[max(0, k - 4):k]:
                    for tok in prev.op_str.split(", "):
                        if tok.startswith("0x"):
                            try:
                                s = strdb.annotate(int(tok, 16))
                            except ValueError:
                                s = None
                            if s:
                                strs.append(s)
                if k + 1 < len(insns):
                    nxt = insns[k + 1]
                    branch = f"{nxt.mnemonic} {nxt.op_str}"
        label = " / ".join(f'"{s}"' for s in strs) if strs else "(dynamic)"
        print(f"{site:06x}  {label:<28} -> next: {branch}")


if __name__ == "__main__":
    main()
