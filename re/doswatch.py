#!/usr/bin/env python3
"""Watch what is outside the mission buffer: doswatch.py N
N samples 20 ms apart; a line whenever the random-number state or the outcome byte
changes: sample number, state, 0x60AFC, the 72 Hz clock 0x60AD8, the pass count."""
import sys,time,struct
import os
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); import dosmem
g=dosmem.Game(); n=int(sys.argv[1]); last=None; k=0
for _ in range(n):
    seed=struct.unpack('<H',g.read(0x80108,2))[0]; fl=g.read(0x60AFC,1)[0]; ck=struct.unpack('<I',g.read(0x60AD8,4))[0]
    cnt=struct.unpack('<I',g.read(0x5E49C+4,4))[0]
    if (seed,fl)!=last: print(k,hex(seed),'flags',fl,'clock',ck,'passcount',cnt); last=(seed,fl); k+=1
    time.sleep(0.02)
