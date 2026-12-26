#!/usr/bin/env python3
"""doslab.py: the original's research screen, and its hours, set beside ours,
the way re/dosmap.py does it for the world map (see there).

The original has to stand at the team's screen of mission 1, just come into
(re/dosup.py). RESEARCH is clicked, and then the same is done to both: things
picked, begun, funded, the count of the day moved to just before an hour. The
page is compared after each, and at the end of each part everything there is
of research: prices, progress, charts, what is worked on, the hour, the money.

    SYNDICATE_DATA=... python3 re/doslab.py [mission HOUR | handin mods|equip | restart]

With `mission` work comes to its end in the team's screen instead, and more
is taken into the mission, accepted at that hour, and into the debriefing.
With `handin` an uzi and a flamer are brought home while work goes on: on
ARMS V2, whose number is the uzi's, or on the uzi. With `restart` a new game
is begun over it.
"""
import struct, subprocess, sys, time

import dosbrief, dosmap, dosmem, dosmission
from dosmap import click, count, g, mouse

IN = dosbrief.IN + "k 0x1c p k 0x9c p p".split()
ops = []


# The hour of the day; the count is put back to 40 after it at every doing,
# in both, so that no hour goes by but where it is meant to.
hour = 0
OURS = "/tmp/lab-ours.bin"


def ours(*more):
    subprocess.run([dosmap.ROOT + "/target/release/syndump", "menu", dosmap.DATA, OURS] + IN + ops + list(more),
                   stdout=subprocess.DEVNULL, check=True)
    return open(OURS, "rb").read()[:64000]


def fnv(d):
    """A page's number in crates/syn-menu/tests/real_data.rs."""
    h = 0xCBF29CE484222325
    for b in d:
        h = (h ^ b) * 0x100000001B3 & (1 << 64) - 1
    return h


def see(label, readings=120):
    page = ours()
    count(hour * 168 + 40)
    time.sleep(0.3)
    same, best = 0, (64001, b"")
    for _ in range(readings):
        p = g.behind(0x55368, 64000)
        same += p == page
        off = sum(a != b for a, b in zip(p, page)) if not same else 0
        best = min(best, (off, p))
        time.sleep(0.011)
    print(f"{label}: {same} of {readings} readings the same as ours ({fnv(page):#x})"
          + (f"; {best[0]} bytes off at best" if not same else ""), flush=True)
    if not same:
        name = "/tmp/lab-" + label.replace(" ", "_").replace(",", "")
        open(name + ".theirs", "wb").write(best[1])
        open(name + ".ours", "wb").write(page)


def do(what, *doings):
    count(hour * 168 + 40)
    what()
    time.sleep(0.5)
    ops.extend(["count", str(hour * 168 + 40)] + " ".join(doings).split())


def left(x, y):
    """A click with the mouse there, till the original has taken it."""
    def it():
        mouse(x, y)
        click(x, y)
    do(it, f"m {x} {y} d {x} {y} u p p")


def at(x, y):
    do(lambda: mouse(x, y), f"m {x} {y} p")


def hours(n):
    """As many hours gone by, each from just before it."""
    global hour
    for _ in range(n):
        to = hour * 168 + 166 if hour < 23 else 0xFC0 - 3
        count(to)
        while to <= struct.unpack("<I", g.read(0x5E4A0, 4))[0] < to + 3:
            time.sleep(0.02)
        time.sleep(0.3)
        hour = (hour + 1) % 24
        ops.extend(f"count {to} p p p p p".split())


def money(n):
    do(lambda: g.write(0x5E49C, struct.pack("<I", n)), f"money {n} p")


def theirs():
    """What `syndump menu ... research` writes, from the original in one
    moment, and the passes counted (0x60B06)."""
    b = g.read(0x53EE8, 0x60B0A - 0x53EE8)
    at = lambda a, n: b[a - 0x53EE8:a - 0x53EE8 + n]
    if dosmem.REVOLT:
        # (Not all of it lies in the same order there, so not of one moment.)
        at = g.read
    out = b""
    for n in range(20):
        r = at(0x57BF4 + 0x1F5 * n, 0x1F5)
        out += r[1:5] + r[0x11:0x13] + r[0x1F4:0x1F5] + r[0x13:0x13 + 480]
    for n in range(18):
        r = at(0x55780 + 0x1EB * n, 0x1EB)
        out += r[8:10] + r[0xA:0xA + 480]
    passes = struct.unpack("<I", at(0x60B06, 4))[0]
    return out + at(0x55594, 489) + at(0x53EE8, 1) + at(0x5E49C, 4), passes


