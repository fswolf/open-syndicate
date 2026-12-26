#!/usr/bin/env python3
"""dossave.py: the original's load and save screen, and its files, set
beside ours.

The original has to stand at its main menu in re/dosmem.py's DOSBox (the
title and a key), just started, with an empty C:\\SYND\\SAVE (the data disk: SAVE2); it is given
real keys (re/dos-x.sh), for its letters come from the machine's own
keyboard routine. The same is done to `syndump menu`; the page is compared
in every state, and all a saved game holds: read out of the original's
memory where 0x38420 would write it from, and in the files both write.

    [DOSGAME=revolt] SYNDICATE_DATA=... DOS_C=... python3 re/dossave.py [pages | cheats | missions | load FILE...]

DOS_C is the directory DOSBox has for C:. With `load` each file, whoever
wrote it, is loaded by both; with `cheats` the names are written into the
original's memory and the screen left by MENU; with `missions` a game is
loaded, two missions of it are played, and it is saved again.
"""
import os, shutil, struct, subprocess, sys, time

import dosmap
from dosmap import click, g, mouse
from dosmem import REVOLT

HERE = os.path.dirname(os.path.abspath(__file__))
THEIRS = os.path.join(os.environ.get("DOS_C", "/home/claude/dos"), "synd", "save2" if REVOLT else "save")
OURS = "/tmp/save-ours"
IN = f"title saves {OURS}".split() + dosmap.LANG + "d 1 1 u p p m 320 200 p".split()
ops = []
KEYS = {"End": 0x4F, "Home": 0x47, "Left": 0x4B, "Right": 0x4D, "Delete": 0x53, "BackSpace": 0x0E, "Return": 0x1C}
PIECES = ((0x5E49C, 8 * 1047), (0x5539C, 500), (0x57BF4, 20 * 501), (0x55780, 18 * 491), (0x55594, 489), (0x60AA4, 4))
PARTS = ("players", "map", "to carry", "to build in", "research", "places")
if REVOLT:
    # The data disk's own addresses, in the order it writes them.
    PIECES = ((0x652E4, 4), (0x73C1C, 0x2595), (0x6536C, 0x1F4), (0x67BC4, 0x2724), (0x65750, 0x2286), (0x65564, 0x1E9),
              (0x6CB40, 0x2724), (0x6A6CC, 0x2286), (0x6A4E0, 0x1E9), (0x73B88, 4))
    PARTS = ("network", "players", "map", "to carry", "to build in", "research", "to carry in a network game",
             "to build in there", "research there", "places")


def fnv(d):
    """A page's number in crates/syn-menu/tests/real_data.rs."""
    h = 0xCBF29CE484222325
    for b in d:
        h = (h ^ b) * 0x100000001B3 & (1 << 64) - 1
    return h


def ours(*more):
    shutil.rmtree(OURS, ignore_errors=True)
    shutil.copytree("/tmp/save-before", OURS)
    subprocess.run([dosmap.ROOT + "/target/release/syndump", "menu", dosmap.DATA, "/tmp/save.bin"] + IN + ops + list(more),
                   stdout=subprocess.DEVNULL, check=True)
    return open("/tmp/save.bin", "rb").read()[:64000]


# The data disk's load and save screen begins with a slip of its own (0x27EC4: the
# number of a place taken from a register nobody has set), which writes a 2 as a
# dword somewhere beyond its stack: in this DOSBox into the page shown.
STRAY = slice(46464, 46468)


def but_stray(page, ours):
    if REVOLT and page[STRAY] == bytes([2, 0, 0, 0]):
        return page[:STRAY.start] + ours[STRAY] + page[STRAY.stop:]
    return page


def see(label, readings=100, cursor=False):
    """With a cursor ours is made in both its colours."""
    pages = {ours(): 0}
    if cursor:
        for more in range(1, 9):
            pages.setdefault(ours(*["p"] * more), more)
    time.sleep(0.3)
    same, best = {}, 64001
    for _ in range(readings):
        p = but_stray(g.behind(0x55368, 64000), next(iter(pages)))
        if p in pages:
            same[pages[p]] = same.get(pages[p], 0) + 1
        else:
            best = min(best, *(sum(a != b for a, b in zip(p, o)) for o in pages)) if not same else best
        time.sleep(0.011)
    print(f"{label}: {sum(same.values())} of {readings} readings the same as ours"
          f" ({', '.join(f'{fnv(p):#x}' for p, n in pages.items() if n in same)})"
          + (f"; {best} bytes off at best" if not same else ""), flush=True)


