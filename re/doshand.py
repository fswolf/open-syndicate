#!/usr/bin/env python3
"""The player's hand (0x2C880) in the running original against the engine's.

  doshand.py rec NAME N [K:ACTION ...]   record
  doshand.py cmp NAME [PASSES]           replay in the engine and compare
  doshand.py snd NAME                    what each pass asks to be heard, compared (see `snd`)

rec: in one moment the mission buffer, the world map and the hand's variables
are copied (NAME.bin, NAME.bin.world, NAME.bin.roster, NAME.hand); then N samples 30 ms apart, each a copy
of the buffer and the hand taken in one moment and kept when the random-number
state has changed (NAME/<k>_<rng>.bin, .hand). Before sample K its actions:
  move:X:Y      the real mouse (xdotool), X Y in the game's 640 x 400
  down:L|R      a button goes down where the mouse is: written into the game
  up:L|R        as its mouse handler 0x2B2DC writes it, in the same moment as
                the sample (after the copy), so the pass that first sees it
                is known: the one after the copy's pass count (0x8010C)
  kdown:d|1|2|3|4|e|r|s|t, kup:…   a key's byte (0x5E284 + scan code), written
                the same way
  key:NAME      a real key, held for 250 ms (xdotool keydown/keyup) — real
                keys and mouse moves come when they come: the pass that
                first sees them is one of two
cmp: writes the script `syndump resume` replays (SYNDUMP_HAND; NAME.script) —
for each pass the mouse, what it was over and the keys as the copy of that
pass has them, and the buttons — then compares, pass by pass, the mission
buffer (dosdiff.py) and the hand's own variables.

Needs SYNDICATE_DATA; SYNDUMP names the syndump binary."""
import os, struct, subprocess, sys, time, signal

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import dosmem

M, ML = dosmem.MISSION, dosmem.MISSION_LEN
# (name, address, size) — the order of `ui` in syndump's hand script first.
BOX = [(f"a{n}", 0x55112 + 18 * n) for n in range(4)] + [("g", 0x55190)] + \
      [(f"w{n}", 0x55256 + 18 * n) for n in range(8)]
UI = [("mode", 0x5E120, 2), ("pick", 0x5E124, 2), ("chosen", 0x5E112, 2), ("slot", 0x5E11C, 2),
      ("panel_left", 0x5E116, 2), ("panel_right", 0x5E114, 2), ("left_click", 0x60B3F, 1),
      ("right_click", 0x60B3E, 1), ("click_x", 0x60B22, 2), ("click_y", 0x60B24, 2),
      ("left_held", 0x60B41, 1), ("right_held", 0x60B40, 1), ("scale", 0x552F8, 2)]
for name, at in BOX:
    UI += [(name + "_state", at, 2), (name + "_redraw", at + 0xA, 1)]
UI += [(f"fallen{n}", 0x5DF52 + 11 * n, 1) for n in range(4)] + [("selected", 0x5E552, 1)]
INP = [("mouse_x", 0x55390, 2), ("mouse_y", 0x55392, 2), ("person", 0x60B14, 2),
       ("vehicle", 0x60B12, 2), ("weapon", 0x60B1A, 2), ("last", 0x60B10, 2),
       ("at_x", 0x60B20, 2), ("at_y", 0x60B1E, 2), ("at_z", 0x60B1C, 2),
       ("key_d", 0x5E2A4, 1), ("key_1", 0x5E286, 1), ("key_2", 0x5E287, 1),
       ("key_3", 0x5E288, 1), ("key_4", 0x5E289, 1),
       ("key_e", 0x5E296, 1), ("key_r", 0x5E297, 1), ("key_s", 0x5E2A3, 1),
       ("key_t", 0x5E298, 1)]
KEYS = {"t": 0x5E298, "e": 0x5E296, "r": 0x5E297, "s": 0x5E2A3, "d": 0x5E2A4, "1": 0x5E286, "2": 0x5E287, "3": 0x5E288, "4": 0x5E289}
MORE = [("order_a", 0x605D4, 2), ("order_b", 0x605D6, 2), ("order_c", 0x605D8, 2),
        ("order_code", 0x605E1, 1), ("outcome", 0x60AFC, 1)]