def state(label, t=None, more=()):
    t = t or theirs()[0]
    ours(*more, "research", "/tmp/lab-research.bin")
    o = open("/tmp/lab-research.bin", "rb").read()
    assert len(t) == len(o), (len(t), len(o))
    off = [i for i in range(len(t)) if t[i] != o[i]]
    b = t[-494:]
    print(f"  {label}: research and money {len(off)} of {len(t)} bytes different {off[:12]}; money"
          f" {struct.unpack('<I', b[-4:])[0]} state {b[0]} kind {b[1]} item {b[2]}"
          f" funding {struct.unpack_from('<i', b, 3)[0]} hour {b[-5]}", flush=True)


def film(name):
    """Till a screen's animation has been asked for and played."""
    while not g.read(0x5BDFC, 20).startswith(b"data/" + name):
        time.sleep(0.1)
    time.sleep(6)


def ended(more=()):
    """The mission is over: ours run to the same tick, `more` done to it, and
    brought home."""
    copy, now = g.moment()
    outcome = str(g.read(0x60AFC, 1)[0] & 0xF)
    # (A pass at midnight has its tick and is not counted, and the pokes fall
    # anywhere in one: the random numbers say how many ticks there were.)
    for ticks in range(-1, 5):
        ticks += struct.unpack_from("<I", now, 525)[0]
        end = ["mission", str(ticks), "/tmp/lab-mission.txt", *more, "end", outcome]
        ours(*end, "world", "/tmp/lab-world.bin")
        if open("/tmp/lab-world.bin", "rb").read()[529:531] == copy[:2]:
            break
    else:
        sys.exit("no tick of ours has the original's random numbers")
    print("ended after", ticks, "ticks, outcome", outcome)
    ops.extend(end)


def mission(at_hour):
    """Work begun, done with in the team's screen, more begun, and taken into
    a mission: what each hour there does."""
    hours(5)
    left(80, 247)
    film(b"mresrch")
    ops.append("p")
    left(60, 0x56 + 2)
    left(60, 0xAA)
    money(2000000)
    for _ in range(9):
        left(60, 220)
    left(80, 359)
    film(b"mselect")
    ops.append("p")
    state("back in the team's screen")
    hours(23)
    state("an hour before the end")
    ops.append("p")
    hours(1)
    state("the end")
    hours(18)
    state("not noted till midnight")
    hours(1)
    state("midnight")
    left(80, 247)
    film(b"mresrch")
    ops.append("p")
    left(60, 0x56 + 2)
    left(60, 0xAA)
    for _ in range(9):
        left(60, 220)
    left(80, 359)
    film(b"mselect")
    ops.append("p")
    hours(at_hour - hour)
    state("more begun")
    accept()
    for _ in range(8):
        t, passes = theirs()
        state(f"in the mission, pass {passes}", t, ["mission", str(passes), "/tmp/lab-mission.txt"])
        time.sleep(5)
    # Given up with Escape: the debriefing tells of the end of research.
    g.poke([(0x60AFC, b"\1"), (0x5E285, b"\1")])
    time.sleep(0.8)
    ended()
    dosmission.screen(IN + ops)


def accept():
    """Out of the team's screen into the mission, till it runs."""
    # (Till the day of the mission is set, 0x60A9C.)
    count(hour * 168 + 40)
    while g.read(0x60A9C, 4) == b"\0\0\0\0":
        click(80, 359)
        time.sleep(0.3)
    counted = struct.unpack("<I", g.read(0x5E4A0, 4))[0]
    ops.extend(["d", "80", "359", "u", "p", "p", "p", "count", str(counted)])
    print("accepted, the count", counted, "now")
    while not g.read(0x60AFC, 1)[0] & 1 or struct.unpack("<I", g.read(0x60B06, 4))[0] < 5:
        time.sleep(0.05)


