#!/usr/bin/env python3
"""dosnetwork.py: a network game of *American Revolt* as the original's rules have
it, set beside the engine's.

    DOSGAME=revolt SYNDICATE_DATA=.../DATADISK/DATA python3 re/dosnetwork.py play DIR LEVEL COPIES KITS PLAN
    ... python3 re/dosnetwork.py compare DIR GAME9x.DAT TICKS
    ... python3 re/dosnetwork.py end DIR
    ... python3 re/dosnetwork.py scanner DIR WEAPON

There is no network in DOSBox, and no second machine; but the program looks for one
only in its driver's own bytes. It is told in memory that there is one, for its main menu to
let MULTIPLAYER GAME be gone to; the way there, the list of maps and the start are the
program's; and as the mission begins it is told that nobody is on the line (AR 0x6500E),
so that it waits for no orders. The other players' orders are written into their
records, which is where the driver would put them. So this is every rule of a mission
in a network game — but not the sending.

`play`: the original has to stand at its main menu, in re/dosmem.py's DOSBox. KITS
is a list for each player (the first is the one at the keyboard) of what its
four agents carry, as in re/dosrevolt.py; PLAN is that script's, and an order 2 of
another player is it leaving. `compare` is that script's, by SYNDUMP_NETWORK.

`end`: the original stands in such a mission. Space (or Escape, if it is not
decided) is pressed, and the player's money and agents after the debriefing's
reckoning are set beside what ours makes of the moment before (`syndump debrief`).
`scanner`: WEAPON, the scanner the player has in hand (its handle, as DIR/orders.json has
it), is given each charge from 19 to 0, and the scanner's part of the page (re/dosshot.py)
set beside ours. A page read while it is being drawn is taken again, and that is counted.
"""
import json, os, struct, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import dosmem, dosrevolt

# The players' colours on the scanner (AR 0x703E8).
SIDES = (6, 7, 14, 3, 11, 12, 13, 15)
DRIVER, SET_UP, NUMBER, PLAYERS, LINES = 0x6500E, 0x6501C, 0x65010, 0x65012, 0x72F18


def raw(g, pairs):
    """Bytes written at the addresses the program has for them, at one moment."""
    import signal

    os.kill(g.pid, signal.SIGSTOP)
    try:
        time.sleep(0.01)
        with open(f"/proc/{g.pid}/mem", "r+b", 0) as mem:
            for addr, data in pairs:
                mem.seek(g.raw(addr))
                mem.write(data)
    finally:
        os.kill(g.pid, signal.SIGCONT)


def play(out, level, copies, kits, plan):
    g = dosmem.Game()
    film = lambda: g.read(0x5BDFC, 20).split(b"\0")[0]

    def key(scan):
        g.write(0x5537E, bytes([scan]))
        g.write(0x5E284 + scan, b"\1")
        time.sleep(0.25)
        g.write(0x5E284 + scan, b"\0")
        g.write(0x5537E, bytes([scan | 0x80]))
        time.sleep(1.0)

    def until(name, scan):
        began = time.time()
        while name not in film():
            key(scan)
            if time.time() - began > 40:
                sys.exit(f"{name} does not come; {film()}")
        time.sleep(3)

    raw(g, [(DRIVER, b"\1"), (LINES, bytes(8))])
    until(b"mselect", 0x3E)
    long = dosmem.PLAYER_LEN
    for p, kit in enumerate(kits):
        for n, arms in enumerate(kit):
            carried = b"".join(struct.pack("<hH", shots, kind) for kind, shots in arms)
            g.write(0x5E5C1 + long * p + 40 * n, carried.ljust(32, b"\0"))
    # The names of the ways out begin alike; the list of maps is MMULTI.DAT.
    until(b"mmulti.dat", 0x1C)
    raw(g, [(SET_UP, b"\1"), (NUMBER, b"\0\0"), (0x64FF6, struct.pack("<H", len(kits))), (0x64FF4, bytes([level]))])
    company = lambda p: g.read(0x5E49C + long * p, 4) + g.read(0x5E5B9 + long * p, 18 * 40)
    os.makedirs(out, exist_ok=True)
    for f in os.listdir(out):
        os.remove(os.path.join(out, f))
    open(out + "/network.bin", "wb").write(b"".join(company(p) for p in range(len(kits))))
    g.write(0x60AFC, b"\0")
    key(0x1C)
    # From here on nobody is on the line.
    began = time.time()
    while not g.read(0x60AFC, 1)[0] & 1:
        raw(g, [(DRIVER, b"\0")])
        if time.time() - began > 5:
            key(0x1C)
        if time.time() - began > 40:
            sys.exit(f"the mission does not begin; {film()}")
    raw(g, [(DRIVER, b"\0")])
    copy = lambda: g.read(dosmem.MISSION, dosmem.MISSION_LEN)
    random = lambda d: struct.unpack_from("<H", d)[0]
    last, n, given = None, 0, []
    for _ in range(copies):
        if plan and n >= plan[0][0]:
            _, player, code, a, b, c = plan.pop(0)
            if isinstance(a, str):
                person, which = map(int, a[1:].split(":"))
                a = weapons(copy(), person)[which]
            words = [v & 0xFFFF for v in (a, b, c)]
            d = g.order(player, code, *words)
            given.append([random(d), player, code, *words])
        else:
            d = copy()
        if random(d) != last:
            last = random(d)
            open(f"{out}/{n:04}_{last:04x}.bin", "wb").write(d)
            n += 1
        time.sleep(0.02)
    json.dump(given, open(out + "/orders.json", "w"))
    flag, players = g.pieces([(0x762A7, 1), (PLAYERS, 2)])
    outcome, own = g.read(0x60AFC, 1)[0], g.read(0x60B16, 2)[0]
    print(n, "states; network", flag[0], "players", players[0], "outcome", outcome, "local", own, "orders", given)