# The three lines of words (0x60554, 0x60564, 0x60574), the objective last
# named and the word beside it.
WORDS = [(f"w{k}", 0x60554 + k, 1) for k in range(48)] + [("named", 0x5532E, 2), ("fresh", 0x5532C, 2)]
MORE += WORDS + [("lang", 0x5A50D, 1)]
# The pointer's routine (0x2CB40): the sprite's entry and the table's start (the
# shape is their difference over 6), a weapon under the mouse, its name.
PTR = [("ptr_at", 0x55324, 4), ("ptr_base", 0x55308, 4), ("over_weapon", 0x552FF, 1)] + \
      [(f"n{k}", 0x60584 + k, 1) for k in range(16)]
MORE += PTR
# Sound and the view: the view's two words; the rank and loudness playing, the tune, whether
# the tune of the mission's end is still due; the three things keys turn on and off (samples,
# tunes, the scanner's ring); whether there is anything to play samples and tunes on; the
# 72 Hz clock; the arrow keys; the blink's count and the scanner ring's spread; and the marks of the samples asked for (two bytes a sample).
SND = [("view_x", 0x80000, 2), ("view_y", 0x80002, 2), ("rank", 0x5BBE8, 1), ("loud", 0x5BBE9, 1),
       ("tune", 0x5BBEC, 1), ("tune_due", 0x5C354, 4), ("snd_on", 0x5537F, 1), ("music_on", 0x60B4D, 1),
       ("ring_on", 0x60B4B, 1), ("snd_device", 0x60B4A, 1), ("music_device", 0x60B49, 1),
       ("clock", 0x60AD8, 4), ("key_up", 0x5E2CC, 1), ("key_left", 0x5E2CF, 1), ("key_down", 0x5E2D4, 1),
       ("key_right", 0x5E2D1, 1), ("blink", 0x60B46, 1), ("pulse", 0x53EF4, 2), ("asked", 0x61BEC, 512)]
MORE += SND


def marks(v):
    """The samples marked in the 512 bytes at 0x61BEC, read as one number."""
    b = v.to_bytes(512, "little")
    return [n for n in range(256) if b[2 * n]]


def pointer_line(h):
    return f"pointer {(h['ptr_at'] - h['ptr_base']) // 6} {h['over_weapon']} " + " ".join(str(h[f"n{k}"]) for k in range(16))


def words_line(h):
    return "words " + " ".join(str(h[n]) for n, _, _ in WORDS)
# Drawing has not happened yet in a copy taken in the wait; these it changes.
DRAWN = {n for n, _, _ in UI if n.endswith("_redraw") or n.startswith("fallen")}


def x(*a):
    subprocess.run(["xdotool", *map(str, a)], env=dict(os.environ, DISPLAY=":9"), check=True)


def window():
    out = subprocess.run(["xdotool", "search", "--name", "DOSBox"], capture_output=True, text=True,
                         env=dict(os.environ, DISPLAY=":9")).stdout.split()
    return out[0]


class Taker:
    def __init__(self):
        self.g = dosmem.Game()

    def take(self, pokes=(), world=False):
        """One moment: the buffer, the hand (and the world map); then the pokes."""
        g = self.g
        os.kill(g.pid, signal.SIGSTOP)
        try:
            time.sleep(0.01)
            with open(f"/proc/{g.pid}/mem", "r+b", 0) as mem:
                def rd(addr, n):
                    mem.seek(g.host(addr))
                    return mem.read(n)
                buf = rd(M, ML)
                hand = {n: int.from_bytes(rd(a, s), "little") for n, a, s in UI + INP + MORE}
                wld = g._world(mem) if world else None
                # With the samples turned off (0x5537F) nothing takes the marks of the
                # samples asked for away: they are cleared here at every look, so each
                # look shows what was asked for since the last.
                if not hand["snd_on"]:
                    mem.seek(g.host(0x61BEC))
                    mem.write(bytes(512))
                for addr, data in pokes(hand) if callable(pokes) else pokes:
                    mem.seek(g.host(addr))
                    mem.write(data)
            return buf, hand, wld
        finally:
            os.kill(g.pid, signal.SIGCONT)


def write_hand(path, hand, extra=""):
    with open(path, "w") as f:
        for k, v in hand.items():
            f.write(f"{k} {v}\n")
        f.write(extra)


