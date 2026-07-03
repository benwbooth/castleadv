#!/usr/bin/env python3
"""Locate the DGROUP file base by aligning code immediates with string starts.

A printed string constant at file offset F is referenced in code as an immediate
imm = F - B, where B is the DGROUP file base (file offset of DS:0000). We don't
know B, but for the correct B many (string_start, immediate) pairs satisfy
F - imm == B. So histogram (F - imm) over all pairs; the peak is B.
"""
import sys
import os
import re
from collections import Counter

_here = os.path.dirname(os.path.abspath(__file__))
while sys.path and sys.path[0] in ("", _here):
    sys.path.pop(0)
sys.path.append(_here)

from capstone import Cs, CS_ARCH_X86, CS_MODE_16
from exe import Exe

CODE_START, CODE_END = 0x2c00, 0xe700
STR_MIN_LEN = 5


def string_starts(e):
    starts = []
    for m in re.finditer(rb"[\x20-\x7e]{%d,}" % STR_MIN_LEN, bytes(e.data)):
        if 0xe700 <= m.start() <= 0x11c56:
            starts.append(m.start())
    return starts


def code_immediates(e):
    md = Cs(CS_ARCH_X86, CS_MODE_16)
    imms = []
    code = bytes(e.load[e.file_to_lm(CODE_START):e.file_to_lm(CODE_END)])
    for insn in md.disasm(code, CODE_START):
        for tok in insn.op_str.replace(",", " ").split():
            if tok.startswith("0x"):
                try:
                    v = int(tok, 16)
                except ValueError:
                    continue
                if 0 < v < 0x10000:
                    imms.append(v)
    return imms


def main():
    e = Exe()
    starts = set(string_starts(e))
    imms = code_immediates(e)
    imm_counter = Counter(imms)
    # candidate base B = F - imm; only plausible if it puts strings at DS<0x10000
    votes = Counter()
    for F in starts:
        for imm in imm_counter:
            B = F - imm
            if 0x2c00 <= B <= 0xe700:  # DGROUP base within load module, before strings
                votes[B] += imm_counter[imm]
    print("Top DGROUP base candidates (file offset B, vote weight):")
    for B, v in votes.most_common(8):
        ds0 = B
        print(f"  B={B:#07x}  votes={v}   => DS offset of a string F = F-{B:#x};"
              f" e.g. string@0xed58 -> DS:{0xed58-B:#06x}")


if __name__ == "__main__":
    main()
