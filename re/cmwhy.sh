#!/bin/sh
# cmwhy.sh NAME: a shot whose scanner differs - was the copy taken during the pass's
# drawing (the blink already counted, the ring not yet spread) or after it (both)?
# Draws the panel with the count one less, and with the ring's spread SCALE (default 8)
# less as well, and counts the scanner's differing pixels for each.
S=${SYNDUMP:-target/release/syndump}; D=${SYNDICATE_DATA:?}
for v in "-1 0" "-1 -${SCALE:-8}"; do set -- "$1" $v
  awk -v db="$2" -v dp="$3" '$1=="scan"{print "scan", ($2+db+256)%256, $3+dp; next}{print}' "$1.ui" > "/tmp/$1.ui"
  SYNDUMP_RAW=/tmp/$1.raw2 "$S" panel "$D" "$1.bin" "/tmp/$1.ui" "${PAL:-HPAL02.DAT}" "/tmp/$1.b.png" || exit 1
  python3 - "$1" "$2 $3" <<'P'
import sys
n = sys.argv[1]
a = open(f"{n}.page", "rb").read()
b = open(f"/tmp/{n}.raw2", "rb").read()
print(n, "blink, ring by", sys.argv[2], ":", sum(a[y * 640 + x] != b[y * 128 + x] for y in range(272, 400) for x in range(128)))
P
done
