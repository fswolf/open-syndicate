#!/usr/bin/env python3
"""dosends.py: how a mission's end is shown, and what it leaves, set beside
ours frame by frame.

The original (either one: DOSGAME=revolt for the data disk) has to stand at
its main menu as for re/dossave.py. It is taken into the mission it offers
first; its outcome is written there with Space held, which it stands waiting
on; ours is run to the same tick and its pictures made; then Space is let go
and everything is read together, as often as can be: the animation's name, the
frame's number, the page, its colours, the pace, the tune, the clock.

    SYNDICATE_DATA=... python3 re/dosends.py won|lost|nobody|world [key FILE FRAME | sound NAME]

won and lost: a mission; world: with every territory the player's; nobody: with
no agent of the 18 alive. With `key` Escape is pressed once that frame is up. With
`sound` (DOSBox with a Sound Blaster, the game without /s) DOSBox records what
is heard meanwhile, for re/dosheard.py: NAME.wav, and NAME.clocks.
"""
import glob, os, re, shutil, signal, struct, subprocess, sys, time

import dossave as S
from dosmap import g
from dosmem import PEOPLE

FRAMES = "/tmp/end-frames"
CAPTURES = os.environ.get("DOS_C", "/home/claude/dos") + "/cap"
OUTCOME = {"won": 3, "world": 3, "lost": 5, "nobody": 5}
SPACE, ESCAPE = 0x39, 0x01
# Read in one moment: where, how much. (0x5BDF4: whether the animation sets colours; one
# that does not leaves them, and they are not compared.)
STATE = ((0x5BDFC, 20), (0x5BDE4, 2), (0x5BDF8, 4), (0x5BBEC, 1), (0x60AD8, 4), (0x60AFC, 1), (0x5BDF4, 4), (0x55368, 4), (0x60AA8, 4))


class Reader:
    """The original stopped, and all of it read at once."""

    def __init__(self):
        self.mem = open(f"/proc/{g.pid}/mem", "rb", 0)
        self.at = [(g.host(a), n) for a, n in STATE]
        self.linear = g.host(0x88110) - struct.unpack("<I", g.behind_code(PEOPLE[0]))[0]

    def bytes(self, at, n):
        self.mem.seek(at)
        return self.mem.read(n)

    def __call__(self):
        os.kill(g.pid, signal.SIGSTOP)
        try:
            # (The colours' place is another in a mission.)
            name, *numbers, page, colours = (self.bytes(*a) for a in self.at)
            frame, pace, tune, clock, outcome, sets = (int.from_bytes(n, "little") for n in numbers)
            page, colours = (self.bytes(self.linear + int.from_bytes(p, "little"), n) for p, n in ((page, 64000), (colours, 768)))
        finally:
            os.kill(g.pid, signal.SIGCONT)
        name = name.split(b"\0")[0].decode().split("/")[-1].upper()
        return (name, frame), pace, tune, clock, outcome, page, colours if sets == 1 else None


def ours(*more):
    """Our pictures from the mission's end on: by animation and frame the
    page, the colours and the pace; and what is to be heard."""
    shutil.rmtree(FRAMES, ignore_errors=True)
    os.makedirs(FRAMES)
    out = subprocess.run([S.dosmap.ROOT + "/target/release/syndump", "menu", S.dosmap.DATA, "/tmp/end.bin"] + S.IN + S.ops + list(more),
                         env=dict(os.environ, SYNDUMP_MENU_FRAMES=FRAMES), capture_output=True, text=True, check=True).stdout
    frames, begun = {}, False
    for line in open(FRAMES + "/list"):
        n, name, frame, pace = line.split()
        begun |= name in ("MGAMEWIN.DAT", "MENDLOSE.DAT", "MLOSEGAM.DAT")
        if begun:
            read = lambda kind: open(f"{FRAMES}/{n}.{kind}", "rb").read()
            frames[name, int(frame)] = read("bin"), read("pal"), int(pace)
    cues = re.findall(r"(Sample|Tune)\((-?\d+)\) \(after \d+ frames of animations(?:, (\S+) (\d+))?\)", out[out.rindex("left: Mission"):])
    return frames, cues


def ended(how):
    """The outcome written, and ours at the same tick; the original stands."""
    pokes = [(0x60AFC, bytes([OUTCOME[how]])), (0x5E284 + SPACE, b"\1")]
    if how == "nobody":
        pokes += [(0x5E5BA + 40 * r, b"\xff\xff") for r in range(18)]
        pokes += [(0x88110 + 92 * r + 0x14, b"\xff\xff") for r in range(4)]
    if how == "world":
        pokes += [(0x5539C + 10 * t, b"\0\0\0") for t in range(50)]
        S.ops += [w for t in range(50) for w in f"own {t} 0 0".split()]
    g.poke(pokes)
    time.sleep(0.6)
    ticks = S.same_tick(*g.moment())
    S.ops += ["mission", str(ticks), "/tmp/save-mission.txt"]
    if how == "nobody":
        S.ops.append("dead")
    S.ops += ["end", str(g.read(0x60AFC, 1)[0] & 0xF)]