def read_hand(path):
    out, events = {}, []
    for line in open(path):
        k, *v = line.split()
        if k == "event":
            events.append(v)
        else:
            out[k] = int(v[0])
    return out, events


def rec(name, n, actions):
    t = Taker()
    win = window()
    plan = {}
    for a in actions:
        k, *what = a.split(":")
        plan.setdefault(int(k), []).append(what)
    os.makedirs(name, exist_ok=True)
    for f in os.listdir(name):
        os.remove(os.path.join(name, f))
    buf, hand, wld = t.take(world=True)
    open(name + ".bin", "wb").write(buf)
    open(name + ".bin.world", "wb").write(wld)
    local = t.g.read(0x60B16, 2)[0]
    open(name + ".bin.roster", "wb").write(t.g.read(0x5E49C + dosmem.PLAYER_LEN * local + 0x11D, 18 * 40))
    write_hand(name + ".hand", hand)
    last, kept = struct.unpack_from("<H", buf, 0)[0], 0
    heard = open(name + ".asked", "w")
    for k in range(n):
        log, pokes = "", []
        for what in plan.get(k, []):
            if what[0] == "move":
                # The window shows the 640 x 400 screen 640 x 480.
                x("mousemove", "--window", win, int(what[1]) + 1, round(int(what[2]) * 1.2) + 1)
            elif what[0] == "key":
                x("keydown", "--window", win, what[1])
                plan.setdefault(k + 8, []).append(["keyup", what[1]])
            elif what[0] == "keyup":
                x("keyup", "--window", win, what[1])
            else:
                pokes.append(what)

        def handler(h, pokes=pokes):
            # 0x2B2DC as `Ui::press` has it: a click and its place unless the
            # button is down or a click is waiting; the held flag.
            out = []
            for kind, b in pokes:
                if kind in ("kdown", "kup"):
                    out.append((KEYS[b], bytes([kind == "kdown"])))
                    continue
                click, held = (0x60B3F, 0x60B41) if b == "L" else (0x60B3E, 0x60B40)
                cname, hname = ("left_click", "left_held") if b == "L" else ("right_click", "right_held")
                if kind == "down":
                    if not h[hname] and not h[cname]:
                        out += [(click, b"\x01"), (0x60B22, struct.pack("<H", h["mouse_x"])),
                                (0x60B24, struct.pack("<H", h["mouse_y"]))]
                    out.append((held, b"\x01"))
                else:
                    out.append((held, b"\x00"))
            return out

        buf, hand, _ = t.take(pokes=handler)
        for kind, b in pokes:
            log += f"event {kind} {b} {hand['mouse_x']} {hand['mouse_y']}\n"
        seed, _, count = struct.unpack_from("<HHH", buf, 0)
        hand["count"] = count
        # Every look, kept or not: its pass count and what had been asked for.
        # And the arrow keys and the mouse then: what the drawing that ends the pass goes by.
        arrows = sum(b for b, k in ((1, "key_up"), (2, "key_left"), (4, "key_down"), (8, "key_right")) if hand[k])
        heard.write(f"{count} {' '.join(map(str, marks(hand['asked'])))} | {arrows} {hand['mouse_x']} {hand['mouse_y']}\n")
        if seed != last or log:
            # A copy with buttons in it is kept even where the pass is the same.
            tag = f"{name}/{kept:04}_{seed:04x}" + ("" if seed != last else "_e")
            if seed != last:
                open(tag + ".bin", "wb").write(buf)
            write_hand(tag + ".hand", hand, log)
            last, kept = seed, kept + 1
        time.sleep(0.03)
    print(f"{name}: {kept} copies kept of {n} samples")


