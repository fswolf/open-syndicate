#!/usr/bin/env python3
"""dosbrief.py: the original's briefing set beside ours, the way
re/dosmap.py does it for the world map (see there).

The original has to stand at the briefing of mission 1, just come into:
the title, a key, F2, Enter. What a pass of eight changes here is the
blinking of the people on the little map.

    SYNDICATE_DATA=... python3 re/dosbrief.py
"""
import time

import dosmap
from dosmap import click, compare, count, g, mouse

IN = dosmap.IN + "k 0x1c p k 0x9c p p".split()


def hold(down):
    """The left button held (0x60B41)."""
    g.write(0x60B41, b"\x01" if down else b"\x00")


def see(ops, label):
    compare(ops, label, come_in=IN)


if __name__ == "__main__":
    count(20)
    time.sleep(0.5)
    ops = []
    see(ops, "as come into")
    mouse(560, 130); time.sleep(0.4); ops += "m 560 130 p".split()
    see(ops, "the mouse on INFO")
    click(560, 130); time.sleep(0.4); ops += "d 560 130 u p".split()
    see(ops, "INFO bought")
    click(560, 180); time.sleep(0.4); ops += "d 560 180 u p".split()
    mouse(560, 180); time.sleep(0.4); ops += "m 560 180 p".split()
    see(ops, "ENHANCE bought, the mouse on it")
    mouse(480, 326); time.sleep(0.4); ops += "m 480 326 p".split()
    click(1, 1); time.sleep(0.4); ops += "d 1 1 u p".split()
    see(ops, "the next page")
    click(1, 1); time.sleep(0.4); ops += "d 1 1 u p".split()
    mouse(440, 326); time.sleep(0.4); ops += "m 440 326 p".split()
    see(ops, "the page after, the mouse on the arrow back")
    click(1, 1); time.sleep(0.4); ops += "d 1 1 u p".split()
    click(560, 180); time.sleep(0.4); ops += "d 560 180 u p".split()
    click(560, 180); time.sleep(0.4); ops += "d 560 180 u p".split()
    click(560, 130); time.sleep(0.4); ops += "d 560 130 u p".split()
    mouse(60, 360); time.sleep(0.4); ops += "m 60 360 p".split()
    see(ops, "a page back, ENHANCE twice more, INFO once, the mouse on ACCEPT")
