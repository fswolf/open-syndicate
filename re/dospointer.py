#!/usr/bin/env python3
"""dospointer.py PAGE UNPACKED: where the original draws its mouse pointer.
With the game stopped and the mouse at rest: the window's picture, the mouse and
the pointer's sprite (the entry at 0x55324). PAGE is a NAME.page of re/dosshot.py
taken with the same view (the background's colour numbers); UNPACKED a directory
with HPOINTER.TAB and HPOINTER.DAT unpacked (`syndump unpack-all`). Prints, for the
sprite laid a column and a row either way from (mouse - 16, mouse - 16) with its
first row left out, how many pixels of its 32 x 33 differ from the picture.
Needs ImageMagick's `import` and Pillow."""
import sys, os, signal, subprocess, time, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import dosmem
from PIL import Image
g = dosmem.Game()
time.sleep(0.4)
os.kill(g.pid, signal.SIGSTOP)
try:
    time.sleep(0.05)
    with open(f"/proc/{g.pid}/mem", "rb", 0) as mem:
        def rd(a, n):
            mem.seek(g.host(a)); return int.from_bytes(mem.read(n), "little")
        mx, my = rd(0x55390, 2), rd(0x55392, 2)
        shape = (rd(0x55324, 4) - rd(0x55308, 4)) // 6
        at = rd(0x5505C, 2), rd(0x55060, 2)
    subprocess.run(["import", "-window", "root", "/tmp/pc.png"], env=dict(os.environ, DISPLAY=":9"), check=True)
finally:
    os.kill(g.pid, signal.SIGCONT)
# The window is at (80, 100) of the root; the 640 x 400 screen 40 down in it.
im = Image.open("/tmp/pc.png").convert("RGB").crop((80, 140, 720, 540)).load()
print("mouse", mx, my, "sprite", shape, "drawn at (0x5505C, 0x55060) =", at)
page = open(sys.argv[1], "rb").read()
votes = {}
for y in range(0, 400, 3):
    for x in range(130, 640, 3):
        if abs(x - mx) > 40 or abs(y - my) > 40:
            votes.setdefault(page[y * 640 + x], {}).setdefault(im[x, y], 0)
            votes[page[y * 640 + x]][im[x, y]] += 1
pal = {k: max(v, key=v.get) for k, v in votes.items()}
tab = open(os.path.join(sys.argv[2], "HPOINTER.TAB"), "rb").read()
dat = open(os.path.join(sys.argv[2], "HPOINTER.DAT"), "rb").read()
off, w, h = struct.unpack_from("<IBB", tab, 6 * shape)
spr = {}
for r in range(h):
    for b in range(w // 8):
        m, *planes = dat[off + (r * (w // 8) + b) * 5:off + (r * (w // 8) + b) * 5 + 5]
        for k in range(8):
            bit = 0x80 >> k
            if not m & bit:
                spr[(b * 8 + k, r)] = sum(((p & bit) > 0) << n for n, p in enumerate(planes))
for dy in (-1, 0, 1):
    for dx in (-1, 0, 1):
        bad = 0
        for y in range(h):
            for x in range(w):
                X, Y = mx - 16 + x + dx, my - 16 + y + dy
                if not (0 <= X < 640 and 0 <= Y < 400):
                    continue
                c = spr.get((x, y)) if y else None
                want = pal.get(c) if c is not None else pal.get(page[Y * 640 + X])
                if want is None or max(abs(p - q) for p, q in zip(want, im[X, Y])) > 4:
                    bad += 1
        print(f"a column {dx:+}, a row {dy:+}: {bad} differing")