def script(name, drawn=False):
    """The engine's script, and the copies by pass: {pass: (file, hand)}.

    drawn: the first copy was taken after its pass's drawing, not in the wait before it —
    the blink is counted and the scanner's ring spread once more than the engine, which
    does that drawing itself, should start with."""
    start, _ = read_hand(name + ".hand")
    first = struct.unpack_from("<HHH", open(name + ".bin", "rb").read(6), 0)[2]
    lines = ["ui " + " ".join(str(start[n]) for n, _, _ in UI)]
    s8 = lambda v: v - 0x100 if v & 0x80 else v
    if "view_x" in start:
        lines.append(f"view {start['view_x']} {start['view_y']}")
        back = (1, start["scale"]) if drawn and start["pulse"] >= start["scale"] else (0, 0)
        lines.append(f"scan {(start['blink'] - back[0]) & 0xFF} {start['pulse'] - back[1]}")
        lines.append(f"sound {start['snd_on']} {start['music_on']} {start['ring_on']} {start['rank']} "
                     f"{start['loud']} {s8(start['tune'])} {start['tune_due']} {start['music_device']}")
    if "w0" in start:
        lines.append(f"lang {dosmem.LANGUAGE if dosmem.ALONE else start.get('lang', 0)}")
        lines.append(words_line(start))
    if "ptr_at" in start:
        lines.append(pointer_line(start))
    copies, keys, per_pass = {}, [], {}
    for f in sorted(os.listdir(name)):
        if not f.endswith(".hand"):
            continue
        h, events = read_hand(f"{name}/{f}")
        p = (h["count"] - first) & 0xFFFF
        for kind, b, mx, my in events:
            # Seen by 0x2C880 of the pass after the copy's.
            if kind in ("kdown", "kup"):
                keys.append((p + 1, b, kind == "kdown"))
                continue
            lines.append(f"e {p + 1} {int(kind == 'down')} {int(b == 'R')} {mx} {my}")
        if f.endswith("_e.hand") or p in copies or p == 0:
            continue
        copies[p] = (f[:-5], h)
        per_pass[p] = h
    # Keys written into the game are down from the pass after their copy to
    # the pass of the copy that lets them go; real ones as the copies show.
    down = set()
    for p in range(1, max(per_pass, default=0) + 1):
        for at, b, on in keys:
            if at == p:
                (down.add if on else down.discard)(b)
        h = per_pass.get(p)
        if h is None:
            continue
        real = {b for b, name in (("d", "key_d"), ("1", "key_1"), ("2", "key_2"), ("3", "key_3"),
                                  ("4", "key_4"), ("e", "key_e"), ("r", "key_r"),
                                  ("s", "key_s"), ("t", "key_t")) if h.get(name)} if not keys else set()
        on = down | real
        key = next((k for k in range(1, 5) if str(k) in on), 0)
        s16 = lambda v: v - 0x10000 if v & 0x8000 else v
        lines.append(f"p {p} {h['mouse_x']} {h['mouse_y']} {h['person']} {h['vehicle']} {h['weapon']} "
                     f"{h['last']} {s16(h['at_x'])} {s16(h['at_y'])} {s16(h['at_z'])} {int('d' in on)} {key} {int({'e', 'r', 's'} <= on)} "
                     f"{int({'e', 't'} <= on)}")
    # The view is moved by the drawing that ends a pass, with the arrow keys and the mouse
    # as they are then: the last look of that pass has them (a key or a move made by this
    # tool comes just before a look, so the first look of the next pass can show what that
    # drawing never saw). The line is numbered as the engine reads it: the pass after.
    if os.path.exists(name + ".asked"):
        last = {}
        for line in open(name + ".asked"):
            if "|" in line:
                last[(int(line.split()[0]) - first) & 0xFFFF] = line.split("|")[1].split()
        for c, (bits, mx, my) in sorted(last.items()):
            lines.append(f"k {c + 1} {bits} {mx} {my}")
    # The tune of the mission's end: the pass by which the original found it played out
    # (the word at 0x5C354 back to 0) — which the engine has to be told.
    due = start.get("tune_due", 0)
    for q, h in sorted(per_pass.items()):
        if due and not h.get("tune_due", 0):
            lines.append(f"over_tune {q}")
        due = h.get("tune_due", 0)
    # The clock at each copy: by it and its length the engine's side reckons when a sample
    # has played out.
    for q, h in sorted(per_pass.items()):
        if "clock" in h:
            lines.append(f"c {q} {h['clock']}")
    # The original's view at each copy, for where a key reached it a pass apart.
    s16 = lambda v: v - 0x10000 if v & 0x8000 else v
    for q, h in sorted(per_pass.items()):
        if "view_x" in h:
            lines.append(f"v {q} {s16(h['view_x'])} {s16(h['view_y'])}")
    open(name + ".script", "w").write("\n".join(lines) + "\n")
    return copies


