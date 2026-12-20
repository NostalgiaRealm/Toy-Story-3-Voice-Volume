#!/usr/bin/env python3
"""refs.py EXE str1 [str2...]: find each string's VA and every 4-byte little-endian reference to it."""
import sys,struct,pefile,re
pe=pefile.PE(sys.argv[1],fast_load=True); b=pe.__data__; base=pe.OPTIONAL_HEADER.ImageBase
def off2va(o):
    for s in pe.sections:
        if s.PointerToRawData<=o<s.PointerToRawData+s.SizeOfRawData: return base+s.VirtualAddress+o-s.PointerToRawData
for name in sys.argv[2:]:
    for m in re.finditer(re.escape(name.encode())+b'\0',b):
        o=m.start()
        if o>0 and b[o-1]!=0: continue
        va=off2va(o); pat=struct.pack('<I',va)
        refs=[off2va(r.start()) for r in re.finditer(re.escape(pat),b)]
        print(f'{name!r} @ {va:#x}: refs ' + ' '.join(f'{r:#x}' for r in refs))
