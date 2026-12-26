#!/usr/bin/env python3
"""dossweep.py: every mission of a game as the original begins it and goes on
with it, tick by tick, beside ours (re/dosrevolt.py does one).

    SYNDICATE_DATA=... [DOSGAME=revolt] python3 re/dossweep.py OUT START [MISSION...]

START is a command that starts the original in DOSBox and brings it to the
team's screen of a new game; it is run before each mission. The team gets
arms, draws them, goes up to whoever is nearest and shoots; and then on to the next.
A line for each mission: how many copies there are, how many of them at a tick of
ours, and how many of those are the same in every record.
"""
import json, math, os, re, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
SYNDUMP = os.path.join(HERE, "..", "target", "release", "syndump")
DATA = os.environ["SYNDICATE_DATA"]
KIT = [[[5, 49], [1, 50]], [[4, 11]], [[5, 49]], [[5, 49]]]


def people(mission):
    """Everybody at the start, by ours: number, place, kind."""
    text = subprocess.run([SYNDUMP, "snapshot", DATA, f"GAME{mission:02}.DAT", "0"], capture_output=True, text=True)
    rows = [list(map(int, l.split(","))) for l in text.stdout.split("\n")[1:] if l]
    return [((r[0] - 2) // 92, r[1:4], r[-3], r[4]) for r in rows if r[0] < 23554]


def plan(mission):
    all = people(mission)
    team = [p for p in all if p[2] & 0x400 and p[0] < 4]
    others = [p for p in all if not p[2] & 0x400 and not p[3] & 0x101]
    far = lambda p: math.dist(p[1][:2], team[0][1][:2])
    near = sorted(others, key=far)[:3]
    orders = [[10, 0, 0x27, "w0:0", 0, 0]]
    at = 22
    for _, (x, y, z), _, _ in near:
        orders += [[at, 0, 0x23, x, y, z], [at + 22, 0, 0x28, x, y, z + 128], [at + 30, 0, 0x28, x, y, z + 128]]
        at += 45
    return orders


def run(out, start, missions):
    for m in missions:
        d = f"{out}/{m:02}"
        subprocess.run(start, shell=True, capture_output=True)
        tool = [sys.executable, HERE + "/dosrevolt.py"]
        play = subprocess.run(tool + ["play", d, str(m), "900", json.dumps(KIT), json.dumps(plan(m))],
                              capture_output=True, text=True)
        if play.returncode:
            print(m, "not played:", (play.stdout + play.stderr).strip().split("\n")[-1], flush=True)
            continue
        said = subprocess.run(tool + ["compare", d, f"GAME{m:02}.DAT", "600"], capture_output=True, text=True)
        print(m, " | ".join((said.stdout or said.stderr[-300:]).strip().split("\n"))[:400], flush=True)


if __name__ == "__main__":
    out, start, *which = sys.argv[1:]
    run(out, start, [int(w) for w in which] or range(1, 51))
