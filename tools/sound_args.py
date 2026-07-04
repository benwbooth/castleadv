# For each SOUND (0x635) call site, back-scan a few instructions for the
# freq (bx) and duration (dx) immediate loads.
import struct
from capstone import Cs, CS_ARCH_X86, CS_MODE_16
d=open("original/castadv/CASTLE.EXE","rb").read()
hdr=struct.unpack("<H", d[8:10])[0]*16
load=d[hdr:]
md=Cs(CS_ARCH_X86, CS_MODE_16)
code=bytes(load[0:0xe700-0x2c00])
insns=list(md.disasm(code, 0x2c00))
idx={i.address:n for n,i in enumerate(insns)}
sites=[0x3b90,0x3d91,0x3f8b,0x4570,0x45af,0x45ee,0x4643,0x4748,0x4c04,0x4c0f,0x4c17,0x6493,0x6da7,0x7e92,0x7f58,0x7fee,0x80d3,0x9cae]
for s in sites:
    n=idx.get(s)
    if n is None: 
        print(f"{s:#06x}: (not aligned)"); continue
    bx=dx=None
    for k in range(n-1, max(0,n-8), -1):
        o=insns[k].op_str
        if insns[k].mnemonic=="mov" and o.startswith("bx,") and bx is None:
            bx=o.split(",")[1].strip()
        if insns[k].mnemonic=="mov" and o.startswith("dx,") and dx is None:
            dx=o.split(",")[1].strip()
        if bx and dx: break
    print(f"{s:#06x}: freq(bx)={bx}  dur(dx)={dx}")
