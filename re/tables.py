#!/usr/bin/env python3
"""tables.py: what the source has copied out of MAIN.EXE set beside the image
again: every table of numbers, each to its whole length; the
names that are in tables (every phrase in every language: words.py); the
corners of the screens' places (a table's, or compared with in the code).

    python3 re/tables.py           (from the folder that has syndicate/, as re/da.py)

To be run after every table that is copied: one that is an entry short is seen
by nobody until somebody clicks there.
"""
import glob, os, re, struct, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import da

r = da.im.read
SRC = os.path.dirname(HERE) + "/"
failed = 0
def arr(p,name):
    s=open(SRC+p).read(); m=re.search(r'const '+name+r'\b[^=]*= \[(.*?)\];',s,re.S); return [int(x,0) for x in re.findall(r'-?(?:0x[0-9a-fA-F]+|\d+)',m.group(1))]
def field(p,of,name):
    s=open(SRC+p).read(); s=s[re.search(r'(?:static|const) '+of+r'\b',s).start():]; return [int(x,0) if x[0] not in 'tf' else x=='true' for x in re.findall(r'-?(?:0x[0-9a-fA-F]+|\d+)|true|false',re.search(r'\b'+name+r': \[(.*?)\]',s,re.S).group(1))]
E='crates/syn-engine/src/research.rs'
def ck(n, a, b):
    global failed
    same = list(a) == list(b)
    failed += not same
    print('ok ' if same else 'BAD', n, '' if same else (list(a), list(b)))

M=[r(0x55780+0x1eb*n,0x1eb) for n in range(18)]; W=[r(0x57bf4+0x1f5*n,0x1f5) for n in range(20)]
u=struct.unpack_from
ck('mods start',field(E,'TABLES','mods_at_start'),u('<18H',r(0x5b474,36))); ck('weapons start',field(E,'TABLES','weapons_at_start'),u('<20H',r(0x5b498,40)))
ck('prices',field(E,'TABLES','prices_at_first'),[u('<i',w,1)[0] for w in W]); ck('next mod',arr(E,'NEXT_MOD'),[m[0x1ea] for m in M]); ck('next weapon',field(E,'TABLES','next_weapon'),[w[0x1f3] for w in W])
ck('mod unit',arr(E,'MOD_UNIT'),[u('<H',m,6)[0] for m in M]); ck('weapon unit',field(E,'TABLES','weapon_unit'),[u('<I',w,0xd)[0] for w in W]); ck('disguise',field(E,'TABLES','disguise'),r(0x5b830,20)); ck('funding',arr(E,'FUNDING'),u('<10H',r(0x5b95c,20)))
G=open(SRC+'crates/syn-menu/src/gear.rs').read()
ck('MODS',[tuple(int(x,0) for x in t) for t in re.findall(r'Mod \{ name: (\w+), price: (\w+), words: (\w+)',G)],[(m[0],u('<I',m,1)[0],m[5]) for m in M])
ck('WEAPONS',[tuple(int(x,0) for x in t) for t in re.findall(r'Weapon \{ name: (\w+), shots: (\w+), shot_price: (\w+), range: (\w+)',G)][:20],[(w[0],u('<h',w,5)[0],u('<I',w,7)[0],u('<h',w,0xb)[0]) for w in W])
W_='crates/syn-menu/src/world.rs'; T=open(SRC+W_).read()
ck('PLACES',[tuple(int(x,0) for x in t) for t in re.findall(r'Place \{ at: \((\w+), (\w+)\), point: \((\w+), (\w+)\), sign: (\w+), mission: (\w+), name: (\w+)',T)],[u('<4HB',p)+(p[0x11],p[0x12]) for p in (r(0x5b060+19*n,19) for n in range(50))])
b=arr(W_,'BOXES'); ck('BOXES',b,u('<42H',r(0x5b416,84))); ck('COLOURS',arr(W_,'COLOURS'),r(0x5b46a,8))
def st(a): return r(a,200).split(b'\0')[0].decode('cp437')
def names(src,name): 
    m=re.search(r'const '+name+r'\b[^=]*= \[\n(.*?)\n\];',src,re.S); return [w for p in re.findall(r'phrase!\[(.*?)\]',m.group(1),re.S) for w in re.findall(r'"((?:[^"\\]|\\.)*)"',p)[:3]]
