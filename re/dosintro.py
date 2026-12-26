#!/usr/bin/env python3
"""dosintro.py DIR [SECONDS]: with INTRO.EXE playing in DOSBox, read its frame
number, its page and its colours
as fast as can be until the film is over, and set each reading beside
DIR/<frame>.bin, which `syndump intro` wrote. A reading taken while a frame is
being drawn is like neither the one before nor the one after, so a frame
counts as the same if any reading of it is. INTRO_EXE says where the program
is (syndicate/SYNDICAT/INTRO.EXE); with DOSLANG=3 or 4 it is GINTRO.EXE or
SINTRO.EXE, which have these elsewhere."""
import os, signal, struct, sys, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import dosmem
from le import Img

# Caption 1, the table of captions, the frame's number, the page, the colours.
SIG, TABLE, FRAME, PAGE, COLOURS = {
    3: (b"STADT: NEU-HESSEN, EUROPA\0", 0x20A3C, 0x20C80, 0x212A8, 0x212B8),
    4: (b"LUGAR: NEW-HESSEN, EUROPA\0", 0x20A48, 0x20C8C, 0x212A8, 0x212B8),
}.get(dosmem.LANGUAGE, (b"CITY NAME : NEW HESSEN EUROPE\0", 0x20ED8, 0x2111C, 0x216B0, 0x21694))
p = dosmem.pid()
exe = os.environ.get("INTRO_EXE", "syndicate/SYNDICAT/INTRO.EXE")
le = bytes(Img(exe).objs[1]["mem"])  # the data object, from 0x20000
SIG_AT = 0x20000 + le.index(SIG)
mem = open(f"/proc/{p}/mem", "rb", 0)


def rd(host, n):
    mem.seek(host)
    return mem.read(n)


# Of the copies of the text the program's is the one whose table of captions
# points at it (captions 1 to 3, twelve bytes each), which gives the linear
# address the image is at, too.
def table(b):
    return [struct.unpack_from("<I", b, 12 * k)[0] for k in range(3)]


filed = table(le[TABLE - 0x20000 + 12 :])
end = time.time() + 30
base = None
while base is None:
    for b in dosmem.find_base(p, SIG, SIG_AT):
        there = table(rd(b + TABLE + 12, 36))
        if there[0] and {t - f for t, f in zip(there, filed)} == {there[0] - filed[0]}:
            base, linear = b, there[0]
    if time.time() > end:
        sys.exit("no table of captions found")
host = lambda at: base + filed[0] + at - linear
same, read, last = {}, 0, 0
end = time.time() + float(sys.argv[2] if len(sys.argv) > 2 else 200)
while time.time() < end:
    os.kill(p, signal.SIGSTOP)
    try:
        frame = struct.unpack("<H", rd(base + FRAME, 2))[0]
        page = rd(host(struct.unpack("<I", rd(base + PAGE, 4))[0]), 64000)
        colours = rd(host(struct.unpack("<I", rd(base + COLOURS, 4))[0]), 768)
    finally:
        os.kill(p, signal.SIGCONT)
    if frame < last or frame > 997:
        break
    last = frame
    if frame:
        read += 1
        f = f"{sys.argv[1]}/{frame:04}.bin"
        ours = open(f, "rb").read() if os.path.exists(f) else b""
        same[frame] = same.get(frame, False) or ours == page + colours
    if frame == 997 and same[997]:
        break
    time.sleep(0.003)
unlike = [n for n, ok in same.items() if not ok]
print(f"{read} readings of {len(same)} frames; {len(same) - len(unlike)} the same; not: {unlike}")
