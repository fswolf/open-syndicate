#!/bin/sh
# cmhow.sh NAME...: for each shot, the way of reading the copy that makes the engine's
# whole picture the page's: as taken (in the wait before the pass's drawing); with the
# pass's tick still to run (SYNDUMP_TICKS_FIRST=1); taken during the drawing (the blink
# counted already; the selected agent's mark moved on before that) or after it (the
# scanner's ring spread too, by SCALE, default 8).
S=${SYNDUMP:-target/release/syndump}; D=${SYNDICATE_DATA:?}
for n in "$@"; do
  found="none of them"
  for how in "as taken:0:0:0:" "tick first:1:0:0:" "during the drawing, the marks made:0:0:0:1" "during the drawing, the blink counted:0:-1:0:1" "after the drawing:0:-1:-${SCALE:-8}:1"; do
    name=${how%%:*}; rest=${how#*:}; t=${rest%%:*}; rest=${rest#*:}; db=${rest%%:*}; rest=${rest#*:}; dp=${rest%%:*}; back=${rest#*:}
    if [ -n "$back" ]; then export SYNDUMP_MARKS_BACK=1; else unset SYNDUMP_MARKS_BACK; fi
    awk -v db="$db" -v dp="$dp" '$1=="scan"{print "scan", ($2+db+256)%256, $3+dp; next}{print}' "$n.ui" > "/tmp/$n.how.ui"
    SYNDUMP_TICKS_FIRST=$t SYNDUMP_RAW=/tmp/$n.how.raw "$S" panel "$D" "$n.bin" "/tmp/$n.how.ui" "${PAL:-HPAL02.DAT}" "/tmp/$n.how.png" > "/tmp/$n.how.out" || continue
    if python3 - "$n" <<'P'
import sys, os
n = sys.argv[1]
a = open(f"{n}.page", "rb").read(); b = open(f"/tmp/{n}.how.raw", "rb").read()
W = len(b) // 400
same = all(a[y * 640:y * 640 + W] == b[y * W:(y + 1) * W] for y in range(400))
shape = open(f"{n}.shape").read().strip() if os.path.exists(f"{n}.shape") else None
mine = open(f"/tmp/{n}.how.out").read().split()[-1]
sys.exit(0 if same and shape in (None, mine) else 1)
P
    then found="$name"; break; fi
  done
  unset SYNDUMP_MARKS_BACK
  echo "$n: $found"
done