def differences(a, b, label):
    off = [i for i in range(max(len(a), len(b))) if a[i:i + 1] != b[i:i + 1]]
    where, at = {}, 20
    for part, (_, n) in zip(PARTS, PIECES):
        here = [i - at for i in off if at <= i < at + n]
        if here:
            where[part] = [hex(i) for i in here[:12]]
        at += n
    print(f"  {label}: {len(off)} of {len(a)} bytes different {where or ''}", flush=True)
    return off


def memory():
    """All a saved game holds, out of the original in one moment."""
    if REVOLT:
        return bytes(20) + b"".join(g.pieces(PIECES))
    lo = min(a for a, _ in PIECES)
    b = g.read(lo, 0x60AA8 - lo)
    return bytes(20) + b"".join(b[a - lo:a - lo + n] for a, n in PIECES)


def held(label):
    ours("record", "/tmp/save-record.bin")
    return differences(memory(), open("/tmp/save-record.bin", "rb").read(), label)


def files(label):
    for n in range(10):
        a, b = os.path.join(THEIRS, f"{n:02}.GAM"), os.path.join(OURS, f"{n:02}.gam")
        if os.path.exists(a) or os.path.exists(b):
            a, b = (open(f, "rb").read() if os.path.exists(f) else b"" for f in (a, b))
            print("  ", a[:20], end="")
            differences(a, b, f"{label}, file {n:02}")


def left(x, y):
    mouse(x, y)
    click(x, y)
    time.sleep(0.4)
    ops.extend(f"m {x} {y} d {x} {y} u p p".split())


def at(x, y):
    mouse(x, y)
    time.sleep(0.3)
    ops.extend(f"m {x} {y} p".split())


def keys(*names):
    """Keys by their X names, one after the other, really pressed."""
    for k in names:
        subprocess.run([os.path.join(HERE, "dos-x.sh"), "key", k], check=True)
        if k in KEYS:
            ops.extend(f"k {KEYS[k]} p k {KEYS[k] | 0x80} p".split())
        else:
            ops.extend(["t", {"space": " ", "period": "."}.get(k, k), "p"])
    time.sleep(0.2)


def with_ctrl(key):
    """A key with Ctrl, as the game sees it. (Ctrl and Backspace pressed is a
    letter too, 0x7F, and it is chance which of the two the original's pass
    sees first: most times the letter is what is left at the front.)"""
    g.poke([(0x5E284 + 0x1D, b"\1"), (0x5537E, bytes([key]))])
    time.sleep(0.3)
    g.write(0x5E284 + 0x1D, b"\0")
    ops.extend(f"k 0x1d k {key} p k {key | 0x80} k 0x9d p".split())


def film(name):
    while not g.read(0x5BDFC, 20).startswith(b"data/" + name):
        time.sleep(0.1)
    time.sleep(6)


def enter():
    """From the main menu, by its third line."""
    click(320, 208)
    film(b"mlosa.")
    ops.extend("d 320 208 u p p".split())


def begin():
    """What is in the original's directory is in ours."""
    shutil.rmtree("/tmp/save-before", ignore_errors=True)
    os.makedirs("/tmp/save-before")
    for f in os.listdir(THEIRS):
        shutil.copy(os.path.join(THEIRS, f), "/tmp/save-before/" + f.lower())
    mouse(320, 200)


MENU = b"multiopt." if REVOLT else b"moption."


def back():
    film(MENU)
    ops.extend(["p", "p"])


def money(n):
    g.write(0x5E49C, struct.pack("<I", n))
    ops.extend(["money", str(n)])


