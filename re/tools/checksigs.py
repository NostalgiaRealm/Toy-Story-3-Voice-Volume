#!/usr/bin/env python3
"""Verify every signature in src/ts3voice.c against an exe. Usage: checksigs.py Game-TS3.exe"""
import re, sys, pefile
src = open(__file__.rsplit('/re/', 1)[0] + '/src/ts3voice.c').read()
defs = {m.group(1): int(m.group(2), 16) for m in re.finditer(r'#define (A_\w+)\s+0x([0-9A-Fa-f]+)u', src)}
pe = pefile.PE(sys.argv[1], fast_load=True); b = pe.__data__
bad = 0
for m in re.finditer(r'\{ (A_\w+)(?: ([-+]) (0x[0-9A-Fa-f]+))?,\s*"([0-9A-F]+)" \}', src):
    d = int(m.group(3), 16) if m.group(3) else 0
    a = defs[m.group(1)] + (d if m.group(2) == '+' else -d)
    o = pe.get_offset_from_rva(a - 0x400000)
    exp = bytes.fromhex(m.group(4)); act = b[o:o + len(exp)]
    ok = exp == act; bad += not ok
    print(f'{m.group(1):20s} {a:08X} ' + ('OK' if ok else 'MISMATCH actual=' + act.hex().upper()))
sys.exit(1 if bad else 0)