def weapons(d, person):
    word = lambda ptr, at: struct.unpack_from("<H", d, 0x8006 + ptr + at)[0]
    found, ptr = [], word(2 + 92 * person, 0x3A)
    while ptr:
        found.append(ptr)
        ptr = word(ptr, 0x1C)
    return found


def end(out):
    """The mission left, and what it leaves."""
    import subprocess

    g = dosmem.Game()
    record = lambda: g.read(0x5E49C, dosmem.PLAYER_LEN)
    before, (copy, world) = record(), g.moment()
    outcome, kills = g.read(0x60AFC, 1)[0], g.read(0x60AF8, 1)[0]
    for name, data in ((".bin", copy), (".bin.world", world), (".player", before)):
        open(out + "/end" + name, "wb").write(data)
    scan = 0x39 if outcome & 6 else 0x01
    while g.read(0x60AFC, 1)[0] & 1:
        g.write(0x5E284 + scan, b"\1")
        time.sleep(0.3)
        g.write(0x5E284 + scan, b"\0")
        time.sleep(0.3)
    while b"mdebrief" not in g.read(0x5BDFC, 20):
        time.sleep(0.3)
    after = record()
    # (Left undecided it is made won, and bit 3 is not set.)
    env = dict(os.environ, SYNDUMP_KILLS=str(kills))
    said = subprocess.run([dosrevolt.SYNDUMP, "debrief", os.environ["SYNDICATE_DATA"], out + "/end.bin", str(outcome),
                           out + "/end.player", out + "/end.ours"], capture_output=True, text=True, env=env, check=True)
    ours = open(out + "/end.ours", "rb").read()
    money = lambda r: struct.unpack("<I", r[:4])[0]
    part = slice(0x11D, 0x11D + 720)
    off = [i for i in range(720) if after[part][i] != ours[part][i]]
    print(f"outcome {outcome:#x}, {kills} killed; money {money(before)} -> {money(after)}, ours {money(ours)};"
          f" agents: {len(off)} of 720 bytes different {[(i // 40, i % 40, after[part][i], ours[part][i]) for i in off][:8]}")
    print("ours says:", said.stdout.strip())


def scanner(out, weapon):
    """The scanner in hand, with every charge from full to none."""
    import subprocess

    os.makedirs(out, exist_ok=True)
    here, same, again, seen = os.getcwd(), 0, 0, set()
    shots = 0x8810E + weapon + 0x14
    os.chdir(out)
    try:
        for charge in range(19, -1, -1):
            for take in range(6):
                name = f"s{charge:02}"
                # (Empty it goes out of the first agent's hand.)
                poke = f"{0x8810E + 2 + 0x44:#x} {struct.pack('<H', weapon).hex()} {shots:#x} {struct.pack('<h', charge).hex()}"
                env = dict(os.environ, SHOT_POKE=poke, SYNDUMP_RAW=f"/tmp/{name}.raw")
                subprocess.run([sys.executable, HERE + "/dosshot.py", name], capture_output=True, env=env, check=True)
                subprocess.run([dosrevolt.SYNDUMP, "panel", os.environ["SYNDICATE_DATA"], name + ".bin", name + ".ui",
                                "HPAL01.DAT", f"/tmp/{name}.png"], capture_output=True, env=env, check=True)
                a, b = open(name + ".page", "rb").read(), open(f"/tmp/{name}.raw", "rb").read()
                wide = len(b) // 400
                theirs, mine = (bytes(p[y * w + x] for y in range(272, 400) for x in range(128)) for p, w in ((a, 640), (b, wide)))
                off = [(k % 128, k // 128) for k in range(len(mine)) if theirs[k] != mine[k]]
                if not off:
                    break
                again += 1
            left = int(next(l for l in open(name + ".ui") if l.startswith("net")).split()[-1])
            same += not off
            seen.add(left)
            others = [c for c in SIDES if c in theirs]
            print(f"charge {charge}: left {left}: {len(off)} of 16384 pixels differ {off[:5]}; ring {theirs.count(12)}, players' colours {others}")
    finally:
        os.chdir(here)
    print(f"the scanner: {same} of 20 the same, {again} taken again; left was {sorted(seen)}")


if __name__ == "__main__":
    what, out, *more = sys.argv[1:]
    if what == "end":
        end(out)
    elif what == "scanner":
        scanner(out, int(*more))
    elif what == "play":
        level, copies, kits, plan = more
        play(out, int(level), int(copies), json.loads(kits), json.loads(plan))
    else:
        os.environ["SYNDUMP_NETWORK"] = out + "/network.bin"
        dosrevolt.compare(out, *more)
