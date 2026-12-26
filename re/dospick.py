#!/usr/bin/env python3
"""The point of the map under the mouse (0x11EA0) in the running original
against the engine's `pick.rs`.
  dospick.py rec OUT N [SEED]   N places of the mouse on the map part of the
        screen, at random: for each the view (0x80000, 0x80002), the mouse,
        the piece word before (0x60B18) and what 0x11EA0 left (0x60B20,
        0x60B1E, 0x60B1C, 0x60B18, 0x60B0E), a line each, appended to OUT
  dospick.py cmp OUT MAPnn.DAT  the same places through `syndump pick`
Needs SYNDICATE_DATA; SYNDUMP names the syndump binary."""
import os, random, struct, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import dosmem, doshand

def rec(out, n, seed):
    g = dosmem.Game()
    win = doshand.window()
    rnd = random.Random(seed)
    w = lambda a: struct.unpack("<h", g.read(a, 2))[0]
    with open(out, "a") as f:
        before = w(0x60B18)
        for _ in range(n):
            mx, my = rnd.randrange(0x80, 640), rnd.randrange(0, 400)
            doshand.x("mousemove", "--window", win, mx + 1, round(my * 1.2) + 1)
            time.sleep(0.3)
            d = g.read(0x60B0E, 0x14)   # 0x60B0E..0x60B21, one moment
            ground, piece, z, y, x = (struct.unpack_from("<h", d, o)[0] for o in (0, 0xA, 0xE, 0x10, 0x12))
            view = struct.unpack("<hh", g.read(0x80000, 4))
            mouse = struct.unpack("<HH", g.read(0x55390, 4))
            f.write(f"{view[0]} {view[1]} {mouse[0]} {mouse[1]} {before} {x} {y} {z} {piece} {ground}\n")
            before = piece

def cmp(out, mapfile):
    rows = [l.split() for l in open(out)]
    S = os.environ.get("SYNDUMP", "target/release/syndump")
    got = subprocess.run([S, "pick", os.environ["SYNDICATE_DATA"], mapfile], capture_output=True, text=True,
                         input="".join(" ".join(r[:5]) + "\n" for r in rows))
    if got.returncode:
        sys.exit(got.stderr)
    same = 0
    for r, mine in zip(rows, got.stdout.splitlines()):
        if r[5:] == mine.split():
            same += 1
        elif same + 8 > rows.index(r):
            print("view", r[0], r[1], "mouse", r[2], r[3], "piece before", r[4], "original", r[5:], "engine", mine.split())
    print(f"{out}: {same} of {len(rows)} places the same (point, piece and ground word)")

if __name__ == "__main__":
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    if sys.argv[1] == "rec":
        rec(sys.argv[2], int(sys.argv[3]), int(sys.argv[4]) if len(sys.argv) > 4 else 1)
    else:
        cmp(sys.argv[2], sys.argv[3])