def cmp(name, limit=None):
    S = os.environ.get("SYNDUMP", "target/release/syndump")
    D = os.environ["SYNDICATE_DATA"]
    copies = script(name)
    env = dict(os.environ, SYNDUMP_HAND=name + ".script", SYNDUMP_HAND_OUT=f"/tmp/hand.{os.getpid()}")
    same = total = shown = 0
    for p in sorted(copies):
        if limit and p > limit:
            break
        f, h = copies[p]
        snap = subprocess.run([S, "resume", D, name + ".bin", str(p)], env=env, capture_output=True, text=True)
        if snap.returncode:
            print(f"pass {p}: syndump: {snap.stderr.strip()}")
            break
        open(f"/tmp/snap.{os.getpid()}", "w").write(snap.stdout)
        ui_line, order_line, outcome, said, pointer = open(env["SYNDUMP_HAND_OUT"]).read().splitlines()
        mine = dict(zip([n for n, _, _ in UI], map(int, ui_line.split()[1:])))
        rng = int(snap.stdout.split("\n", 1)[0].split(",")[1])
        notes = []
        if f"{rng:04x}" != f.split("_")[1]:
            notes.append(f"random numbers: original {f.split('_')[1]}, engine {rng:04x}")
        d = subprocess.run([sys.executable, f"{HERE}/dosdiff.py", f"{name}/{f}.bin", f"/tmp/snap.{os.getpid()}"],
                           capture_output=True, text=True).stdout
        bad = sum(int(l.split()[3]) for l in d.splitlines()
                  if l.split(":")[0] in ("people", "cars", "statics", "weapons", "effects"))
        if bad:
            notes.append(f"{bad} records differ")
        # The hand: a copy in the wait has not been drawn; one taken later in
        # the pass has, so for what drawing changes either value will do.
        for n, _, _ in UI:
            o, e = h[n], mine[n]
            if n in DRAWN and o != e:
                after = max(e - 1, 0) if n.endswith("_redraw") else e
                if o == after or (n.startswith("fallen") and o in (e, e + 1)):
                    continue
            if o != e:
                notes.append(f"{n}: original {o}, engine {e}")
        if "w0" in h and words_line(h) != said:
            text = lambda v: bytes(v[:48]).decode("latin1").replace("\0", "~")
            o, e = [h[n] for n, _, _ in WORDS], list(map(int, said.split()[1:]))
            notes.append(f"words: original {text(o)!r} {o[48:]}, engine {text(e)!r} {e[48:]}")
        if "ptr_at" in h and pointer_line(h) != pointer:
            notes.append(f"pointer: original {pointer_line(h)[8:60]}, engine {pointer[8:60]}")
        if h["outcome"] != int(outcome.split()[1]):
            notes.append(f"outcome: original {h['outcome']}, engine {outcome.split()[1]}")
        total += 1
        same += not notes
        code, a, b, c = map(int, order_line.split()[1:])
        made = f"  order {code:#x} ({a}, {b}, {c})" if code else ""
        # Every pass with an order (but the group mode's empty 0x20) and the
        # first passes that differ; all of them with DOSHAND_ALL set.
        shown += bool(notes)
        if (made and (code, a, b, c) != (0x20, 0, 0, 0)) or (notes and (shown <= 6 or "DOSHAND_ALL" in os.environ)):
            print(f"pass {p} = {f}:{made} " + ("; ".join(notes)[:300] if notes else "same"))
    print(f"{name}: {same} of {total} passes the same in every record and in the hand")


def snd(name):
    """What each pass asks for, the engine against the original.

    The original with its samples turned off (byte 0x5537F: `dosmem.py poke 0x5537f 00`), so
    that nothing takes the marks away but the recording, which clears them at every look.
    A look with pass count c can hold what pass c's tick asked for, and what the drawing
    of pass c - 1 or of pass c did, depending on where in the pass it fell. So, with the
    engine's tick and drawing kept apart: everything the engine's tick of a pass asks for
    must be in the original's looks of that pass; everything in those looks must be the
    engine's tick's or one of the two drawings'; and everything a drawing asks for must be
    in the looks of its pass or the next. (A pass with no look in it counts with the next
    that has one.) The view and the tune are compared too."""
    # A first copy taken after its pass's drawing shows as the ring's sound a pass early.
    for drawn in (False, True):
        bad, said = snd_as(name, drawn)
        if not bad:
            break
    if bad:
        bad, said = snd_as(name, False)
    print("\n".join(said) + (" (the first copy read as taken after its pass's drawing)" if drawn and not bad else ""))