def pages():
    enter()
    see("as come into")
    for x, y, what in ((96, 359, "LOAD"), (198, 359, "SAVE"), (560, 359, "MENU")):
        at(x, y)
        see("the mouse on " + what)
    left(300, 160)
    see("the third place picked", cursor=True)
    keys("End", "BackSpace", "BackSpace", "a", "b", "space", "1", "Left", "Left", "x", "Home", "Delete", "z")
    see("typed into", cursor=True)
    keys("End", *"qwertyuiopasdfghjk")
    see("typed full", cursor=True)
    keys("Home", "Right", "Right", "Right")
    with_ctrl(0x0E)
    keys("Right", "Delete")
    see("the first letters gone at once", cursor=True)
    with_ctrl(0x53)
    see("and the last", cursor=True)
    keys("n", "o", "Return", "m")
    see("done with Enter")
    left(300, 300)
    left(300, 160)
    keys("9")
    see("picked again", cursor=True)
    left(300, 330)
    keys("Delete", "Delete", "Delete", "Delete", "Delete", "t", "e", "n")
    see("the tenth", cursor=True)
    money(123457)
    left(198, 359)
    back()
    see("back in the main menu")
    held("held after saving")
    files("saved")
    enter()
    see("come into again")
    left(300, 110)
    left(96, 359)
    back()
    held("an empty place loaded")
    enter()
    left(560, 359)
    back()
    held("left by MENU")


def names(company, person):
    g.write(0x5E49C + 0x23, company.encode() + b"\0")
    g.write(0x5E49C + 0x11, person.encode() + b"\0")
    ops.extend(["called", company, person])


def cheats():
    for company, person in (("Nuk Them", "x"), ("a", "WATCH THE CLOCK"),
                            ("JOLLY WOLLY" if REVOLT else "DO IT AGAIN", "ROB A BANK"),
                            ("TO THE TOP", ""), ("", "cooper team"), ("", "")):
        enter()
        names(company, person)
        left(560, 359)
        back()
        flags = [g.read(a, 1)[0] for a in (0x5539A, 0x60B52, 0x60B48, 0x60B43)]
        print(f"{company!r}, {person!r}: open, fast, C, rich {flags};"
              f" random numbers {struct.unpack('<H', g.read(0x80108, 2))[0]:04X}")
        held("after it")
        out = subprocess.run([dosmap.ROOT + "/target/release/syndump", "menu", dosmap.DATA, "/tmp/save.bin"] + IN + ops + ["g"],
                             capture_output=True, text=True, check=True).stdout
        print("  ours:", [l for l in out.split("\n") if l.startswith("count")][-1])


def load(paths):
    """(Ours is run from the start for each, so each has a place of its own.)"""
    for n, path in enumerate(paths):
        shutil.copy(path, os.path.join(THEIRS, f"{n:02}.GAM"))
        shutil.copy(path, f"/tmp/save-before/{n:02}.gam")
    for n, path in enumerate(paths):
        enter()
        left(300, 110 + 24 * n)
        see(f"{path} picked", cursor=True)
        left(96, 359)
        back()
        held("loaded")
        differences(bytes(20) + open(path, "rb").read()[20:], memory(), "the file and the original's memory after it")
        # A new game over it (F4), and the map of the game loaded again.
        g.poke([(0x5E284 + 0x3E, b"\1"), (0x5537E, b"\x3e")])
        time.sleep(0.2)
        g.poke([(0x5E284 + 0x3E, b"\0"), (0x5537E, b"\xbe")])
        time.sleep(8)
        ops.extend("k 0x3e p k 0xbe p p".split())
        held("a new game after it")
        enter()
        left(300, 110 + 24 * n)
        left(96, 359)
        back()
        tap(0x3C, b"mmap.")
        dosmap.compare([], "its world map", come_in=IN + ops, days=False)
        tap(0x01, MENU)


def tap(scan, name):
    """A key's bytes written, till the next screen's animation is asked for."""
    while not g.read(0x5BDFC, 20).startswith(b"data/" + name):
        g.poke([(0x5E284 + scan, b"\1"), (0x5537E, bytes([scan]))])
        time.sleep(0.2)
        g.poke([(0x5E284 + scan, b"\0"), (0x5537E, bytes([scan | 0x80]))])
        time.sleep(1)
    time.sleep(6)
    dosmap.count(40)
    ops.extend(f"k {scan} p k {scan | 0x80} p count 40 p".split())


