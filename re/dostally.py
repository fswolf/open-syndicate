#!/usr/bin/env python3
"""dostally.py: what the original counts for the debriefing (0x60AF4 to
0x60B02: the dead by kind, the shots, the hits) set beside ours.

The original has to be in mission 1, just begun. The team is made hard to
kill, some of the people another kind, and the team is sent among them and
made to fire. Each order is given in the moment of a copy of the mission
buffer; ours goes on from the copy (`syndump resume`, SYNDUMP_TALLIES), and
every reading of the counts is compared with ours at the tick with the same
random numbers.

    SYNDICATE_DATA=... python3 re/dostally.py [beams]
"""
import os, signal, struct, subprocess, sys, time

import dosmem

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DATA = os.environ["SYNDICATE_DATA"]
g = dosmem.Game()


def counts():
    """The random numbers and the counts, of one moment."""
    os.kill(g.pid, signal.SIGSTOP)
    try:
        time.sleep(0.01)
        with open(f"/proc/{g.pid}/mem", "rb", 0) as mem:
            mem.seek(g.host(0x80108))
            rng = struct.unpack("<H", mem.read(2))[0]
            mem.seek(g.host(0x60AF4))
            b = mem.read(18)
    finally:
        os.kill(g.pid, signal.SIGCONT)
    civ, police, guards, criminals, enemies, _, own = b[:7]
    hits, shots = struct.unpack_from("<II", b, 10)
    return rng, (civ, police, guards, criminals, enemies, own, shots, hits)


def person(n):
    return 0x88110 + 92 * n


def place(n):
    return struct.unpack("<hhh", g.read(person(n) + 4, 6))


def segment(what, code, at, seconds, pokes=()):
    _, before = counts()
    copy = g.order(0, code, *[v & 0xFFFF for v in at], pokes)
    open("/tmp/tally.bin", "wb").write(copy)
    open("/tmp/tally.bin.world", "wb").write(g.last_world)
    seen, end = {}, time.time() + seconds
    while time.time() < end:
        rng, c = counts()
        seen.setdefault(rng, []).append(c)
        time.sleep(0.05)
    r = subprocess.run([ROOT + "/target/release/syndump", "resume", DATA, "/tmp/tally.bin", str(int(seconds * 11)),
                        "0", "0", str(code)] + [str(v & 0xFFFF) for v in at],
                       env=dict(os.environ, SYNDUMP_TALLIES="1"), capture_output=True, text=True, check=True)
    ours = {}
    for l in r.stdout.split("\n"):
        if l.startswith("tally "):
            _, tick, rng, *c = map(str, l.split())
            ours.setdefault(int(rng), tuple(map(int, c)))
    same = differ = 0
    for rng, readings in seen.items():
        if rng not in ours:
            continue
        for c in readings:
            delta = tuple(a - b for a, b in zip(c, before))
            if delta == ours[rng]:
                same += 1
            else:
                differ += 1
                if differ < 4:
                    print("  ", rng, "original", delta, "ours", ours[rng])
    known = sum(r in ours for r in seen)
    print(f"{what}: {len(seen)} ticks read, {known} of them ours by the random numbers;"
          f" {same} readings the same, {differ} not; now {counts()[1]}")


if __name__ == "__main__":
    kinds = {8: 1, 9: 8, 10: 4, 11: 0x10, 12: 2, 13: 1}
    pokes = [(person(n) + 0x14, struct.pack("<h", 3000)) for n in range(4)]
    beams = sys.argv[1:] == ["beams"]
    if beams:
        # The team's weapons made type 7, with beams to spare.
        for n in range(4):
            gun = 0x8810E + struct.unpack("<H", g.read(person(n) + 0x3A, 2))[0]
            pokes += [(gun + 0x19, b"\7"), (gun + 0x14, struct.pack("<h", 90))]
    pokes += [(person(n) + 0x1C, struct.pack("<H", k)) for n, k in kinds.items()]
    segment("the team sent to the guard 11", 0x23, place(11), 16, pokes)
    segment("everything out", 0x31, (0, 0, 0), 8)
    for n in (11, 12) if beams else (11, 10, 13, 9, 8, 12):
        segment(f"to {n}", 0x23, place(n), 25 if n == 12 else 12)
        for k in range(3):
            segment(f"at {n}", 0x28, tuple(a + b for a, b in zip(place(n), (0, 0, 0x80))), 2)
