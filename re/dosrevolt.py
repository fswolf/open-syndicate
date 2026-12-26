#!/usr/bin/env python3
"""dosrevolt.py: a mission of *American Revolt* as the original plays it, tick
by tick, set beside the engine's.

    DOSGAME=revolt SYNDICATE_DATA=.../DATADISK/DATA python3 re/dosrevolt.py play DIR MISSION COPIES KIT PLAN
    ... python3 re/dosrevolt.py compare DIR GAMExx.DAT TICKS

`play`: the original has to stand at the team's screen of a new game, in
re/dosmem.py's DOSBox. Its four agents are armed with KIT, a list for each of
[type, shots]; the game as it is then is written to DIR/game.sav; the mission
is gone into, and the mission buffer copied COPIES times, a file for each new
state of the random numbers. PLAN is a list of orders, each
[after so many copies, player, code, a, b, c]; for a the word "wP:N" is the
Nth weapon of people record P (an order of a player is one moment, with the
copy it is given in; they are noted in DIR/orders.json).

`compare`: `syndump follow` plays the same from DIR/game.sav with the orders
at the ticks the copies say, and every copy is set beside the engine's state
with the same random numbers (re/dosdiff.py). A copy taken in the middle of a tick
has the new random number and some of its records not yet moved: it counts as that only
when every field that differs is what ours was before that tick - but for one
record at most, the one the program was working on. TICKS: some more than the
recording has; far more, and the random numbers come round to its copies again by chance.

    KIT  '[[[6,499],[7,4]],[[6,499]],[[5,49],[11,0]],[[8,999]]]'
    PLAN '[[8,0,39,"w0:0",0,0],[14,0,49,16384,12288,128]]'
"""
import json, os, re, struct, subprocess, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import dosdiff

SYNDUMP = os.path.join(HERE, "..", "target", "release", "syndump")


def play(out, mission, copies, kit, plan):
    from dosmap import click, count, g
    from dosmem import MISSION, MISSION_LEN
    from dossave import memory

    copy = lambda: g.read(MISSION, MISSION_LEN)
    random = lambda d: struct.unpack_from("<H", d)[0]

    def weapons(d, person):
        """The chain of weapons people record `person` carries."""
        word = lambda ptr, at: struct.unpack_from("<H", d, 0x8006 + ptr + at)[0]
        found, ptr = [], word(2 + 92 * person, 0x3A)
        while ptr:
            found.append(ptr)
            ptr = word(ptr, 0x1C)
        return found

    os.makedirs(out, exist_ok=True)
    for f in os.listdir(out):
        os.remove(os.path.join(out, f))
    count(40)
    for n, arms in enumerate(kit):
        carried = b"".join(struct.pack("<hH", shots, kind) for kind, shots in arms)
        g.write(0x5E5C1 + 40 * n, carried.ljust(32, b"\0"))
    time.sleep(0.3)
    open(out + "/game.sav", "wb").write(memory())
    g.write(0x60B2E, struct.pack("<H", mission))
    g.write(0x60AFC, b"\0")
    began = time.time()
    while not g.read(0x60AFC, 1)[0] & 1:
        click(80, 359)
        time.sleep(0.15)
        if time.time() - began > 40:
            sys.exit("the mission does not begin")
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
    print(n, "states; orders", given, "; money", struct.unpack("<I", g.read(0x5E49C, 4))[0])


def compare(out, game, ticks):
    given = json.load(open(out + "/orders.json"))
    env = dict(os.environ)
    if os.path.exists(out + "/game.sav"):
        env["SYNDUMP_GAME"] = out + "/game.sav"

    def follow(orders):
        for f in os.listdir(out):
            if f.endswith((".ours", ".before")):
                os.remove(os.path.join(out, f))
        return subprocess.run([SYNDUMP, "follow", os.environ["SYNDICATE_DATA"], game, out, ticks, *map(str, orders)],
                              capture_output=True, text=True, env=env, check=True).stdout.splitlines()

    # The tick of each order is that of the copy it was given in.
    orders = []
    for random, *order in given:
        lines = [l for l in follow(orders) if ".bin" in l]
        at = [l for l in lines if f"_{random:04x}.bin" in l]
        tick = lambda l: int(re.match(r"tick (\d+)", l)[1])
        if at:
            orders += [tick(at[0]), *order]
            continue
        # Given in the middle of a tick: the pass that took it is one between
        # the copies before and after, the one that most of what follows agrees with, and of
        # those the one with the most records the same in the copies next to it.
        number = lambda name: int(name.rsplit("/", 1)[-1][:4])
        given_in = next((f for f in sorted(os.listdir(out)) if f.endswith(f"_{random:04x}.bin")), None)
        if not given_in:
            sys.exit(f"there is no copy the order {order} was given in")
        before = [tick(l) for l in lines if number(l) < number(given_in)]
        after = [tick(l) for l in lines if number(l) > number(given_in)]
        tries = range((before or [0])[-1] + 1, (after or [(before or [0])[-1] + 3])[0] + 1)

        def agree(t):
            met = len(follow(orders + [t, *order]))
            same = 0
            next_to = [f for f in sorted(os.listdir(out)) if f.endswith(".ours") and number(f) > number(given_in)][:8]
            for f in next_to:
                theirs = dosdiff.records(open(f"{out}/{f[:-5]}", "rb").read())
                mine = dosdiff.read(f"{out}/{f}")[1]
                same += sum(mine.get(p) == r[2] for p, r in theirs.items())
            return met, same

        orders += [max(tries, key=agree), *order]
    if os.environ.get("SHOW_ORDERS"):
        print("orders at:", *orders)
    follow(orders)
    copies = sorted(f for f in os.listdir(out) if re.fullmatch(r"\d{4}_[0-9a-f]{4}\.bin", f))
    same, middle, off = 0, 0, []
    for f in (f for f in copies if os.path.exists(f"{out}/{f}.ours")):
        text = subprocess.run([sys.executable, HERE + "/dosdiff.py", f"{out}/{f}", f"{out}/{f}.ours", f"{out}/{f}.before"],
                              capture_output=True, text=True, check=True).stdout
        differ = sum(map(int, re.findall(r"agree, (\d+) differ", text)))
        if re.search(r"after it: [01] records", text):
            middle += 1
        elif differ:
            off.append((f, differ))
        same += not differ
    print(f"{len(copies)} copies, {same + middle + len(off)} at a tick of ours, {same} of them the same in every record,"
          f" {middle} taken in the middle of the tick")
    print("others (records that differ):", *off or ["none"])
    # Once the two part for good no copy has a random number of ours any more, and none of
    # the above would tell: how many of the original's passes there are after the last that has.
    count = lambda f: struct.unpack_from("<H", open(f"{out}/{f}", "rb").read(6), 4)[0]
    met = [f for f in copies if os.path.exists(f"{out}/{f}.ours")]
    after = (count(copies[-1]) - count(met[-1])) & 0xFFFF if met else len(copies)
    print("the original's passes after the last copy that is at a tick of ours:", after, "- THEY PART THERE" * (after > 3))


if __name__ == "__main__":
    what, out, *more = sys.argv[1:]
    if what == "play":
        mission, copies, kit, plan = more
        play(out, int(mission), int(copies), json.loads(kit), json.loads(plan))
    else:
        compare(out, *more)
