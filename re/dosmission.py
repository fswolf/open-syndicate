#!/usr/bin/env python3
"""dosmission.py: a mission gone to from the original's team screen, and how
its end comes home, set beside ours (`syndump menu ... mission ... end`).

The original has to stand at the team's screen of mission 1, just come into:
the title, a key, F2, Enter, Enter. A shotgun is bought for place 1 and place
2's agent taken out of the team; the team is accepted; the mission is copied
at some of its passes; then its outcome byte is written and Space pressed.

    SYNDICATE_DATA=... python3 re/dosmission.py won|lost|dead|left|world [SECONDS|screen]

With a number of seconds the pictures after the mission are looked for, frame
by frame. With `screen` the mission's counts are written into it at its end
and two of its weapons made kinds nobody has researched; then the debriefing's
screen is compared, what it did, and the world map after it.
"""
import os, struct, subprocess, sys, time

import dosteam
from dosmap import DATA, ROOT, click, compare, count, g, mouse, right_click

HERE = os.path.dirname(os.path.abspath(__file__))
SYNDUMP = ROOT + "/target/release/syndump"


def dword(a):
    return struct.unpack("<I", g.read(a, 4))[0]


def until(do, done):
    while not done():
        do()
        time.sleep(0.5)


def key(scan, down):
    g.write(0x5E284 + scan, b"\x01" if down else b"\x00")


# A copy is taken, most likely, in the wait inside 0x18810: the tick is done
# and its pass not yet counted (0x60B06, 0 at the mission's start).


def ours(ops):
    r = subprocess.run([SYNDUMP, "menu", DATA, "/tmp/mission-ours.bin"] + ops, capture_output=True, text=True)
    if r.returncode:
        sys.exit(r.stderr)
    return r.stdout


# What is written over the counts: the dead (civilians, police, guards,
# criminals, enemies, one never counted, own), the shots, the hits.
COUNTS = (3, 1, 12, 200, 7, 0, 1), 57, 19


def spoil(ops):
    """The counts and the weapons, in the original and in ours."""
    dead, shots, hits = COUNTS
    pokes = [(0x60AF4, bytes(dead)), (0x60AFE, struct.pack("<II", hits, shots))]
    ops += ["tally"] + [str(n) for n in dead[:5] + dead[6:] + (shots, hits)]

    def link(at):
        return struct.unpack("<H", g.read(at, 2))[0]

    pistol = link(0x88110 + 0x3A)
    for ptr, kind in ((link(0x8810E + pistol + 0x1C), 5), (link(0x88110 + 2 * 92 + 0x3A), 8)):
        pokes.append((0x8810E + ptr + 0x19, bytes([kind])))
        ops += ["weapon", str(ptr), str(kind)]
    g.poke(pokes)


def screen(ops):
    """The debriefing's screen against ours; `ops` lead up to its coming."""
    while not g.read(0x5BDFC, 20).startswith(b"data/mdebrief"):
        time.sleep(0.2)
    time.sleep(5)
    for what, x, y in (("the mouse in the middle", 320, 300), ("on ACCEPT", 80, 360), ("on MENU", 560, 360)):
        mouse(x, y)
        time.sleep(0.5)
        ops += ["m", str(x), str(y), "p", "p"]
        ours(ops)
        page = open("/tmp/mission-ours.bin", "rb").read()[:64000]
        same = 0
        for _ in range(100):
            same += g.behind(0x55368, 64000) == page
            time.sleep(0.011)
        print(f"the debriefing, {what}: {same} of 100 readings the same as ours")
    out = ops + ["roster", "/tmp/roster.bin", "world", "/tmp/world.bin", "research", "/tmp/research.bin"]
    ours(out)
    copy, now = g.moment()
    things = b""
    for n in range(20):
        r = g.read(0x57BF4 + 0x1F5 * n, 0x1F5)
        things += r[1:5] + r[0x11:0x13] + r[0x1F4:] + r[0x13:0x1F3]
    differences(g.read(0x5E5B9, 720) + g.read(0x60AA4, 4) + now[510:514],
                open("/tmp/roster.bin", "rb").read(), "agents, places and money")
    differences(now + copy[:2], open("/tmp/world.bin", "rb").read(), "world map, date, random numbers")
    differences(things, open("/tmp/research.bin", "rb").read(), "prices, research, names, charts")
    mouse(320, 200)
    time.sleep(0.3)
    key(0x1C, True)
    while not g.read(0x5BDFC, 20).startswith(b"data/mmap.dat"):
        time.sleep(0.1)
    time.sleep(5)
    count(3 * 168 + 20)  # (early: midnight must not come while ours are made)
    time.sleep(0.3)
    people = 0x5539C + 10 * g.read(0x60B36, 1)[0] + 6
    ops += ["m", "320", "200", "k", "0x1c", "p", "k", "0x9c", "p", "p"]
    ours(ops + ["world", "/tmp/world.bin"])
    at = 10 * g.read(0x60B36, 1)[0] + 6
    differences(g.read(people, 4), open("/tmp/world.bin", "rb").read()[at:at + 4], "the territory's people")
    compare([], "the world map after it", come_in=ops, days=False)
    return ops


def differences(a, b, what):
    d = [i for i in range(len(a)) if a[i] != b[i]]
    print(f"{what}: {len(d)} of {len(a)} bytes different", d[:16])


