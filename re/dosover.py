#!/usr/bin/env python3
"""What the mouse is on (the drawing of things, 0x1D450) in the running
original against the engine's `World::over`.
  dosover.py N [SEED] [X0 X1 Y0 Y1]   N places of the mouse (at random in the
        given part of the screen, else the whole map part). For each: the
        mouse is moved and left; a copy of the mission buffer is taken, and
        what the original found (0x60B14, 0x60B12, 0x60B1A, 0x60B10) is read
        one pass later — drawing comes at the end of a pass, so that is the
        drawing of the copy. `syndump over` is asked the same of the copy.
Needs SYNDICATE_DATA; SYNDUMP names the syndump binary."""
import os, random, struct, subprocess, sys, time, signal
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import dosmem, doshand

M, ML = dosmem.MISSION, dosmem.MISSION_LEN

def take(g):
    """One moment: buffer, view, mouse, the four words."""
    os.kill(g.pid, signal.SIGSTOP)
    try:
        time.sleep(0.01)
        with open(f"/proc/{g.pid}/mem", "rb", 0) as mem:
            def rd(a, n):
                mem.seek(g.host(a)); return mem.read(n)
            return (rd(M, ML), struct.unpack("<hh", rd(0x80000, 4)), struct.unpack("<HH", rd(0x55390, 4)),
                    struct.unpack("<HHHHHH", rd(0x60B10, 12)))
    finally:
        os.kill(g.pid, signal.SIGCONT)

def main():
    n = int(sys.argv[1]); rnd = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
    box = [int(v) for v in sys.argv[3:7]] if len(sys.argv) > 6 else [0x80, 640, 0, 400]
    g = dosmem.Game(); win = doshand.window()
    S = os.environ.get("SYNDUMP", "target/release/syndump"); D = os.environ["SYNDICATE_DATA"]
    same = tried = hits = 0
    kinds = [0, 0, 0]
    for _ in range(n):
        mx, my = rnd.randrange(box[0], box[1]), rnd.randrange(box[2], box[3])
        doshand.x("mousemove", "--window", win, mx + 1, round(my * 1.2) + 1)
        time.sleep(0.25)
        buf, view, mouse, _ = take(g)
        count = struct.unpack_from("<H", buf, 4)[0]
        for _ in range(40):
            time.sleep(0.015)
            b2, view2, mouse2, w = take(g)
            c2 = struct.unpack_from("<H", b2, 4)[0]
            if c2 != count:
                break
        if c2 != (count + 1) & 0xFFFF or view2 != view or mouse2 != mouse:
            continue            # a pass was missed, or something moved
        # 0x60B10 last, 12 vehicle, 14 person, 1A weapon
        theirs = [w[2], w[1], w[5], w[0]]
        open("/tmp/over.bin", "wb").write(buf)
        out = subprocess.run([S, "over", D, "/tmp/over.bin", *map(str, view + mouse)], capture_output=True, text=True)
        if out.returncode:
            sys.exit(out.stderr)
        mine = [int(v) for v in out.stdout.split()]
        tried += 1; same += mine == theirs; hits += any(theirs)
        kinds = [k + bool(v) for k, v in zip(kinds, theirs)]
        if mine != theirs:
            print("view", view, "mouse", mouse, "original", theirs, "engine", mine)
    print(f"{same} of {tried} places the same (person, vehicle, weapon, last); the mouse was on something at {hits} "
          f"(a person {kinds[0]}, a vehicle {kinds[1]}, a weapon {kinds[2]})")

if __name__ == "__main__":
    main()
