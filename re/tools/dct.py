#!/usr/bin/env python3
"""Parse Toy Story 3 (Disney/Avalanche Software) DICT .dct tables. Usage: dct.py file.dct [table]"""
import struct, sys
def rel(d, pos):
    v = struct.unpack_from('<i', d, pos)[0]
    return None if v == 0 else pos + 1 + v
def cstr(d, p):
    e = d.index(b'\0', p); return d[p:e]
def parse(fn):
    d = open(fn, 'rb').read()
    assert d[:4] == b'DICT'
    ntab = struct.unpack_from('<i', d, 0x1c)[0]
    tp = rel(d, 0x18)
    tables = {}
    for t in range(ntab):
        b = tp + t*0x18
        name = cstr(d, rel(d, b)).decode('latin1')
        ncol = struct.unpack_from('<i', d, b+4)[0]
        cp = rel(d, b+8); rp = rel(d, b+0xc); nrow = struct.unpack_from('<i', d, b+0x14)[0]
        cols = []
        for c in range(ncol):
            cols.append((cstr(d, rel(d, cp+c*8)).decode('latin1'), struct.unpack_from('<i', d, cp+c*8+4)[0]))
        rows = []; p = rp
        for r in range(nrow):
            row = []
            for cn, ty in cols:
                if ty == 0: row.append(d[p]); p += 1
                elif ty == 1: row.append(struct.unpack_from('<i', d, p)[0]); p += 4
                elif ty == 2: row.append(struct.unpack_from('<f', d, p)[0]); p += 4
                elif ty == 3:
                    q = rel(d, p); row.append(None if q is None else cstr(d, q)); p += 4
            rows.append(row)
        tables[name] = (cols, rows)
    return tables
if __name__ == '__main__':
    T = parse(sys.argv[1])
    for n, (cols, rows) in T.items():
        print('#', n, cols, len(rows))
        if len(sys.argv) > 2 and sys.argv[2] == n:
            for r in rows: print(r)

def entries(fn):
    """hash -> text (bytes) for the string entries section"""
    d = open(fn, 'rb').read()
    n = struct.unpack_from('<i', d, 0x10)[0]
    ep = rel(d, 0xc)
    out = {}
    for i in range(n):
        b = ep + i*12
        h = struct.unpack_from('<I', d, b)[0]
        q = rel(d, b+4)
        out[h] = None if q is None else cstr(d, q)
    return out
