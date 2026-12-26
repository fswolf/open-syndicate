#!/usr/bin/env python3
"""Set the port's music beside a capture of the original's.

  dromatch.py FILE.dro STEPS TUNE [STEPS TUNE]...
  dromatch.py FILE.dro ? TUNE ? TUNE STEPS TUNE     (a ?: how long that tune played is looked for)

FILE.dro is DOSBox's raw capture of the writes to the card (see dro.py),
armed before the mission starts: it begins at the first note, with the
registers as they stand then, and from there has every write that changes a
register. The rest is what `syndump music` is to play: each tune and for how
many 120ths of a second. The port's writes are cut down the same way (a write
that leaves its register as it was is dropped), the registers at the first
note are compared, then the writes one by one; the times are compared too,
the capture's being in thousandths of a second from its start.

The capture does not say on which 120th the game called for a new tune. For a
"?" the tune is played on alone: the place where the capture leaves it gives
the time to within a few steps, and each step near it is tried with the next
tune after it: the one after which the writes agree longest (a write more
than 60 ms out of place not counting; and, of those, with the times closest)
is kept.

Needs SYNDUMP and SYNDICATE_DATA."""
import os, subprocess, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import dro


def ours(plan):
    out = subprocess.run([os.environ["SYNDUMP"], "music", os.environ["SYNDICATE_DATA"], *plan],
                         capture_output=True, text=True)
    if out.returncode:
        sys.exit(out.stderr)
    cache, kept = {}, []
    for line in out.stdout.split("\n"):
        if line:
            step, reg, value = line.split()
            step, reg, value = int(step), int(reg, 16), int(value, 16)
            if cache.get(reg) != value:
                kept.append((step, reg, value, dict(cache) if 0xB0 <= reg <= 0xB8 and value & 0x20 and not any(
                    0xB0 <= r <= 0xB8 and v & 0x20 for _, r, v, _ in kept) else None))
                cache[reg] = value
    return kept


def logged(r):
    """The registers DOSBox's capture keeps (the chip has no others)."""
    if r in (1, 8, 0xBD):
        return True
    if 0x20 <= r <= 0x95 or 0xE0 <= r <= 0xF5:
        return r & 0x1F in (*range(0, 6), *range(8, 14), *range(16, 22))
    return 0xA0 <= r <= 0xA8 or 0xC0 <= r <= 0xC8


def main():
    name, plan = sys.argv[1], sys.argv[2:]
    for i in range(0, len(plan), 2):
        if plan[i] != "?":
            continue
        known = plan[:i]
        gone = sum(int(n) for n in known[::2])
        _, at, _ = match(name, known + ["100000", plan[i + 1]], False)
        after = ["100000", plan[i + 3]]

        def good(n):
            same, _, late = match(name, known + [str(n), plan[i + 1]] + after, False)
            return same, -late

        plan[i] = str(max(range(max(1, at - gone - 6), at - gone + 7), key=good))
        print(f"tune {plan[i + 1]} for {plan[i]} steps, then tune {plan[i + 3]}")
    match(name, plan, True)


def match(name, plan, say):
    hardware, theirs = dro.read(name)
    theirs = [(ms, reg, value) for ms, chip, reg, value in theirs if chip == 0]
    # The capture's start: the registers, then the note that set it off.
    first = next(i for i, (_, reg, value) in enumerate(theirs) if 0xB0 <= reg <= 0xB8 and value & 0x20)
    stood = {reg: value for _, reg, value in theirs[:first]}
    live = theirs[first:]
    mine = ours(plan)
    start = next(i for i, w in enumerate(mine) if w[3] is not None)
    before = mine[start][3]
    differ = [r for r in range(256) if logged(r) and before.get(r, 0) != stood.get(r, 0)]
    mine = mine[start:]
    same, late = 0, 0.0
    for (ms, reg, value), (step, r, v, _) in zip(live, mine):
        apart = abs((ms - live[0][0]) - (step - mine[0][0]) * 1000 / 120)
        # While looking for a "?": the same write at another time is not the same
        # (a tune stopped and started again writes much of what it would have).
        if (reg, value) != (r, v) or (not say and apart > 60):
            break
        same += 1
        late = max(late, apart)
    if not say:
        # How many agree, and the step the capture's next write falls on.
        at = live[min(same, len(live) - 1)][0] - live[0][0]
        return same, mine[0][0] + round(at * 120 / 1000), late
    print(f"registers at the first note: {'the same' if not differ else 'DIFFER at ' + ' '.join(f'{r:02x}' for r in differ)}")
    print(f"writes: {len(live)} in the capture, {len(mine)} from the port, the first {same} the same; "
          f"times within {late:.0f} ms")
    if same < min(len(live), len(mine)):
        for k in range(max(0, same - 3), min(same + 6, len(live), len(mine))):
            ms, reg, value = live[k]
            step, r, v, _ = mine[k]
            mark = "" if (reg, value) == (r, v) else "   <--"
            print(f"  {k:5}  {ms - live[0][0]:7} ms {reg:02x}={value:02x}   step {step - mine[0][0]:6} "
                  f"({(step - mine[0][0]) * 1000 // 120} ms) {r:02x}={v:02x}{mark}")


main()