def handed_in(tab, y):
    """Work begun on a thing of a tab (290 MODS, 330 EQUIP) and line, some
    hours of it done, and a mission won with an uzi (5) and a flamer (8) in
    the team's hands: what the debriefing does with the going chart."""
    # (`spoil` makes the shotgun the uzi.)
    left(540, 139)
    left(540, 330)
    left(80, 247)
    film(b"mresrch")
    ops.append("p")
    left(60, tab)
    left(60, y)
    left(60, 0xAA)
    hours(3)
    left(80, 359)
    film(b"mselect")
    ops.append("p")
    accept()
    # Won, and Space held: the original stands (0x105E0).
    g.poke([(0x60AFC, b"\3"), (0x5E2BD, b"\1")])
    time.sleep(1)
    more = []
    dosmission.spoil(more)
    g.write(0x5E2BD, b"\0")
    time.sleep(0.8)
    ended(more)
    ops[:] = dosmission.screen(IN + ops)[len(IN):]
    # (It has moved the original's day to its hour 3, and not ours.)
    count(3 * 168 + 40)
    ops.extend(f"count {3 * 168 + 40} p p".split())
    time.sleep(0.5)
    state("after the debriefing")


def restart():
    """A new game over work that goes on: RESTART GAME of the main menu."""
    left(80, 247)
    film(b"mresrch")
    ops.append("p")
    left(60, 0x56 + 14)
    left(60, 0xAA)
    left(60, 220)
    hours(2)
    state("going")
    left(560, 359)
    film(b"multiopt" if dosmem.REVOLT else b"moption")
    ops.append("p")
    left(320, 284 if dosmem.REVOLT else 250)
    time.sleep(8)
    ops.extend(["p", "p"])
    state("after RESTART GAME")
    ours("roster", "/tmp/lab-roster.bin", "world", "/tmp/lab-world.bin")
    _, now = g.moment()
    dosmission.differences(g.read(0x5E5B9, 720) + g.read(0x60AA4, 4) + now[510:514],
                           open("/tmp/lab-roster.bin", "rb").read(), "agents, places and money")
    dosmission.differences(now, open("/tmp/lab-world.bin", "rb").read()[:529], "world map and date")


def run():
    left(80, 247)
    time.sleep(6)
    # (Ours has the film to play.)
    ops.append("p")
    at(320, 200)
    see("as come into")
    state("as come into")
    at(60, 0x56 + 14)
    see("the mouse on the second to research")
    left(60, 0x56 + 14)
    see("what it costs")
    at(60, 0xAA)
    see("the mouse on RESEARCH")
    left(60, 0xAA)
    at(320, 200)
    see("begun")
    state("begun")
    hours(3)
    at(60, 220)
    see("three hours on")
    for _ in range(9):
        left(60, 220)
    see("all the funding")
    hours(2)
    see("two hours more")
    state("two hours more")
    left(60, 300)
    left(60, 0x56 + 2)
    see("MODS, the first")
    left(60, 0xAA)
    see("begun in its stead")
    state("begun in its stead")
    left(560, 0x70 + 14)
    at(560, 0x146)
    see("a closer look on the right, the mouse on CANCEL")
    left(560, 0x146)
    for _ in range(9):
        left(60, 220)
    money(100)
    hours(1)
    see("not enough money")
    state("not enough money")
    money(2000000)
    hours(24)
    see("done")
    state("done")
    left(60, 330)
    left(60, 0x56 + 14)
    at(60, 0xC4)
    see("EQUIP, picked again, the mouse on CANCEL")
    left(60, 0xAA)
    see("taken up again")
    for _ in range(3):
        left(60, 220)
    left(60, 275)
    hours(2)
    see("two hours, funding up three and down one")
    state("the same")
    for _ in range(3):
        left(60, 275)
    see("no funding")
    def f1():
        # Down in the wait inside 0x18810 it is the table's; before, that
        # routine's own, which stands till it is up. So: until it was the one.
        for _ in range(12):
            g.write(0x5E284 + 0x3B, b"\1")
            time.sleep(0.08)
            g.write(0x5E284 + 0x3B, b"\0")
            time.sleep(0.07)
    do(f1, "w k 0x3b p k 0xbb p")
    see("F1")


if __name__ == "__main__":
    count(40)
    time.sleep(0.5)
    if sys.argv[1:2] == ["mission"]:
        mission(int(sys.argv[2]))
    elif sys.argv[1:2] == ["handin"]:
        handed_in(*{"mods": (300, 0x56 + 14), "equip": (330, 0x56 + 2)}[sys.argv[2]])
    elif sys.argv[1:] == ["restart"]:
        restart()
    else:
        run()
