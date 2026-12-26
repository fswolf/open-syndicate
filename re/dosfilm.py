#!/usr/bin/env python3
"""dosfilm.py DIR SECONDS KEY...: with the original at its main menu, press
the keys (xdotool names) and read the page it shows (0x55368) as fast as
can be for SECONDS; every reading is looked for among the pages of
DIR/*.bin, which `SYNDUMP_MENU_FRAMES=DIR syndump menu ...` wrote for the
same keys. A reading taken while the original is in the middle of drawing
a frame is like none of ours, so not all are found; what is reported is
which of ours were seen, in the order seen."""
import glob, os, subprocess, sys, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import dosmem

ours = {}
for f in sorted(glob.glob(sys.argv[1] + "/*.bin")):
    ours.setdefault(open(f, "rb").read(), []).append(int(os.path.basename(f)[:-4]))
g = dosmem.Game()
env = dict(os.environ, DISPLAY=":9")
win = subprocess.check_output(["xdotool", "search", "--name", "DOSBox"], env=env).split()[0].decode()
for key in sys.argv[3:]:
    subprocess.Popen(["xdotool", "windowfocus", win, "key", "--delay", "120", key], env=env)
seen, readings, unlike = [], 0, 0
end = time.time() + float(sys.argv[2])
while time.time() < end:
    page = g.behind(0x55368, 64000)
    readings += 1
    if page in ours:
        if not seen or seen[-1] != ours[page]:
            seen.append(ours[page])
    else:
        unlike += 1
    time.sleep(0.004)
found = sorted({n for group in seen for n in group})
print(f"{readings} readings, {unlike} like none of ours; {len(found)} of our {sum(len(v) for v in ours.values())} pages seen")
print("in the order seen:", " ".join("/".join(map(str, group)) for group in seen))
