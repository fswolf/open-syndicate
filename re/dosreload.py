#!/usr/bin/env python3
"""dosreload.py: what re/dosteam.py leaves out of the team's screen: things
short of shots, RELOAD, the reloading of everything, not enough money, an agent
with eight things, one let go where there is no room, a dead agent, the keys.

The original has to stand at the team's screen of mission 1, just come into, as
for re/dosteam.py. What an agent carries, the money and how far research is are
written into it, and the same into ours.

    SYNDICATE_DATA=... python3 re/dosreload.py [keys]
"""
import struct, subprocess, sys, time

import dosmap, dosteam
from dosmap import DATA, ROOT, count, g, mouse
from dosteam import at, do, hold, left, ops, right, see

ROSTER, MONEY, THINGS = 0x5E5B9, 0x5E49C, 0x57BF4


def carry(agent, place, kind, shots):
    where = ROSTER + 40 * agent + 8 + 4 * place
    do(lambda: g.write(where, struct.pack("<hH", shots, kind)), f"carry {agent} {place} {kind} {shots}")


def money(n):
    do(lambda: g.write(MONEY, struct.pack("<I", n)), f"money {n}")


def known(thing, far):
    do(lambda: g.write(THINGS + 501 * thing + 0x11, struct.pack("<H", far)), f"known {thing} {far}")


def health(agent, n):
    do(lambda: g.write(ROSTER + 40 * agent + 1, struct.pack("<h", n)), f"health {agent} {n}")


def key(scan):
    def press():
        g.write(0x5E284 + scan, b"\1")
        time.sleep(0.25)
        g.write(0x5E284 + scan, b"\0")

    # (It goes down in a pass's wait, after F1 to F5 have been looked at there: so the screen has it.)
    do(press, f"w k {scan} p k {scan | 0x80} p")


def same(label):
    """The agents, the places and the money."""
    theirs = g.read(ROSTER, 720) + g.read(0x60AA4, 4) + g.read(MONEY, 4)
    file = "/tmp/reload-roster.bin"
    subprocess.run([ROOT + "/target/release/syndump", "menu", DATA, "/tmp/reload-ours.bin"] + dosteam.IN + ops
                   + ["roster", file], stdout=subprocess.DEVNULL, check=True)
    ours = open(file, "rb").read()
    different = [i for i in range(len(theirs)) if theirs[i] != ours[i]]
    n = lambda b: struct.unpack("<I", b[-4:])[0]
    print(f"  {label}: {len(different)} of {len(theirs)} bytes different {different[:12]}; money {n(theirs)}, ours {n(ours)}")


def carried(n):
    """Where the n-th carried thing is."""
    return 380 + 32 * (n % 4), 320 + 32 * (n // 4)


CLOSER = (540, 304)  # RELOAD's place


def shots():
    # Place 1's agent: a pistol with 3 of 13 shots, a shotgun with none left, a persuadertron, an uzi half
    # empty that nobody has researched.
    carry(0, 0, 2, 3)
    carry(0, 1, 4, -1)
    carry(0, 2, 1, 50)
    carry(0, 3, 5, 25)
    at(300, 200)
    see("four carried, three short of shots")
    left(*carried(0))
    see("the pistol looked at")
    at(*CLOSER)
    see("the mouse on RELOAD")
    left(*CLOSER)
    see("reloaded")
    same("one reloaded")
    left(*carried(1))
    see("the empty shotgun looked at")
    money(3)
    left(*CLOSER)
    see("no money for it")
    same("not reloaded")
    money(5000)
    left(*carried(3))
    see("the uzi, not researched: no RELOAD")
    left(*CLOSER)
    same("not reloaded either")
    left(*carried(1))
    left(*CLOSER)
    see("the shotgun reloaded")
    same("the shotgun, 24 for 12 shots")
    carry(0, 1, 4, 4)
    # Everything at once: the right button there, with something looked at.
    carry(0, 0, 2, 1)
    right(*CLOSER)
    see("everything reloaded")
    same("everything")
    known(4, 0x960)
    carry(0, 0, 2, 0)
    carry(0, 1, 4, 2)
    money(150)
    left(*carried(0))
    right(*CLOSER)
    see("everything, as far as the money goes")
    same("as far as the money goes")
    # Sold short of shots.
    known(3, 0x960)
    carry(0, 1, 4, 5)
    left(*carried(1))
    left(540, 330)
    see("sold short of shots")
    same("sold")
    # Eight things, and nothing more bought or given.
    for k in range(8):
        carry(1, k, 2, 13 - k)
    money(9000)
    left(100, 110)
    see("eight carried")
    left(60, 330)
    left(540, 115)
    left(540, 330)
    see("a ninth not bought")
    same("not bought")
    left(40, 110)
    do(lambda: (dosmap.right_click(*carried(0)), hold(True)), f"rd {carried(0)[0]} {carried(0)[1]} p")
    do(lambda: mouse(100, 110), "m 100 110")
    do(lambda: hold(False), "ru p")
    see("let go on who has no room")
    same("back where it was")


def keys():
    # By keys: the places 2 to 5, the lists F2 to F4.
    for scan, what in ((4, "place 3 by its key"), (0x3C, "TEAM by F2"), (0x3D, "MODS by F3"), (0x3E, "EQUIP by F4")):
        key(scan)
        see(what)
    # A dead agent: in no list to be picked, and nothing for sale to it.
    health(5, -1)
    health(3, -1)
    key(0x3C)
    see("two dead in the roster")
    left(540, 187)
    see("a dead one is not picked")
    left(100, 200)
    see("a dead one's place")
    key(0x3D)
    left(540, 115)
    left(540, 330)
    see("nothing built into the dead")
    same("at the end")


if __name__ == "__main__":
    count(20)
    time.sleep(0.5)
    if sys.argv[1:] != ["keys"]:
        shots()
    keys()
