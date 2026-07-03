"""Shared MZ/DOS executable loader for CASTLE.EXE.

Compiled Microsoft/IBM BASIC. Load module begins at file offset `hdr_size`.
Provides:
  - the load-module bytes (code+data, relocations applied to a chosen base)
  - the relocation site list (which words are segment references / far pointers)
  - helpers to convert between file offset, load-module offset, and SEG:OFF

All other tools import this. File offsets are used as the canonical address in
labels.csv (matching the DOS-flat convention in the RE skill).
"""
import struct
import os

EXE_PATH = os.path.join(os.path.dirname(__file__), "..", "original", "castadv", "CASTLE.EXE")


class Exe:
    def __init__(self, path=EXE_PATH):
        self.data = bytearray(open(path, "rb").read())
        (self.sig, self.lastpage, self.pages, self.nreloc, self.hdrpar,
         self.minalloc, self.maxalloc, self.ss, self.sp, self.chksum,
         self.ip, self.cs, self.relocoff, self.ovl) = struct.unpack("<2sHHHHHHHHHHHHH", self.data[:28])
        assert self.sig == b"MZ", "not an MZ executable"
        self.hdr_size = self.hdrpar * 16                       # 0x2c00
        self.image_size = (self.pages - 1) * 512 + (self.lastpage or 512)
        self.load = self.data[self.hdr_size:self.image_size]   # the load module
        self.entry_lm = self.cs * 16 + self.ip                 # entry, load-module relative
        self._read_relocs()

    def _read_relocs(self):
        self.relocs = []          # list of load-module offsets holding a segment word
        off = self.relocoff
        for _ in range(self.nreloc):
            roff, rseg = struct.unpack("<HH", self.data[off:off + 4])
            off += 4
            self.relocs.append(rseg * 16 + roff)
        self.reloc_set = set(self.relocs)

    # ---- address conversions ------------------------------------------------
    def file_to_lm(self, file_off):
        return file_off - self.hdr_size

    def lm_to_file(self, lm_off):
        return lm_off + self.hdr_size

    def segoff_to_lm(self, seg, off):
        return seg * 16 + off

    def segoff_to_file(self, seg, off):
        return self.hdr_size + seg * 16 + off

    # ---- reads (load-module relative) --------------------------------------
    def u8(self, lm):
        return self.load[lm]

    def u16(self, lm):
        return self.load[lm] | (self.load[lm + 1] << 8)


if __name__ == "__main__":
    e = Exe()
    print(f"file size      : {len(e.data):#x}")
    print(f"header size    : {e.hdr_size:#x} ({e.hdrpar} paragraphs)")
    print(f"image size     : {e.image_size:#x}")
    print(f"load module    : {len(e.load):#x} bytes (file {e.hdr_size:#x}..{e.image_size:#x})")
    print(f"entry SEG:OFF  : {e.cs:#06x}:{e.ip:#06x}  (lm {e.entry_lm:#x}, file {e.lm_to_file(e.entry_lm):#x})")
    print(f"initial SS:SP  : {e.ss:#06x}:{e.sp:#06x}")
    print(f"relocations    : {e.nreloc} (table @ file {e.relocoff:#x})")
    print(f"reloc lm range : {min(e.relocs):#x}..{max(e.relocs):#x}")
