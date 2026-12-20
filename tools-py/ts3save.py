"""Toy Story 3 (PC) save helpers: Jenkins lookup2 hash, CMP1 container."""
import struct, zlib
M = 0xffffffff
def _mix(a, b, c):
    a=(a-b-c)&M; a^=c>>13
    b=(b-c-a)&M; b^=(a<<8)&M
    c=(c-a-b)&M; c^=b>>13
    a=(a-b-c)&M; a^=c>>12
    b=(b-c-a)&M; b^=(a<<16)&M
    c=(c-a-b)&M; c^=b>>5
    a=(a-b-c)&M; a^=c>>3
    b=(b-c-a)&M; b^=(a<<10)&M
    c=(c-a-b)&M; c^=b>>15
    return a,b,c
def lookup2(k, initval=0):
    n=len(k); a=b=0x9e3779b9; c=initval; i=0
    while n-i>=12:
        x,y,z=struct.unpack_from('<III',k,i); a=(a+x)&M; b=(b+y)&M; c=(c+z)&M
        a,b,c=_mix(a,b,c); i+=12
    c=(c+n)&M; r=k[i:]+bytes(12)
    rl=n-i
    for j in range(rl):
        if j<4: a=(a+(r[j]<<(8*j)))&M
        elif j<8: b=(b+(r[j]<<(8*(j-4))))&M
        else: c=(c+(r[j]<<(8*(j-8+1))))&M
    a,b,c=_mix(a,b,c); return c
