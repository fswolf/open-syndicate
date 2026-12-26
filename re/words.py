#!/usr/bin/env python3
"""words.py FOLDER: every phrase in the source set beside the original's own
programs, in all five languages. FOLDER has SYNDICAT/ and DATADISK/, each with
MAIN.EXE (English, French and Italian side by side), GMAIN.EXE (German) and
SMAIN.EXE (Spanish), and INTRO.EXE, GINTRO.EXE and SINTRO.EXE beside them.

The three programs have the same code and the same tables, but where MAIN.EXE
has three pointers for a phrase the other two have one: the phrase of the same
number is the same phrase. A phrase of the source has to be one of the table's
in both games, or be one of those that only one of them has: those are listed.
"""
import glob, os, re, struct, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from le import Img

GAMES = {"SYNDICAT": [(0x541A4, 220), (0x54C00, 6)], "DATADISK": [(0x6410C, 227), (0x64BBC, 6)]}


def text(im, at):
    o = im.obj(at)
    start = at - o["base"]
    return bytes(o["mem"][start : o["mem"].index(0, start)]).decode("cp437")


def runs(im):
    """Where pointers stand side by side in the data: the first of each run, how many."""
    data = im.objs[1]
    at = sorted(a for a, t in im.fixups if isinstance(t, int) and data["base"] <= a < data["base"] + data["vsize"])
    out = []
    for a in at:
        if out and a == out[-1][0] + 4 * out[-1][1]:
            out[-1][1] += 1
        else:
            out.append([a, 1])
    return out


def pointed(im, at, n):
    return [text(im, im.u32(at + 4 * k)) for k in range(n)]


def phrases(folder, game):
    main, german, spanish = (Img(f"{folder}/{game}/{e}.EXE") for e in ("MAIN", "GMAIN", "SMAIN"))
    out = []
    for at, n in GAMES[game]:
        assert [at, 3 * n] in runs(main), "MAIN.EXE's phrases are elsewhere"
        three = pointed(main, at, 3 * n)
        one = [pointed(im, next(a for a, k in runs(im) if k == n), n) for im in (german, spanish)]
        out += [tuple(three[3 * k : 3 * k + 3] + [one[0][k], one[1][k]]) for k in range(n)]
    return out


def captions(folder, game):
    """INTRO.EXE's table (0x20ED8) has twelve bytes a caption; so do the others', the last eight of them 0."""
    three = Img(f"{folder}/{game}/INTRO.EXE")
    one = []
    for e in ("GINTRO", "SINTRO"):
        im = Img(f"{folder}/{game}/{e}.EXE")
        at = [a for a, n in runs(im) if n == 1]
        table = next(a for a in at if all(a + 12 * k in at for k in range(20)))
        one.append([text(im, im.u32(table + 12 * k)) for k in range(20)])
    return [tuple(pointed(three, 0x20ED8 + 12 * k, 3) + [one[0][k], one[1][k]]) for k in range(20)]


STRING = r'"((?:[^"\\]|\\.)*)"'
PHRASE = re.compile(
    r"phrase!\[\s*" + r"\s*,\s*".join([STRING] * 5) + r"\s*,?\s*\](?:\s*\.revolt_spanish\(\s*codes!\(" + STRING + r"\))?"
)


def source():
    for path in sorted(glob.glob(HERE + "/../crates/syn-*/src/**/*.rs", recursive=True)):
        code = open(path, encoding="utf-8").read().split("#[cfg(test)]")[0]
        if path.endswith(("language.rs", "_tests.rs")):
            continue
        for m in PHRASE.finditer(code):
            *said, revolt = (s and s.replace("\\u{a0}", "\xa0") for s in m.groups())
            yield os.path.basename(path), tuple(said), tuple(said[:4] + [revolt or said[4]])
        left = len(re.findall(r"phrase!\[", code)) - len(PHRASE.findall(code))
        if left:
            sys.exit(f"{path}: {left} phrases that this script cannot read")


if __name__ == "__main__":
    folder = sys.argv[1]
    first, second = (phrases(folder, g) for g in GAMES)
    films = [captions(folder, g) for g in GAMES]
    assert films[0] == films[1], "the two games' captions differ"
    n = bad = 0
    seen = [set(), set()]
    for name, one, two in source():
        n += 1
        table = [films[0], films[1]] if name == "intro.rs" else [first, second]
        there = one in table[0], two in table[1]
        seen[0].add(one), seen[1].add(two)
        if there == (True, True):
            continue
        # The things to carry that are not the same in the two games, and the air raid.
        if any(there) and (name in ("gear.rs", "pointer.rs") or not there[0]):
            print(f"{name}: only in the {'first game' if there[0] else 'data disk'}: {one}")
            continue
        bad += 1
        print(f"BAD {name}: {one} / {two[4]}: first game {there[0]}, data disk {there[1]}")
    for k, table in enumerate((first, second)):
        print("not in the source,", ("first game:", "data disk:")[k], sorted({p[0] for p in table if p not in seen[k]}))
    print(f"{n} phrases in five languages, {bad} not the original's")
    sys.exit(bad != 0)