def snd_as(name, drawn):
    S = os.environ.get("SYNDUMP", "target/release/syndump")
    D = os.environ["SYNDICATE_DATA"]
    copies = script(name, drawn)
    said = []
    start, _ = read_hand(name + ".hand")
    if start["snd_on"]:
        sys.exit("the samples were on in this recording: the marks were not kept")
    first = struct.unpack_from("<HHH", open(name + ".bin", "rb").read(6), 0)[2]
    looks = {}
    for line in open(name + ".asked"):
        c, *v = map(int, line.split("|")[0].split())
        looks.setdefault((c - first) & 0xFFFF, set()).update(v)
    last = max(copies)
    out = f"/tmp/sound.{os.getpid()}"
    env = dict(os.environ, SYNDUMP_HAND=name + ".script", SYNDUMP_SOUND_OUT=out)
    run = subprocess.run([S, "resume", D, name + ".bin", str(last)], env=env, capture_output=True, text=True)
    if run.returncode:
        sys.exit(f"syndump: {run.stderr.strip()}")
    tick, draw, view, tune = {}, {}, {}, {}
    edges = 0
    for line in open(out):
        w = line.split()
        p = int(w[0])
        if w[1] == "view":
            edges += 1
            continue
        sets = [set(map(int, x.split(","))) if x else set() for x in
                (line.split("[")[1].split("]")[0], line.split("[")[2].split("]")[0])]
        # The line of pass p has the drawing that ended pass p - 1.
        draw[p - 1], tick[p] = sets
        view[p] = (int(w[-2]), int(w[-1]))
        tune[p] = int(w[w.index("tune") + 1])
    bad, asked_e, asked_o, views, tunes = 0, 0, 0, 0, 0
    prev = 0  # the last pass before this one that has looks
    for p in range(1, last + 1):
        o = looks.get(p, set())
        # A pass the recording has no look in (a slow one): what it asked for is in the
        # next pass's looks.
        between = range(prev + 1, p + 1)
        t = set().union(*(tick.get(q, set()) for q in between))
        mid = set().union(set(), *(draw.get(q, set()) for q in range(prev + 1, p)))
        d0, d1 = draw.get(prev, set()), draw.get(p, set())
        notes = []
        if p in looks:
            if (t | mid) - o:
                notes.append(f"the engine asks for {sorted((t | mid) - o)}, the original does not")
            if o - t - mid - d0 - d1:
                notes.append(f"the original asks for {sorted(o - t - mid - d0 - d1)}, the engine does not")
            missing = d0 - looks.get(prev, set()) - o
            if missing and prev:
                notes.append(f"the engine's drawing of pass {prev} asks for {sorted(missing)}, the original does not")
            prev = p
        h = copies.get(p, (None, None))[1]
        if h:
            s16 = lambda v: v - 0x10000 if v & 0x8000 else v
            ov = (s16(h["view_x"]), s16(h["view_y"]))
            views += 1
            if ov != view[p]:
                notes.append(f"view: original {ov}, engine {view[p]}")
            if h["music_device"]:
                tunes += 1
                ot = h["tune"] - 0x100 if h["tune"] & 0x80 else h["tune"]
                if ot != tune[p]:
                    notes.append(f"tune: original {ot}, engine {tune[p]}")
        asked_e += len(t) + len(d1)
        asked_o += len(o)
        bad += bool(notes)
        if notes and bad <= 8:
            said.append(f"pass {p}: " + "; ".join(notes))
        elif (o or t) and "DOSHAND_ALL" in os.environ:
            said.append(f"pass {p}: original {sorted(o)}, engine tick {sorted(t)} drawing {sorted(d1 | mid)}")
    seen = sorted(set().union(*looks.values())) if looks else []
    said.append(f"{name}: {last} passes, {last - bad} without a difference; the engine asked {asked_e} times, "
                f"the original's looks show {asked_o}; samples heard {seen}; views compared {views} "
                f"({edges} taken from the original, a key or the mouse seen a pass apart), tunes {tunes}")
    return bad, said


