#!/usr/bin/env python3
"""dosteam.py: the original's team screen set beside ours, the way
re/dosmap.py does it for the world map (see there).

The original has to stand at the team's screen of mission 1, just come
into: the title, a key, F2, Enter, Enter. At the end the agents' records,
the team's places and the money are set beside ours too.

    SYNDICATE_DATA=... python3 re/dosteam.py
"""
import struct, subprocess, time

import dosbrief, dosmap
from dosmap import click, compare, count, g, mouse, right_click

IN = dosbrief.IN + "k 0x1c p k 0x9c p p".split()
ops = []
# False to have the list of ours without touching the original.
LIVE = True


def see(label):
    if LIVE:
        compare(ops, label, come_in=IN)


def do(what, *ours):
    """Something done to the original, and the same to ours."""
    if LIVE:
        what()
        time.sleep(0.4)
    ops.extend(" ".join(ours).split())


def left(x, y):
    do(lambda: click(x, y), f"d {x} {y} u p")


def right(x, y):
    do(lambda: right_click(x, y), f"rd {x} {y} ru p")


def at(x, y):
    do(lambda: mouse(x, y), f"m {x} {y} p")


def hold(down):
    """The right button held (0x60B40)."""
    g.write(0x60B40, b"\x01" if down else b"\x00")


def run():
    """The things done, each state set beside ours."""
    see("as come into")
    at(60, 275)
    see("the mouse on TEAM")
    left(60, 275)
    at(540, 190)
    see("the roster, the mouse on its sixth line")
    left(540, 187)
    see("the sixth agent in place 1")
    left(50, 190)
    right(100, 110)
    see("place 3 picked, place 2's agent out of the team")
    left(60, 300)
    at(540, 118)
    see("MODS, the mouse on the first")
    left(540, 115)
    at(540, 330)
    see("a closer look, the mouse on PURCHASE")
    left(540, 330)
    see("bought")
    left(60, 330)
    left(540, 139)
    see("EQUIP, a closer look at the third")
    left(540, 330)
    left(540, 330)
    at(410, 320)
    see("two bought")
    left(410, 320)
    at(540, 330)
    see("the second carried thing looked at, the mouse on SELL")
    left(540, 330)
    see("sold")
    left(32, 154)
    left(60, 300)
    left(540, 115)
    left(540, 330)
    see("bought for everyone in the team")
    left(60, 330)
    # The first carried thing picked up with the right button and held.
    do(lambda: (right_click(380, 320), hold(True)), "rd 380 320 p")
    at(300, 200)
    see("a carried thing held")
    do(lambda: mouse(40, 100), "m 40 100")
    do(lambda: hold(False), "ru p")
    see("let go on place 1")


if __name__ == "__main__":
    count(20)
    time.sleep(0.5)
    run()
    theirs = g.read(0x5E5B9, 720) + g.read(0x60AA4, 4) + g.read(0x5E49C, 4)
    subprocess.run([dosmap.ROOT + "/target/release/syndump", "menu", dosmap.DATA, "/tmp/team-ours.bin"]
                   + IN + ops + ["roster", "/tmp/team-roster.bin"], stdout=subprocess.DEVNULL, check=True)
    ours = open("/tmp/team-roster.bin", "rb").read()
    different = [i for i in range(len(theirs)) if theirs[i] != ours[i]]
    print(f"agents, places and money: {len(different)} of {len(theirs)} bytes different", different[:20])
    print("money", struct.unpack("<I", theirs[-4:])[0])
