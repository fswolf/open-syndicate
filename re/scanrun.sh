#!/bin/sh
# scanrun.sh PREFIX N [GAP]: N shots GAP seconds apart (PREFIX1..PREFIXN), each compared
# by cmscan.sh; prints those not identical and the count.
HERE=$(dirname "$0")
bad=0
for k in $(seq 1 "$2"); do
  r=$(SHOT_PASSES=1 "$HERE/cmscan.sh" "$1$k" take | tail -1)
  echo "$r" | python3 -c 'import re,sys; m=re.search(r"page: 0 \[\] \| rest of the panel: 0 \| pointer: (\S+) engine (\S+) ", sys.stdin.read()); sys.exit(0 if m and m.group(1) in (m.group(2), "?") else 1)' || { bad=$((bad+1)); echo "$r"; }
  [ -n "$SHOW" ] && echo "$r" | cut -c1-200
  sleep "${3:-0.9}"
done
echo "$1: not identical $bad of $2"
