#!/bin/sh
# maprun.sh PREFIX N [GAP] [far]: N whole-screen shots of the running original
# (PREFIX1..PREFIXN, re/dosshot.py), each after a right click on the scanner - its
# middle, which brings the view to the selected agent, or with `far` a place of it by
# a fixed sequence - and GAP seconds (default 1.2). Then how each compares with the
# engine's picture (re/cmhow.sh), counted, and those that do not.
HERE=$(dirname "$0"); W=$(DISPLAY=:9 xdotool search --name DOSBox | head -1)
names=""
for k in $(seq 1 "$2"); do
  if [ "$4" = far ]; then x=$(( (k * 37) % 100 + 14 )); y=$(( (k * 53) % 100 + 286 )); else x=64; y=336; fi
  # The window shows the game's 400 rows 480 high.
  DISPLAY=:9 xdotool mousemove --window "$W" $((x + 1)) $(( y * 12 / 10 + 1 )); sleep 0.3
  DISPLAY=:9 xdotool mousedown 3; sleep 0.15; DISPLAY=:9 xdotool mouseup 3; sleep "${3:-1.2}"
  SHOT_PASSES=1 python3 "$HERE/dosshot.py" "$1$k" > /dev/null; names="$names $1$k"
done
"$HERE/cmhow.sh" $names > "/tmp/$1.how"
sed 's/^[^:]*: //' "/tmp/$1.how" | sort | uniq -c
grep "none" "/tmp/$1.how"