def play(name):
    """Which sample plays, the engine against the original — recorded with the samples on.

    Compared at every copy: the rank and the loudness of what plays (0x5BBE8, 0x5BBE9) and
    the tune. The engine is not told when a sample has played out: its side takes a sample
    started at one copy's clock as played out by the first copy whose clock is the
    sample's length on (SYNDUMP_SOUND_LATENCY counts more)."""
    # As in `snd`: a first copy taken after its pass's drawing has the scanner's ring a
    # pass on; the reading with fewer differences is shown.
    (bad, said), (bad2, said2) = play_as(name, False), play_as(name, True)
    if bad2 < bad:
        said = said2[:-1] + [said2[-1] + " (the first copy read as taken after its pass's drawing)"]
    print("\n".join(said))


def play_as(name, drawn):
    S = os.environ.get("SYNDUMP", "target/release/syndump")
    D = os.environ["SYNDICATE_DATA"]
    copies = script(name, drawn)
    said = []
    start, _ = read_hand(name + ".hand")
    if not start["snd_on"]:
        sys.exit("the samples were off in this recording")
    last = max(copies)
    out = f"/tmp/sound.{os.getpid()}"
    env = dict(os.environ, SYNDUMP_HAND=name + ".script", SYNDUMP_SOUND_OUT=out)
    run = subprocess.run([S, "resume", D, name + ".bin", str(last)], env=env, capture_output=True, text=True)
    if run.returncode:
        sys.exit(f"syndump: {run.stderr.strip()}")
    mine, started = {}, {}
    for line in open(out):
        w = line.split()
        if w[1] == "view":
            continue
        at = w.index("playing")
        mine[int(w[0])] = (int(w[at + 1]), int(w[at + 2]), int(w[w.index("tune") + 1]))
        started[int(w[0])] = int(w[w.index("started") + 1])
    bad = total = early = 0
    # What was playing when the recording began ends when it ends: the engine's side
    # cannot know, so the comparison begins at the first copy where the two agree after
    # the original's rank has changed.
    begun = start["rank"] == 0
    for p in sorted(copies):
        h = copies[p][1]
        tune = h["tune"] - 0x100 if h["tune"] & 0x80 else h["tune"]
        theirs = (h["rank"], h["loud"], tune)
        if not begun:
            begun = h["rank"] != start["rank"] and theirs == mine[p]
            if not begun:
                continue
        # A copy that still has marks set was taken before its pass's samples were dealt
        # with (0x388F0 takes every mark off): it shows what played a pass earlier.
        if marks(h["asked"]):
            early += 1
            if theirs == mine.get(p - 1):
                continue
        total += 1
        if theirs != mine[p]:
            bad += 1
            if bad <= 10:
                said.append(f"pass {p} (clock {h['clock']}): original plays rank {theirs[0]} loud {theirs[1]} tune {theirs[2]}, "
                            f"engine rank {mine[p][0]} loud {mine[p][1]} tune {mine[p][2]}")
        elif started[p] and "DOSHAND_ALL" in os.environ:
            said.append(f"pass {p} (clock {h['clock']}): sample {started[p]} started, rank {mine[p][0]}")
    starts = sorted(set(v for v in started.values() if v))
    said.append(f"{name}: {total} copies compared, {total - bad} with the same rank, loudness and tune; "
                f"{early} more taken before their pass's samples were dealt with; "
                f"{sum(1 for v in started.values() if v)} samples started by the engine: {starts}")
    return bad, said


if __name__ == "__main__":
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    if sys.argv[1] == "rec":
        rec(sys.argv[2], int(sys.argv[3]), sys.argv[4:])
    elif sys.argv[1] == "snd":
        snd(sys.argv[2])
    elif sys.argv[1] == "play":
        play(sys.argv[2])
    else:
        cmp(sys.argv[2], int(sys.argv[3]) if len(sys.argv) > 3 else None)
