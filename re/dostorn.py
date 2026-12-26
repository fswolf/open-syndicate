#!/usr/bin/env python3
"""Are the copies that differ just copies taken in the middle of a tick?
  SYNDICATE_DATA=... dostorn.py NAME [orders for the engine: AT PLAYER CODE A B C]...
Reads NAME.txt (what dosorder.sh / dosfollow.sh printed), NAME.bin and NAME/. For each
copy that differs, the engine is run to that tick and to the one before, and every
record of the copy is counted as equal to the engine's after the tick ("new"), before
it ("old") or neither. A line is printed only where some record is neither.
Set SYNDUMP to the syndump binary (default target/release/syndump)."""
import sys,subprocess,os,re
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); import dosdiff
name=sys.argv[1]; orders=sys.argv[2:]
D=os.environ['SYNDICATE_DATA']; S=os.environ.get('SYNDUMP','target/release/syndump')
def eng(t):
    o=subprocess.run([S,'resume',D,name+'.bin',str(t)]+orders,capture_output=True,text=True).stdout.split('\n')
    return {int(l.split(',')[0]):tuple(int(x) for x in l.split(',')[1:]) for l in o[1:] if l}
tot=[0,0]
for l in open(name+'.txt'):
    m=re.match(r'tick (\d+) = (\S+): (\d+) differ',l)
    if not m or m.group(3)=='0': continue
    t=int(m.group(1)); o={p:v[2] for p,v in dosdiff.records(open(f'{name}/{m.group(2)}','rb').read()).items()}
    a,b=eng(t-1),eng(t); new=old=neither=0
    for p in sorted(set(a)|set(b)|set(o)):
        r=o.get(p)
        if r==b.get(p): new+=1
        elif r==a.get(p): old+=1
        else: neither+=1
    tot[0]+=1; tot[1]+= neither==0
    if neither: print(t,'new',new,'old',old,'NEITHER',neither)
print(name,'differing copies',tot[0],'explained as mid-tick',tot[1])
