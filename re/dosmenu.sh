#!/bin/sh
# dosmenu.sh X Y [X Y]... : with the original standing at its main menu
# (re/dosmem.py's DOSBox), put the mouse at each place in turn and set
# the page it shows (0x55368) beside `syndump menu` given the same places.
# The page is read while the original runs, so a reading can fall in the
# middle of a pass's drawing: each place is read until it agrees, at
# most 8 times, and the fewest different bytes are what is reported.
cd "$(dirname "$0")/.." || exit 1
# Ours comes in by the title, a click and two passes, the first of which
# has no title yet.
# The mouse goes to the bottom right corner first: the pointer leaves a
# pixel there that the original never clears, so that both start alike
# whatever the original's mouse did before.
set -- 638 398 "$@"
hist=""
while [ $# -ge 2 ]; do
  x=$1; y=$2; shift 2; hist="$hist m $x $y p"
  python3 re/dosmem.py poke 0x55390 "$(printf '%02x%02x%02x%02x' $((x&255)) $((x>>8)) $((y&255)) $((y>>8)))" >/dev/null
  sleep 0.5
  ./target/release/syndump menu "$SYNDICATE_DATA" /tmp/menu-ours.bin title d 1 1 u p p $hist >/dev/null || exit 1
  best=64000
  for t in 1 2 3 4 5 6 7 8; do
    python3 re/dosmem.py page /tmp/menu-dos.bin >/dev/null
    n=$(cmp -l -n 64000 /tmp/menu-dos.bin /tmp/menu-ours.bin | wc -l)
    [ "$n" -lt "$best" ] && best=$n
    [ "$best" -eq 0 ] && break
  done
  echo "mouse $x $y: $best of 64000 different"
done
