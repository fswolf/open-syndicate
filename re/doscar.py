#!/usr/bin/env python3
"""First mission, just started: agent 0 is walked to the vehicle round the
target's trigger zone (tiles 63..67 by 33..39 - entering it sends the target
to the vehicle and the mission is lost a minute later), found on the screen
with the vehicle by what the game says the mouse is over, and a doshand
recording is made: ride (get in, get out, walk) or busy (put the weapon
down, pick it up, and click the vehicle while picking up).
usage: doscar.py NAME ride|busy [stay]   (stay: the agent is there already)"""
import sys, time, struct, subprocess, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import doshand, dosmem
name, what = sys.argv[1], sys.argv[2]
H = [sys.executable, os.path.join(os.path.dirname(os.path.abspath(__file__)), "doshand.py")]
t = doshand.Taker()
g = t.g
def thing(buf, ptr):
    o = ptr + 0x8006
    x, y, z = struct.unpack_from("<hhh", buf, o + 4)
    return x, y, z, buf[o + 0x19]
def over():
    time.sleep(0.25)
    _, h, _ = t.take()
    return h
def move(x, y):
    doshand.x("mousemove", "--window", doshand.window(), x + 1, round(y * 1.2) + 1)
t0 = time.time()
# Round the target's trigger zone (tiles 63..67 by 33..39): from the south.
for wx, wy in ((15600, 10800), (15750, 9450) if what == "ride" else (15750, 10000)) if len(sys.argv) < 4 else ():
    g.order(0, 3, wx, wy, 256)
    ax = None
    while time.time() - t0 < 90:
        time.sleep(0.5)
        buf, h, _ = t.take()
        ax, ay, az, st = thing(buf, 2)
        if st == 0 and abs(ax - wx) < 200 and abs(ay - wy) < 200:
            break
    print("at", ax, ay, st, "after", round(time.time() - t0, 1), "outcome", h["outcome"], "target state", thing(buf, 2 + 92 * 8)[3])
subprocess.run(H + ["rec", "/tmp/view", "14", "0:move:32:20", "3:down:R", "6:up:R"], stdout=subprocess.DEVNULL)
buf, h, _ = t.take()
ax, ay, az, st = thing(buf, 2)
cx, cy, cz, _ = thing(buf, 23554)
hits = {"person": [], "vehicle": []}
for y in range(100, 261, 10):
    for x in range(300, 521, 11):
        move(x, y)
        h = over()
        if h["person"] == 2: hits["person"].append((x, y))
        if h["vehicle"]: hits["vehicle"].append((x, y))
mid = lambda v: (sum(a for a, _ in v) // len(v), sum(b for _, b in v) // len(v))
agent = mid([q for q in hits["person"] if q not in hits["vehicle"]])
car = mid([q for q in hits["vehicle"] if q not in hits["person"]])
print("agent", agent, hits["person"], "car", car, hits["vehicle"], "t", round(time.time() - t0, 1))
C = f"{car[0]}:{car[1]}"; A = f"{agent[0]}:{agent[1]}"
if what == "ride":
    acts = [f"0:move:{C}", "8:down:L", "11:up:L", "70:down:L", "73:up:L", "110:move:400:300", "118:down:L", "121:up:L"]
    n = 170
else:
    acts = ["0:move:16:225", "6:down:R", "9:up:R", f"24:move:{A}", "34:down:L", "36:up:L", f"35:move:{C}",
            "40:down:L", "42:up:L", f"120:move:{agent[0] - 60}:{agent[1] + 40}", "130:down:L", "132:up:L", "150:down:L", "152:up:L",
            "153:down:L", "155:up:L"]
    n = 200
subprocess.run(H + ["rec", name, str(n)] + acts)
print("outcome at the end", over()["outcome"], "t", round(time.time() - t0, 1))
