#!/usr/bin/env python3
"""callers.py EXE addr...: find E8/E9 rel32 calls/jmps to each address in .text"""
import sys,struct,pefile
pe=pefile.PE(sys.argv[1],fast_load=True); base=pe.OPTIONAL_HEADER.ImageBase
t=[s for s in pe.sections if s.Name.startswith(b'.text')][0]; d=t.get_data(); va0=base+t.VirtualAddress
for a in sys.argv[2:]:
    tgt=int(a,16); out=[]
    for i in range(len(d)-5):
        if d[i] in (0xE8,0xE9) and va0+i+5+struct.unpack_from('<i',d,i+1)[0]==tgt: out.append(f'{va0+i:#x}')
    print(a, ' '.join(out))