def watch(frames, key):
    """Read till the screens are back, and tell what was not as ours."""
    read = Reader()
    g.write(0x5E284 + SPACE, b"\0")
    seen, order, readings, pressed, over, left = {}, [], 0, None, None, None
    while over is None or time.time() < over:
        at, pace, tune, clock, outcome, page, colours = read()
        if at[0] not in ("MGAMEWIN.DAT", "MENDWIN.DAT", "MENDLOSE.DAT", "MLOSEGAM.DAT", "MSCRENUP.DAT") and not order:
            continue
        if key and pressed is None and at[0] == key[0] and at[1] >= int(key[1]):
            g.poke([(0x5537E, bytes([ESCAPE]))])
            pressed = at
        readings += 1
        state = (at, pace, tune)
        if not order or order[-1][0] != state:
            order.append((state, clock))
        want = frames.get(at)
        if want:
            a, b = seen.get(at, (False, False))
            seen[at] = a or page == want[0], b or colours in (want[1], None)
        if at[0] == "MSCRENUP.DAT" and over is None:
            left = outcome
            over = time.time() + 5
        time.sleep(0.02)
    return seen, order, readings, pressed, left


def record():
    """DOSBox's recording of its sound begun, or ended."""
    env = dict(os.environ, DISPLAY=":9")
    subprocess.run(["setxkbmap", "-option", "srvrkeys:none"], env=env)
    window = subprocess.check_output(["xdotool", "search", "--name", "DOSBox"], env=env).split()[0].decode()
    subprocess.run(["xdotool", "windowfocus", window, "key", "--delay", "200", "ctrl+F6"], env=env, check=True)
    time.sleep(1)


def first_seen(order):
    """When each frame was first there. (An animation's name comes before its
    frames are counted from 0: what was seen before a step back is not its.)"""
    first, last = {}, None
    for ((name, frame), *_), clock in order:
        if last and last[0] == name and frame < last[1]:
            first = {k: v for k, v in first.items() if k[0] != name}
        last = name, frame
        first.setdefault(last, clock)
    return first


def report(how, frames, cues, seen, order, readings, pressed, left):
    print(f"{how}: {readings} readings; outcome {left:#x}" + (f"; Escape at {pressed}" if pressed else ""))
    names = list(dict.fromkeys(n for n, _ in frames))
    for name in names:
        of = sorted(f for n, f in frames if n == name)
        got = [f for f in of if (name, f) in seen]
        bad = [[f for f in got if not seen[name, f][k]] for k in (0, 1)]
        beyond = sorted({s[0][1] for s, _ in order if s[0][0] == name} - set(of))
        print(f"  {name}: ours has {len(of)} frames; {len(got)} caught, {len(got) - len(bad[0])} the same page, {len(got) - len(bad[1])} the same colours;"
              f" not caught {[f for f in of if f not in got]}; not the same {bad[0]}, {bad[1][:9]}; of the original's only {beyond}")
    theirs = [n for n in dict.fromkeys(s[0][0] for s, _ in order)]
    numbers = [(theirs.index(s[0][0]), s[0][1]) for s, _ in order]
    # (A name is there before its frames are counted from 0.)
    backwards = [order[i + 1] for i in range(len(numbers) - 1) if numbers[i + 1] < numbers[i]]
    print("  the animations in turn:", *theirs, "- ours:", *names, "; steps back:", backwards or "none")
    for what, index in (("pace", 1), ("tune", 2)):
        changes, last = [], None
        for state, clock in order:
            if state[index] != last:
                last = state[index]
                changes.append(f"{last} from {state[0][0]} {state[0][1]}")
        print(f"  the original's {what}:", *changes, sep=" | ")
    changes, last = [], None
    for (name, frame), (_, _, pace) in frames.items():
        if pace != last:
            last = pace
            changes.append(f"{pace} from {name} {frame}")
    print("  our pace:", *changes, sep=" | ")
    print("  our cues:", *(f"{k} {n} at {name or 'between'} {f}" for k, n, name, f in cues), sep=" | ")
    first = first_seen(order)
    for a, b in zip(theirs, theirs[1:]):
        end = max(f for n, f in first if n == a)
        print(f"  from {a} {end} to {b}: {(min(c for (n, _), c in first.items() if n == b) - first[a, end]) / 72:.1f} s")


def main():
    how, key = sys.argv[1], sys.argv[3:5] if sys.argv[2:3] == ["key"] else None
    S.begin()
    S.held("before")
    S.tap(0x3C, b"mmap.")
    S.into_mission()
    ended(how)
    if key:
        frames, cues = ours("f", *key, "k", str(ESCAPE), "p")
    else:
        frames, cues = ours("p")
    sound = sys.argv[3] if sys.argv[2:3] == ["sound"] else None
    if sound:
        old = set(glob.glob(CAPTURES + "/*.wav"))
        record()
    result = watch(frames, key)
    if sound:
        record()
        shutil.move((set(glob.glob(CAPTURES + "/*.wav")) - old).pop(), sound + ".wav")
        first = first_seen(result[1])
        with open(sound + ".clocks", "w") as f:
            for kind, n, name, frame in cues:
                if kind == "Sample" and (name, int(frame or 0)) in first:
                    print(n, name, frame, first[name, int(frame)], file=f)
    report(how, frames, cues, *result)
    if key:
        S.ops += ["f", *key, "k", str(ESCAPE), "p", "k", str(ESCAPE | 0x80), "p"]
        g.poke([(0x5537E, bytes([ESCAPE | 0x80]))])
    else:
        S.ops += ["p", "p"]
    time.sleep(3)
    S.at(320, 300)
    S.see("the screen after it")
    S.held("the game after it")
    S.ours("world", "/tmp/end-world.bin")
    theirs, own = g.read(0x80108, 2), open("/tmp/end-world.bin", "rb").read()[-2:]
    print("  random numbers", theirs.hex(), own.hex())
    if how in ("world", "nobody"):
        S.tap(0x3C, b"mmap.")
        S.dosmap.compare([], "the world map after it", come_in=S.IN + S.ops, days=False)


if __name__ == "__main__":
    main()