def ptrs(a,n): return [st(p) for p in u('<%dI'%n,r(a,4*n))]
ck('NAMES',names(T,'NAMES'),ptrs(0x541a4,150)); ck('MOD_NAMES',names(G,'MOD_NAMES'),ptrs(0x54a38,54))
w=[x.replace('\\u{a0}','\xa0') for x in names(G,'WEAPON_NAMES')]; ck('WEAPON_NAMES %d'%len(w),w,ptrs(0x54b10,len(w)))
g='crates/syn-menu/src/gear.rs'
K='crates/syn-engine/src/tables.rs'
ck('has_bar',field(K,'KINDS','has_bar'),[bool(x) for x in r(0x5a69a,20)])
ck('reload_price',field(K,'KINDS','reload_price'),u('<20H',r(0x5a712,40))); ck('full',field(K,'KINDS','full'),u('<20h',r(0x5a73a,40)))
ck('PLACES team',arr(g,'PLACES'),[x for n in range(24) for x in u('<4HBB',r(0x5b5b0+10*n,10))])
ck('MISSION',arr('crates/syn-engine/src/newgame.rs','MISSION'),[r(0x5b060+19*n+0x11,1)[0] for n in range(50)])
ck('NEIGHBOURS',re.findall(r'\d+',re.search(r'const NEIGHBOURS[^=]*= \[(.*?)\n\];',open(SRC+'crates/syn-engine/src/calendar.rs').read(),re.S).group(1)),[str(x) for n in range(50) for x in r(0x5b069+19*n,8)])
ck('MOD_WORDS',names(G,'MOD_WORDS'),ptrs(0x54960,54))
m=re.search(r'const AGENT_NAMES[^=]*= \[(.*?)\];',G,re.S).group(1); a=re.findall(r'"([^"]*)"',m)
ck('AGENT_NAMES %d'%len(a),a,ptrs(0x5b844,len(a)))
m=re.search(r'const BODIES[^=]*= \[(.*?)\n\];',G,re.S).group(1)
ck('BODIES',[int(x) for x in re.findall(r'\d+',m)],u('<42H',r(0x5b55c,84)))

V='crates/syn-menu/src/saves.rs'; m=re.search(r'\[(\d+), (\d+) \+ (\d+) \* n, (\d+), (\d+) \+ \3 \* n\]',open(SRC+V).read()); x0,y0,by,x1,y1=(int(m.group(k)) for k in range(1,6))
ck('PLACES saves',[x for n in range(10) for x in (x0,y0+by*n,x1,y1+by*n,n,0)]+[0x1F4,0x15A,0x274,0x174,10,1]+arr(V,'LOAD')+[11,0]+arr(V,'SAVE')+[12,0,0,0,0,0,13,0],[x for n in range(14) for x in u('<4HBB',r(0x5b77c+10*n,10))])
ck('LEFT_OUT',arr(E,'LEFT_OUT'),[n for n in range(20) if W[n][0]==0xFE])

# ---- the words and the corners
CODE, DATA, END = 0x10000, 0x50000, 0x63E60
image = da.im.read(DATA, END - DATA)
code_bytes = da.im.read(CODE, 0x3FDF4)


def compared(r):
    """Whether the four numbers are operands close to each other in the code."""
    # (One below 0x80 is an operand of a byte.)
    big = struct.pack("<H", max(r))
    at = code_bytes.find(big)
    while at >= 0:
        near = code_bytes[max(0, at - 0x90):at + 0x90]
        if all(struct.pack("<B" if v < 0x80 else "<H", v) in near for v in r):
            return True
        at = code_bytes.find(big, at + 1)
    return False


corners = 0
for path in sorted(glob.glob(HERE + "/../crates/syn-menu/src/*.rs")):
    code = open(path, encoding="utf-8").read().split("#[cfg(test)]")[0]
    name = os.path.basename(path)
    for m in re.finditer(r"\[((?:\s*(?:0x[0-9a-fA-F]+|\d+)\s*,){3}\s*(?:0x[0-9a-fA-F]+|\d+))\s*,?\s*\]", code):
        r = [int(v, 0) for v in m.group(1).split(",")]
        if not (r[0] < r[2] <= 640 and r[1] < r[3] <= 400):
            continue
        corners += 1
        if struct.pack("<4H", *r) not in image and not compared(r):
            print(f"{name}: corners neither in a table nor compared with in the code: {[hex(v) for v in r]}")
print(f"{corners} corners")
sys.exit(failed != 0)
