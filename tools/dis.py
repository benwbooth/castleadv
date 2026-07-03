#!/usr/bin/env python3
"""Targeted 16-bit disassembler for CASTLE.EXE.

Usage:
    python3 tools/dis.py <file_off_hex> [n_instructions]
    python3 tools/dis.py 0x2c1a 40

Addresses are FILE offsets (canonical in labels.csv). Decoding uses capstone in
16-bit real mode; we own all analysis, relocation handling, and annotation.

Annotations:
  - labels.csv names shown inline at an instruction's address and after operands
    that reference a known offset.
  - relocation sites (segment words patched at load) are flagged `; <reloc>` — a
    far pointer, so the following/embedded segment value is not a literal.
  - immediates that fall inside the DGROUP string area are shown with the string.
"""
import sys
import os

# This file is named dis.py, which would shadow the stdlib `dis` module that
# capstone imports transitively. Move our dir to the END of sys.path so stdlib
# wins, while `exe` is still importable.
_here = os.path.dirname(os.path.abspath(__file__))
while sys.path and sys.path[0] in ("", _here):
    sys.path.pop(0)
sys.path.append(_here)

import csv
from capstone import Cs, CS_ARCH_X86, CS_MODE_16

from exe import Exe
import strdb

LABELS_CSV = os.path.join(os.path.dirname(__file__), "..", "labels.csv")


def load_labels():
    """labels.csv rows: offset,name,comment  (offset like 0x2c1a or DS:0xCEAC)."""
    labels = {}
    ds_labels = {}
    path = LABELS_CSV
    if not os.path.exists(path):
        return labels, ds_labels
    with open(path, newline="") as f:
        for row in csv.reader(f):
            if not row or row[0].startswith("#"):
                continue
            key = row[0].strip()
            name = row[1].strip() if len(row) > 1 else ""
            comment = row[2].strip() if len(row) > 2 else ""
            if key.upper().startswith("DS:"):
                ds_labels[int(key[3:], 16)] = (name, comment)
            else:
                labels[int(key, 16)] = (name, comment)
    return labels, ds_labels


def main():
    if len(sys.argv) < 2:
        print(__doc__)
        return
    start = int(sys.argv[1], 16)
    n = int(sys.argv[2]) if len(sys.argv) > 2 else 32

    e = Exe()
    labels, ds_labels = load_labels()
    md = Cs(CS_ARCH_X86, CS_MODE_16)
    md.detail = False

    lm_start = e.file_to_lm(start)
    code = bytes(e.load[lm_start:lm_start + max(n * 8, 64)])
    count = 0
    for insn in md.disasm(code, start):
        file_off = insn.address
        lm_off = e.file_to_lm(file_off)
        # label at this address?
        lbl = labels.get(file_off)
        if lbl:
            print(f"\n{lbl[0]}:" + (f"   ; {lbl[1]}" if lbl[1] else ""))
        # is any byte of this instruction a relocation site?
        reloc = any((lm_off + k) in e.reloc_set for k in range(insn.size))
        raw = insn.bytes.hex()
        line = f"  {file_off:06x}  {raw:<14}  {insn.mnemonic} {insn.op_str}"
        notes = []
        if reloc:
            notes.append("<reloc: far ptr>")
        # annotate immediate operands that look like code labels or DS strings
        for tok in insn.op_str.replace(",", " ").split():
            if tok.startswith("0x"):
                try:
                    v = int(tok, 16)
                except ValueError:
                    continue
                if v in labels:
                    notes.append(f"{tok}={labels[v][0]}")
                elif v in ds_labels:
                    notes.append(f"{tok}=DS:{ds_labels[v][0]}")
                else:
                    s = strdb.annotate(v)
                    if s is not None:
                        t = s.replace("\n", "\\n")
                        notes.append(f'{tok}="{t}"')
        if notes:
            line += "   ; " + "  ".join(notes)
        print(line)
        count += 1
        if count >= n:
            break


if __name__ == "__main__":
    main()
