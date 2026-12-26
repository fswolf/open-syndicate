#!/bin/sh
# cmscan.sh NAME [take]: the engine's panel for a shot of re/dosshot.py (NAME.bin,
# NAME.ui, NAME.page in the current directory; `take` makes the shot first, from the
# running original), compared with the original's page colour number by colour number:
# the scanner (rows 272..399) and the rest of the panel; and the pointer's shape. PAL names the palette for the
# picture left in /tmp/NAME.png (default HPAL02.DAT, the first mission's).
S=${SYNDUMP:-target/release/syndump}; D=${SYNDICATE_DATA:?}; HERE=$(dirname "$0")
[ "$2" = take ] && { python3 "$HERE/dosshot.py" "$1" || exit 1; }
SYNDUMP_RAW=/tmp/$1.raw "$S" panel "$D" "$1.bin" "$1.ui" "${PAL:-HPAL02.DAT}" "/tmp/$1.png" > "/tmp/$1.out" || exit 1
python3 - "$1" <<'P'
import sys
n = sys.argv[1]
a = open(f"{n}.page", "rb").read()
b = open(f"/tmp/{n}.raw", "rb").read()
W = len(b) // 400  # 128: the panel alone; 640: the map too (a `view` line in NAME.ui)
bad = [(x, y - 272) for y in range(272, 400) for x in range(128) if a[y * 640 + x] != b[y * W + x]]
top = sum(a[y * 640 + x] != b[y * W + x] for y in range(272) for x in range(128))
said = [l.split()[1:49] for l in open(f"{n}.ui") if l.startswith("words ")]
said = repr(bytes(map(int, said[0])).decode("latin1")) if said else "(not recorded)"
import os
mine = open(f"/tmp/{n}.out").read().split()[-1]
theirs = open(f"{n}.shape").read().strip() if os.path.exists(f"{n}.shape") else "?"
if W == 640:
    m = [(x, y) for y in range(400) for x in range(128, 640) if a[y * 640 + x] != b[y * 640 + x]]
    print(n, "map pixels differing from the page:", len(m), m[:6])
print(n, "scanner pixels differing from the page:", len(bad), bad[:8], "| rest of the panel:", top,
      "| pointer:", theirs, "engine", mine, "| said:", said)
P
