#!/usr/bin/env python3
"""Compare a dump of the original's mission buffer (dosmem.py dump) with the engine.

  dosdiff.py DUMP SNAPSHOT [BEFORE]     SNAPSHOT is the output of `syndump snapshot`

Prints the tick line of both, then per table how many records agree in every
compared field, and the first differences. With BEFORE, the engine's state a tick
earlier, a last line tells whether the dump is one of the middle of that tick: the
random number drawn, and every field that differs still what it was before - but
for one record, the one the program was working on.
"""
import struct, sys
from collections import Counter

TABLES = [("people", 2, 256, 92), ("cars", 23554, 64, 42), ("statics", 26242, 400, 30),
          ("weapons", 38242, 512, 36), ("effects", 56674, 256, 30)]
FIELDS = ["x", "y", "z", "flags", "frame", "anim", "state", "facing", "health"]
# People only, after FIELDS: (name, offset, struct code).
MORE = [("in hand", 0x44, "H"), ("object", 0x2C, "H"), ("target x", 0x2E, "h"), ("target y", 0x30, "h"),
        ("target z", 0x32, "h"), ("after", 0x58, "B"), ("level 1 now", 0x48, "B"), ("level 1 aim", 0x49, "B"),
        ("level 2 now", 0x4C, "B"), ("level 2 aim", 0x4D, "B"), ("level 3 now", 0x50, "B"),
        ("level 3 aim", 0x51, "B"), ("+0x42", 0x42, "H"), ("+0x2A", 0x2A, "H"), ("firing", 0x46, "B"),
        ("speed", 0x54, "B"), ("weapon", 0x3A, "H"), ("kind", 0x1C, "H"), ("leader", 0x20, "H"),
        ("vehicle", 0x24, "H")]
NAMES = FIELDS + [m[0] for m in MORE]
BASE = 0x8006  # file offset of pointer 0 (0x8810E - 0x80108)


def records(d):
    out = {}
    for name, start, count, size in TABLES:
        for i in range(count):
            ptr = start + i * size
            r = d[BASE + ptr : BASE + ptr + size]
            if r[0x18] == 0:
                continue
            x, y, z, flags = struct.unpack_from("<hhhH", r, 4)
            frame, anim = struct.unpack_from("<HH", r, 0x10)
            health = struct.unpack_from("<h", r, 0x14)[0]
            more = tuple(struct.unpack_from("<" + c, r, o)[0] for _, o, c in MORE) if name == "people" else ()
            out[ptr] = (name, i, (x, y, z, flags, frame, anim, r[0x19], r[0x1A], health) + more)
    return out


def read(path):
    """The engine's records of a snapshot, and its first line."""
    first, *rest = open(path).read().split("\n")
    rows = [[int(x) for x in l.split(",")] for l in rest if l]
    return first, {v[0]: tuple(v[1:]) for v in rows}


def halfway(dos, engine, before):
    """How many records have something that is neither as after the tick nor as before it."""
    neither = 0
    for ptr in set(dos) | set(engine):
        theirs = dos[ptr][2] if ptr in dos else None
        after, was = engine.get(ptr), before.get(ptr)
        if None in (theirs, after, was):
            neither += theirs not in (after, was)
        else:
            neither += any(t not in (a, w) for t, a, w in zip(theirs, after, was))
    return neither


def main():
    d = open(sys.argv[1], "rb").read()
    first, engine = read(sys.argv[2])
    seed = struct.unpack_from("<H", d, 0)[0]
    wx, wy = struct.unpack_from("<hh", d, 0x1BB68)
    print(f"original: rng {seed} wind ({wx},{wy}) heading {d[0x1BB70]}")
    tick, rng, ex, ey, eh = first.split(",")
    print(f"engine:   rng {rng} wind ({ex},{ey}) heading {eh}  (tick {tick})")
    dos = records(d)
    same, differ, fields = Counter(), Counter(), Counter()
    shown = Counter()
    for ptr, (name, i, vals) in sorted(dos.items()):
        if ptr not in engine:
            differ[name] += 1
            fields[(name, "only in the original")] += 1
            if shown[name] < 6:
                shown[name] += 1
                print(f"  {name} {i}: only in the original {dict(zip(NAMES, vals))}")
            continue
        bad = [f for f, a, b in zip(NAMES, vals, engine[ptr]) if a != b]
        if bad:
            differ[name] += 1
            for f in bad:
                fields[(name, f)] += 1
            if shown[name] < 6:
                shown[name] += 1
                both = {f: (a, b) for f, a, b in zip(NAMES, vals, engine[ptr]) if a != b}
                print(f"  {name} {i}: (original, engine) {both}")
        else:
            same[name] += 1
    names = {s: n for n, s, _, _ in TABLES}
    for ptr in sorted(set(engine) - set(dos)):
        name = max((n for n, s, _, _ in TABLES if s <= ptr), key=lambda n: [s for m, s, _, _ in TABLES if m == n][0])
        differ[name] += 1
        fields[(name, "only in the engine")] += 1
    for name, *_ in TABLES:
        print(f"{name}: {same[name]} agree, {differ[name]} differ")
    for (name, f), n in sorted(fields.items()):
        print(f"  {name}.{f}: {n}")
    if len(sys.argv) > 3 and fields:
        n = halfway(dos, engine, read(sys.argv[3])[1])
        print(f"neither as before the tick nor as after it: {n} records")


if __name__ == "__main__":
    main()
