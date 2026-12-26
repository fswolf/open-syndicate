#!/usr/bin/env python3
"""dosfind.py PTR [DY]: put the original's mouse on the thing with that pointer (its place on
the screen from the view, then a search about it until the game says the mouse is over it)."""
import sys, time, struct
import os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import dosmem, doshand
g = dosmem.Game()
ptr = int(sys.argv[1], 0)
def word(a): return struct.unpack('<H', g.read(a, 2))[0]
def sw(a): return struct.unpack('<h', g.read(a, 2))[0]
vx, vy = word(0x80000), word(0x80002)
rec = 0x8810E + ptr
x, y, z = sw(rec + 4) - vx * 128, sw(rec + 6) - vy * 128, sw(rec + 8)
sx, sy = ((x - y) >> 3) + 0x80, (((x + y) // 2 - z) >> 3) + 0x10
kind = g.read(rec + 0x18, 1)[0]
addr = {1: 0x60B14, 2: 0x60B12, 4: 0x60B1A}[kind]
win = doshand.window()
for dy in (int(sys.argv[2]) if len(sys.argv) > 2 else -8, -14, -4, 0, -20, 4, -26):
    for dx in (0, -4, 4, -8, 8):
        mx, my = sx + dx, sy + dy
        if not (130 <= mx < 636 and 2 <= my < 398): continue
        doshand.x("mousemove", "--window", win, mx + 1, round(my * 1.2) + 1)
        time.sleep(0.3)
        if word(addr) == ptr and (kind != 4 or (word(0x60B14) == 0 and word(0x60B12) == 0)) and (kind != 2 or word(0x60B14) == 0):
            print("on it at", mx, my); sys.exit(0)
print("not found; thing on screen at", sx, sy); sys.exit(1)
