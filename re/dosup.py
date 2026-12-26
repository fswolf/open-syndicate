#!/usr/bin/env python3
"""dosup.py: the original, just started in DOSBox, brought to its team screen
of mission 1 — by its keys, each written into its keyboard's bytes and tried
again until the animation of the next screen has been asked for (0x5BDFC)."""
import struct, sys, time

import dosmem


def up(g, steps=(("mscrenup", 0x39), ("mmap", 0x3C), ("mbrief", 0x1C), ("mselect", 0x1C))):
    for film, scan in steps:
        while not g.read(0x5BDFC, 20).startswith(b"data/" + film.encode() + b".dat"):
            g.write(0x5537E, bytes([scan]))
            g.write(0x5E284 + scan, b"\1")
            time.sleep(0.25)
            g.write(0x5E284 + scan, b"\0")
            g.write(0x5537E, bytes([scan | 0x80]))
            time.sleep(1.2)
        time.sleep(4)


def accept(g):
    """From there into the mission."""
    while g.read(0x60A9C, 4) == b"\0\0\0\0":
        g.write(0x60B22, struct.pack("<HH", 80, 359))
        g.write(0x60B3F, b"\1")
        time.sleep(0.5)
    while struct.unpack("<I", g.read(0x60B06, 4))[0] < 5 or not g.read(0x60AFC, 1)[0] & 1:
        time.sleep(0.1)


if __name__ == "__main__":
    game = dosmem.Game()
    up(game)
    if sys.argv[1:] == ["mission"]:
        accept(game)
