#!/usr/bin/env python3
"""dosmap.py: the original's world map set beside ours.

The original has to stand at its world map (the title, a key, F2) in
re/dosmem.py's DOSBox, with nothing done there yet but waiting. Its memory
is written where a mouse would have to be moved (the mouse's place, the
click's latch, a territory's owner and mood, the count of the day), the
same is done to ours (`syndump menu ... title d 1 1 u p p m 320 200 k 0x3c
p k 0xbc p`, then a midnight for every day the original is past its first,
then the same doings), and the page the original shows (0x55368) is read
again and again.

The original's page is whole only between a pass's showing and the next
pass's start, a small part of the time, and its line of dashes is at one of
eight places; so ours is made for all eight, and a reading counts when it
is the same as one of them in all 64000 bytes. What is printed is how many
readings were, by place of the dashes.

    SYNDICATE_DATA=... python3 re/dosmap.py
"""
import os, struct, subprocess, sys, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import dosmem

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
g = dosmem.Game()
DATA = os.environ["SYNDICATE_DATA"]
# The language both are in: the original started with `/c1` or `/c2` (or GMAIN.EXE, SMAIN.EXE), DOSLANG=1 to 4 here.
LANG = ["lang", os.environ.get("DOSLANG", "0")]
IN = ["title"] + LANG + "d 1 1 u p p m 320 200 k 0x3c p k 0xbc p".split()


def mouse(x, y):
    g.write(0x55390, struct.pack("<HH", x, y))


def click(x, y):
    g.write(0x60B22, struct.pack("<HH", x, y))
    g.write(0x60B3F, b"\x01")


def right_click(x, y):
    g.write(0x60B22, struct.pack("<HH", x, y))
    g.write(0x60B3E, b"\x01")


def own(territory, owner, mood):
    g.write(0x5539C + 10 * territory, struct.pack("<hB", mood, owner))


def count(n):
    g.write(0x5E4A0, struct.pack("<I", n))


def compare(ops, label, readings=400, come_in=None, days=True):
    """`days`: whether ours still has to have the original's days gone by."""
    c = struct.unpack("<I", g.read(0x5E4A0, 4))[0]
    day = struct.unpack("<H", g.read(0x5E4A4, 2))[0]
    hour = (c + 40) // 168
    ours = {}
    for place in range(8):
        todo = (come_in or IN) + ["count", "4030", "p", "p"] * (day - 1 if days else 0) + ops
        todo += ["count", str(hour * 168 + 2)] + ["p"] * (place + 1)
        subprocess.run([ROOT + "/target/release/syndump", "menu", DATA, "/tmp/map-ours.bin"] + todo,
                       stdout=subprocess.DEVNULL, check=True)
        ours[open("/tmp/map-ours.bin", "rb").read()[:64000]] = place
    # Ours took their time: the hour again as it was.
    count(c)
    time.sleep(0.3)
    same = {}
    for _ in range(readings):
        page = g.behind(0x55368, 64000)
        if page in ours:
            same[ours[page]] = same.get(ours[page], 0) + 1
        time.sleep(0.011)
    print(f"{label}: day {day}, hour {hour}: {sum(same.values())} of {readings} readings the same as ours;"
          f" by place of the dashes {dict(sorted(same.items()))}")


if __name__ == "__main__":
    count(20)
    time.sleep(0.5)
    ops = []
    compare(ops, "as come into")
    mouse(560, 360); time.sleep(0.4); ops += "m 560 360 p".split()
    compare(ops, "the mouse on MENU")
    click(369, 141); time.sleep(0.4); ops += "d 369 141 u p".split()
    compare(ops, "territory 22 picked")
    own(22, 0, 40); time.sleep(0.4); ops += "own 22 0 40 p".split()
    compare(ops, "territory 22 the player's")
    click(438, 348); time.sleep(0.4); ops += "d 438 348 u p".split()
    right_click(376, 348); time.sleep(0.4); ops += "rd 376 348 ru p".split()
    compare(ops, "its tax up 1 and down 10")
    own(3, 0, 255); time.sleep(0.4); ops += "own 3 0 255 p".split()
    compare(ops, "territory 3 the player's and up in arms")
    click(253, 39); time.sleep(0.4); ops += "d 253 39 u p".split()
    mouse(80, 360); time.sleep(0.4); ops += "m 80 360 p".split()
    compare(ops, "it picked, the mouse on BRIEF")
