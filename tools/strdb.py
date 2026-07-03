#!/usr/bin/env python3
"""Build the string-descriptor map for CASTLE.EXE.

DGROUP base B = 0xdd00 (file offset of DS:0000), established by aligning inline
string descriptors with their text (see REVERSE.md).

Each string constant is stored as:
    [len: u16][ptr: u16][text: len bytes]
where the 4-byte descriptor sits at file D and `ptr == (D+4) - B`, i.e. the
pointer targets the text immediately following. Code prints a string by loading
the descriptor's DS offset (D - B) into a register before a runtime call.

Exposes DESC: { descriptor_ds_offset : text } and helpers.
"""
import os

DGROUP_BASE = 0xDD00
IMG_END = 0x11C56
EXE = os.path.join(os.path.dirname(__file__), "..", "original", "castadv", "CASTLE.EXE")


def build(path=EXE):
    data = open(path, "rb").read()
    desc = {}          # descriptor DS offset -> text
    by_text_ds = {}    # text DS offset -> text
    D = DGROUP_BASE
    while D + 4 <= IMG_END:
        length = data[D] | (data[D + 1] << 8)
        ptr = data[D + 2] | (data[D + 3] << 8)
        if 1 <= length <= 128 and ptr == (D + 4) - DGROUP_BASE:
            text_off = D + 4
            text = data[text_off:text_off + length]
            if all(9 <= b < 127 or b in (0, 10, 13) for b in text):
                ds_desc = D - DGROUP_BASE
                desc[ds_desc] = text.decode("latin1")
                by_text_ds[ptr] = text.decode("latin1")
                D = text_off + length
                continue
        D += 1
    return desc, by_text_ds


DESC, BY_TEXT = build()


def annotate(value):
    """Return the string text if `value` is a known descriptor or text offset."""
    if value in DESC:
        return DESC[value]
    if value in BY_TEXT:
        return BY_TEXT[value]
    return None


if __name__ == "__main__":
    print(f"DGROUP base = {DGROUP_BASE:#x}")
    print(f"descriptors found: {len(DESC)}")
    # show a sample around the combat area
    for ds in sorted(DESC):
        t = DESC[ds].replace("\n", "\\n")
        print(f"  DS:{ds:#06x}  {t!r}")
