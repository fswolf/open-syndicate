#!/usr/bin/env python3
"""A recording that begins with a mission's first pass.

  dosfirst.py NAME      (start it, then accept the team: `dos-start.sh go`'s second click)

Waits for the mission to run (the outcome byte 0x60AFC = 1) and for its first pass to
have been drawn (the blink's count 0x60B46 = 1), then records 60 looks as `doshand.py
rec NAME 60` does. `doshand.py cmp NAME` then shows the hand's first passes."""
import sys, os, time, struct
sys.path.insert(0, '/home/claude/open-syndicate/re')
import dosmem, doshand
t = doshand.Taker()
win = doshand.window()
doshand.Taker = lambda: t
doshand.window = lambda: win
g = t.g
mem = open(f"/proc/{g.pid}/mem", "rb", 0)
def rd(a, n):
    mem.seek(g.host(a)); return mem.read(n)
t0 = time.time()
# The mission runs and the hand has not yet been called a second time: the pass count
# (the buffer's third word) is counted by the hand from the second pass.
while time.time() - t0 < 30:
    if rd(0x60AFC, 1)[0] == 1 and rd(0x60B46, 1)[0] >= 1:
        break
else:
    sys.exit("the mission did not start")
doshand.rec(sys.argv[1], 60, [])