if __name__ == "__main__":
    how = sys.argv[1]
    count(20)
    time.sleep(0.5)
    # (A click written while the original is inside a pass is cleared at its
    # end unseen; so each is written again until it has worked.)
    def shotgun():
        click(540, 139)  # looked at closer
        time.sleep(0.5)
        click(540, 330)  # PURCHASE

    until(shotgun, lambda: dword(0x5E49C) == 29750)
    until(lambda: right_click(100, 110), lambda: g.read(0x5E5C0 + 40, 1) == b"\0")  # place 2 out
    until(lambda: click(80, 359), lambda: dword(0x60A9C) != 0)
    dosteam.ops += "d 540 139 u p d 540 330 u p rd 100 110 ru p".split()
    counted = dword(0x5E4A0)
    ops = dosteam.IN + dosteam.ops + ["d", "80", "359", "u", "p", "p", "p", "count", str(counted)]
    print("accepted at a count of", counted)
    while not g.read(0x60AFC, 1)[0] & 1 or dword(0x60B06) < 5:
        time.sleep(0.05)
    for n in range(8):
        time.sleep(4 if n else 0)
        copy, now = g.moment()
        ticks = struct.unpack_from("<I", now, 525)[0] + 1
        open("/tmp/mission.bin", "wb").write(copy)
        # (Or its pass is counted and the next tick has not begun: the
        # random numbers say which.)
        for ticks in (ticks, ticks - 1):
            ours(ops + ["mission", str(ticks), "/tmp/mission.txt"])
            if open("/tmp/mission.txt").read().split(",")[1] == str(struct.unpack_from("<H", copy)[0]):
                break
        print(subprocess.run([sys.executable, HERE + "/dosdiff.py", "/tmp/mission.bin", "/tmp/mission.txt"],
                             capture_output=True, text=True).stdout)
        differences(now + copy[:2], open("/tmp/mission.txt.world", "rb").read(), "world map, date, random numbers")
    # The end: the outcome byte, and Space held, which the routine at 0x105E0
    # stands waiting on: the mission as the debriefing will find it. (A dead
    # roster is every one of the 18's health, and the team's in the mission.)
    outcome = {"won": 3, "world": 3, "lost": 5, "dead": 5, "left": 1}[how]
    pokes = [(0x60AFC, bytes([outcome])), (0x5E2BD if how != "left" else 0x5E285, b"\x01")]
    if how == "dead":
        pokes += [(0x5E5BA + 40 * r, b"\xff\xff") for r in range(18)]
        pokes += [(0x88110 + 92 * r + 0x14, b"\xff\xff") for r in range(4)]
    if how == "world":
        for t in range(50):
            pokes += [(0x5539C + 10 * t, b"\0\0\0")]
    if how == "world":
        ops += sum((["own", str(t), "0", "0"] for t in range(50)), [])
    g.poke(pokes)
    time.sleep(0.5)
    if how != "left":
        held, _ = g.moment()
        time.sleep(0.5)
        copy, _ = g.moment()
        assert copy == held, "the original does not stand still"
        more = []
        if sys.argv[2:] == ["screen"]:
            spoil(more)
        key(0x39, False)
        if sys.argv[2:] and not more:
            # A number of seconds: the pictures that follow, frame by frame.
            os.makedirs("/tmp/frames", exist_ok=True)
            for f in os.listdir("/tmp/frames"):
                os.remove("/tmp/frames/" + f)
            env = dict(os.environ, SYNDUMP_MENU_FRAMES="/tmp/frames")
            todo = ops + ["mission", "250", "/tmp/mission.txt"] + (["dead"] if how == "dead" else [])
            r = subprocess.Popen([SYNDUMP, "menu", DATA, "/tmp/frames.out"] + todo + ["end", str(outcome & 0xF), "p"], env=env)
            pages, end, paces = {}, time.time() + float(sys.argv[2]), []
            while time.time() < end:
                page = g.behind(0x55368, 64000)
                pages.setdefault(page, time.time())
                pace = dword(0x5BDF8)
                if not paces or paces[-1] != pace:
                    paces.append(pace)
                time.sleep(0.03)  # (each reading stops the original)
            r.wait()
            mine = [open("/tmp/frames/" + f, "rb").read() for f in sorted(os.listdir("/tmp/frames"))]
            first = 125  # what is before is the way to the mission
            mine = mine[first:]
            seen = [n for n, p in enumerate(mine) if p in pages]
            order = [pages[mine[n]] for n in seen]
            print(f"{how}: {len(seen)} of our {len(mine)} frames seen, in order: {order == sorted(order)};"
                  f" {len(pages)} different pages read; paces {paces}; missed", [n for n in range(len(mine)) if n not in seen][:40])
            sys.exit()
    time.sleep(0.8)
    # The debriefing has reckoned, and the pictures for it play.
    copy, now = g.moment()
    outcome = g.read(0x60AFC, 1)[0]
    ticks = struct.unpack_from("<I", now, 525)[0]  # (its last pass is counted)
    print(f"ended after {ticks} ticks, outcome {outcome:#x}; playing", g.read(0x5BDFC, 20).split(b"\0")[0])
    ops += ["mission", str(ticks), "/tmp/mission.txt"] + (["dead"] if how == "dead" else [])
    if how != "left":
        ops += more
    ops += ["end", str(outcome & 0xF)]
    theirs = g.read(0x5E5B9, 720) + g.read(0x60AA4, 4) + now[510:514]
    out = ours(ops + ["roster", "/tmp/roster.bin", "world", "/tmp/world.bin"])
    print(out.split("left: Mission")[1])
    differences(theirs, open("/tmp/roster.bin", "rb").read(), "agents, places and money")
    differences(now + copy[:2], open("/tmp/world.bin", "rb").read(), "world map, date, random numbers")
    if sys.argv[2:] == ["screen"]:
        screen(ops)
