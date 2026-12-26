#!/usr/bin/env python3
"""The view's moving in the running original against the engine's (view.rs).

  dosview.py watch NAME N [X Y] [key KEY]...
        Put the mouse at window place (X, Y) of the game's 640x400 screen (or
        leave it), hold the arrow keys named (Up Left Down Right), and write N
        passes to NAME.view, a line a pass:
            count  view x y  mouse x y  keys
        (keys: 1 up, 2 left, 4 down, 8 right, as the game's key bytes have
        them), and NAME.bin, the mission buffer of the first.
  dosview.py check NAME...
        Each pass's view from the one before by the engine: 0x1E400 twice
        with the earlier line's mouse and keys (needs SYNDUMP and
        SYNDICATE_DATA). A pair of lines is left out when a pass is missing
        between them or the mouse or the keys changed.
  dosview.py look NAME [X Y]
        Right-click the middle of the scanner and compare the view the game
        then has with the engine's for the selected agent's place; with a
        place of the screen, right-click the scanner there and compare with
        the engine's for the point the game's hand made of the click.

A line is read with the game stopped, at the first sight of a new pass count.
"""
import os, signal, struct, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import dosmem, doshand

KEYS = {"Up": (0x5E2CC, 1), "Left": (0x5E2CF, 2), "Down": (0x5E2D4, 4), "Right": (0x5E2D1, 8)}


def sample(g, mem):
    def rd(a, n):
        mem.seek(g.host(a)); return mem.read(n)
    count = struct.unpack("<H", rd(dosmem.MISSION + 4, 2))[0]
    view = struct.unpack("<hh", rd(0x80000, 4))
    mouse = struct.unpack("<HH", rd(0x55390, 4))
    keys = sum(bit for a, bit in KEYS.values() if rd(a, 1)[0])
    return count, view, mouse, keys


def to_window(x, y):
    # The game's 640x400 is shown 640x480 in DOSBox's window, wherever that is.
    geo = subprocess.run(["xdotool", "getwindowgeometry", doshand.window()], capture_output=True,
                         text=True, env=dict(os.environ, DISPLAY=":9")).stdout
    wx, wy = map(int, geo.split("Position:")[1].split()[0].split(","))
    doshand.x("mousemove", wx + x, wy + int(y * 1.2 + 0.5))


def watch(name, n, args):
    held = []
    while "key" in args:
        i = args.index("key"); held.append(args[i + 1]); del args[i:i + 2]
    if args:
        to_window(int(args[0]), int(args[1]))
    for k in held:
        doshand.x("keydown", k)
    time.sleep(0.3)
    g = dosmem.Game()
    lines, last = [], None
    try:
        while len(lines) < n:
            os.kill(g.pid, signal.SIGSTOP)
            time.sleep(0.003)
            with open(f"/proc/{g.pid}/mem", "rb", 0) as mem:
                s = sample(g, mem)
                # The moment this starts at is anywhere in a pass: the
                # first line is the next pass's first sight, like the rest.
                if last is None:
                    last = s[0]
                elif s[0] != last:
                    if not lines:
                        mem.seek(g.host(dosmem.MISSION))
                        open(name + ".bin", "wb").write(mem.read(dosmem.MISSION_LEN))
                    last = s[0]
                    lines.append(s)
            os.kill(g.pid, signal.SIGCONT)
            time.sleep(0.003)
    finally:
        os.kill(g.pid, signal.SIGCONT)
        for k in held:
            doshand.x("keyup", k)
    with open(name + ".view", "w") as f:
        for c, v, m, k in lines:
            f.write(f"{c} {v[0]} {v[1]} {m[0]} {m[1]} {k}\n")
    print(f"{name}: {len(lines)} passes, view {lines[0][1]} -> {lines[-1][1]}, mouse {lines[0][2]} keys {lines[0][3]}")


