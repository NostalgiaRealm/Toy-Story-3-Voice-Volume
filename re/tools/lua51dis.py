#!/usr/bin/env python3
"""Minimal Lua 5.1 bytecode reader: dumps header, constants and decoded instructions."""
import struct, sys
OPS="MOVE LOADK LOADBOOL LOADNIL GETUPVAL GETGLOBAL GETTABLE SETGLOBAL SETUPVAL SETTABLE NEWTABLE SELF ADD SUB MUL DIV MOD POW UNM NOT LEN CONCAT JMP EQ LT LE TEST TESTSET CALL TAILCALL RETURN FORLOOP FORPREP TFORLOOP SETLIST CLOSE CLOSURE VARARG".split()
class R:
    def __init__(s,d): s.d=d; s.p=0
    def u8(s): v=s.d[s.p]; s.p+=1; return v
    def i(s,n,fmt): v=struct.unpack_from(s.end+fmt,s.d,s.p)[0]; s.p+=n; return v
def load(path):
    d=open(path,'rb').read(); r=R(d)
    assert d[:4]==b'\x1bLua' and d[4]==0x51, d[:12]
    endian,isz,ssz,insz,nsz,integral=d[6:12]; r.p=12
    r.end='<' if endian==1 else '>'
    r.hdr=dict(endian=endian,int=isz,size_t=ssz,instr=insz,number=nsz,integral=integral)
    def INT(): return r.i(isz,'i' if isz==4 else 'q')
    def SZ(): return r.i(ssz,'I' if ssz==4 else 'Q')
    def NUM(): return r.i(nsz,'d' if nsz==8 else 'f') if not integral else r.i(nsz,'i' if nsz==4 else 'q')
    def STR():
        n=SZ(); 
        if n==0: return None
        s=d[r.p:r.p+n-1]; r.p+=n; return s.decode('latin1')
    def func(depth=0):
        f={}; f['source']=STR(); f['line']=INT(); f['lastline']=INT()
        f['nups'],f['nparams'],f['vararg'],f['maxstack']=r.u8(),r.u8(),r.u8(),r.u8()
        f['code']=[r.i(4,'I') for _ in range(INT())]
        ks=[]
        for _ in range(INT()):
            t=r.u8()
            if t==0: ks.append(None)
            elif t==1: ks.append(bool(r.u8()))
            elif t==3: ks.append(NUM())
            elif t==4: ks.append(STR())
            else: raise ValueError('const type %d at %x'%(t,r.p))
        f['k']=ks
        f['protos']=[func(depth+1) for _ in range(INT())]
        f['lineinfo']=[INT() for _ in range(INT())]
        f['locals']=[]
        for _ in range(INT()): f['locals'].append((STR(),INT(),INT()))
        f['upvals']=[STR() for _ in range(INT())]
        return f
    f=func(); return r.hdr,f,r.p,len(d)
def RK(f,x): return ('K'+repr(f['k'][x-256])) if x>=256 else 'R%d'%x
def dis(f,ind=''):
    for pc,ins in enumerate(f['code']):
        op=ins&0x3f; a=(ins>>6)&0xff; c=(ins>>14)&0x1ff; b=(ins>>23)&0x1ff; bx=ins>>14; sbx=bx-131071
        n=OPS[op] if op<len(OPS) else 'OP%d'%op
        if n in('LOADK','GETGLOBAL','SETGLOBAL'): x='R%d K%r'%(a,f['k'][bx])
        elif n in('GETTABLE','SELF'): x='R%d R%d %s'%(a,b,RK(f,c))
        elif n=='SETTABLE': x='R%d %s %s'%(a,RK(f,b),RK(f,c))
        elif n in('JMP','FORLOOP','FORPREP'): x='%d'%sbx
        elif n=='CLOSURE': x='R%d proto%d'%(a,bx)
        else: x='%d %d %d'%(a,b,c)
        print(f'{ind}{pc:5d} {n:9s} {x}')
    for i,p in enumerate(f['protos']): print(f'{ind}-- proto {i}'); dis(p,ind+'  ')
if __name__=='__main__':
    h,f,end,size=load(sys.argv[1]); print(h,'parsed',end,'of',size)
    if len(sys.argv)>2 and sys.argv[2]=='-k': print(f['k'])
    else: dis(f)