def into_mission():
    """From the world map into the picked territory's mission, five passes on."""
    tap(0x1C, b"mbrief.")
    tap(0x1C, b"mselect.")
    g.write(0x60A9C, bytes(4))
    while g.read(0x60A9C, 4) == bytes(4):
        dosmap.count(40)
        click(80, 359)
        time.sleep(0.3)
    counted = struct.unpack("<I", g.read(0x5E4A0, 4))[0]
    ops.extend(f"d 80 359 u p p p count {counted}".split())
    while not g.read(0x60AFC, 1)[0] & 1 or struct.unpack("<I", g.read(0x60B06, 4))[0] < 5:
        time.sleep(0.05)


def mission_left():
    """Into the mission, the copies set beside ours, and out of it by Escape
    to the debriefing."""
    into_mission()
    for wait in (0, 4):
        time.sleep(wait)
        ticks = same_tick(*g.moment())
    g.poke([(0x60AFC, b"\1"), (0x5E285, b"\1")])
    time.sleep(0.8)
    ticks = same_tick(*g.moment())
    ops.extend(["mission", str(ticks), "/tmp/save-mission.txt", "end", str(g.read(0x60AFC, 1)[0] & 0xF)])
    film(b"mdebrief")
    ops.extend(["p", "p"])


def played(territory, x, y):
    """A mission gone to, looked at, given up with Escape, and the game as
    it is then."""
    tap(0x3C, b"mmap.")
    left(x, y)
    assert g.read(0x55030, 1)[0] == territory, "another territory was picked"
    mission_left()
    held(f"after the mission of territory {territory}")
    tap(0x01, MENU)
    r = [memory()[20 + 1047 * p + 0x11D:][:40].hex() for p in range(8)]
    print("   the first of each computer player's agents:", *r[1:], sep="\n    ")


def same_tick(copy, now, again=8):
    """Ours run to the tick of a copy of the original's mission, by the
    random numbers, and set beside it. (A copy of the middle of a tick can have
    numbers no tick ends with: then another is taken.)"""
    counted = struct.unpack_from("<I", now, 525)[0]
    for ticks in range(max(counted - 1, 0), counted + 5):
        ours("mission", str(ticks), "/tmp/save-mission.txt")
        if open("/tmp/save-mission.txt").read().split(",")[1] == str(struct.unpack_from("<H", copy)[0]):
            break
    else:
        print(f"    no tick of ours about {counted} has the copy's random numbers, {struct.unpack_from('<H', copy)[0]}", flush=True)
        if not again:
            sys.exit(1)
        return same_tick(*g.moment(), again - 1)
    open("/tmp/save-mission.bin", "wb").write(copy)
    out = subprocess.run([sys.executable, HERE + "/dosdiff.py", "/tmp/save-mission.bin", "/tmp/save-mission.txt"],
                         capture_output=True, text=True).stdout.strip().split("\n")
    print("  in the mission:", *out[1:8], sep="\n    ", flush=True)
    return ticks


def missions():
    """The computer players' agents keep what one mission gave them: that of
    territory 31 a time bomb each, which those of territory 7 have still. A
    game under a name that opens every territory is loaded for it."""
    ours("called", "NUK THEM", "ME", *f"d 320 208 u p p d 300 250 u p p k 0x4f p k 0xcf p t X p d 198 359 u p p p".split())
    for where in (THEIRS + "/06.GAM", "/tmp/save-before/06.gam"):
        shutil.copy(OURS + "/06.gam", where)
    enter()
    left(300, 250)
    left(96, 359)
    back()
    held("the game loaded")
    played(31, 466, 142)
    played(7, 526, 52)
    enter()
    left(300, 280)
    left(198, 359)
    back()
    held("saved")
    files("saved")


if __name__ == "__main__":
    begin()
    what = sys.argv[1] if len(sys.argv) > 1 else "pages"
    {"pages": pages, "cheats": cheats, "missions": missions, "load": lambda: load(sys.argv[2:])}[what]()