def engine(buffer, asks):
    out = subprocess.run([os.environ["SYNDUMP"], "view", os.environ["SYNDICATE_DATA"], buffer],
                         input="\n".join(asks) + "\n", capture_output=True, text=True, check=True).stdout
    got = [tuple(map(int, l.split())) for l in out.splitlines()]
    if len(got) != len(asks):
        sys.exit(f"the engine answered {len(got)} of {len(asks)} lines: is SYNDUMP built from this tree?")
    return got


def check(name):
    rows = [tuple(map(int, l.split())) for l in open(name + ".view")]
    pairs = [(a, b) for a, b in zip(rows, rows[1:])
             if b[0] == (a[0] + 1) & 0xFFFF and a[3:] == b[3:]]
    once = engine(name + ".bin", [f"scroll {a[1]} {a[2]} {a[3]} {a[4]} {a[5]}" for a, _ in pairs])
    twice = engine(name + ".bin", [f"scroll {v[0]} {v[1]} {a[3]} {a[4]} {a[5]}" for (a, _), v in zip(pairs, once)])
    bad = [(a, b, t) for (a, b), t in zip(pairs, twice) if t != b[1:3]]
    moved = sum(1 for a, b in pairs if a[1:3] != b[1:3])
    print(f"{name}: {len(rows)} passes, {len(pairs)} pairs checked ({moved} with the view moving), {len(bad)} differ")
    for a, b, t in bad[:6]:
        print("   ", a, "->", b[1:3], "engine", t)
    return len(pairs), moved, len(bad)


def look(name, at=(65, 337)):
    to_window(*at)
    time.sleep(0.2)
    doshand.x("click", 3)
    time.sleep(0.6)
    g = dosmem.Game()
    os.kill(g.pid, signal.SIGSTOP)
    try:
        time.sleep(0.02)
        with open(f"/proc/{g.pid}/mem", "rb", 0) as mem:
            def rd(a, n):
                mem.seek(g.host(a)); return mem.read(n)
            buf = rd(dosmem.MISSION, dosmem.MISSION_LEN)
            view = struct.unpack("<hh", rd(0x80000, 4))
            local = struct.unpack("<H", rd(0x60B16, 2))[0]
            ptr = 2 + 92 * rd(0x5E552, 1)[0]
            # The scanner's point as the hand left it: z, y, x.
            point = struct.unpack("<HHH", rd(0x60B1C, 6))[::-1]
            if local != 0:
                sys.exit("the local player is not the first: whose agents?")
    finally:
        os.kill(g.pid, signal.SIGCONT)
    open(name + ".bin", "wb").write(buf)
    # A thing's record is at 0x8810E + its pointer; its place 4 bytes in.
    x, y, z = struct.unpack_from("<hhh", buf, 0x8810E - dosmem.MISSION + ptr + 4)
    if at != (65, 337):
        got = engine(name + ".bin", ["scanner %d %d %d" % point])
        print(f"{name}: scanner {at}, its point {point}; the game's view {view}, the engine's {got[0]}",
              "same" if got[0] == view else "DIFFERENT")
        return
    got = engine(name + ".bin", [f"scanner {x} {y} {z}", f"agent {x} {y} {z}"])
    print(f"{name}: selected {ptr} at ({x}, {y}, {z}); the game's view {view}, the engine's {got[0]} (as an agent's place {got[1]})",
          "same" if got[0] == view else "DIFFERENT")


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[:1] == ["watch"]:
        watch(a[1], int(a[2]), a[3:])
    elif a[:1] == ["check"]:
        t = [check(n) for n in a[1:]]
        print(f"all: {sum(x[0] for x in t)} pairs, {sum(x[1] for x in t)} moving, {sum(x[2] for x in t)} differ")
    elif a[:1] == ["look"]:
        look(a[1], *([(int(a[2]), int(a[3]))] if len(a) > 2 else []))
    else:
        sys.exit(__doc__)
