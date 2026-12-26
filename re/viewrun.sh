#!/bin/sh
# The view's moving, recorded from the running original and checked against
# the engine: the mouse at each edge and corner and the arrow keys, from the
# middle of the map and into every limit. PREFIX names the recordings.
#   . /home/claude/dos/env.sh; export SYNDUMP SYNDICATE_DATA; re/viewrun.sh PREFIX
V="python3 $(dirname "$0")/dosview.py"; p=${1:?prefix}; n=0; all=""
w() { n=$((n+1)); $V watch $p$n "$@" > /dev/null || exit 1; all="$all $p$n"; }
mid() { $V look ${p}look$n | sed 's/^/  /'; }
mid
# Edges, each to its limit and along it.
w 45 0 200; w 45 639 200; w 45 300 0; w 45 300 399; w 30 0 200; w 30 300 0; w 45 639 200; w 45 300 399
mid
# Corners, to their limits, then every edge and corner from where that leaves it.
w 30 0 0; w 30 639 399; w 30 0 399; w 30 639 0
w 20 300 0; w 20 0 399; w 20 639 399; w 20 0 0; w 20 639 0; w 20 300 399; w 20 639 200; w 20 0 200
mid
# The arrow keys, alone and together, and with the mouse at an edge.
w 30 300 200 key Up; w 30 300 200 key Down; w 30 300 200 key Left; w 30 300 200 key Right
mid
w 12 300 200 key Up key Left; w 12 300 200 key Down key Right; w 12 300 200 key Up key Right; w 12 300 200 key Down key Left
w 12 300 200 key Up key Down; w 12 300 200 key Left key Right; w 12 300 200 key Up key Left key Down key Right
mid
w 12 0 200 key Right; w 12 0 200 key Up; w 12 300 399 key Left; w 12 639 0 key Down; w 12 300 200
$V check $all | tail -1
$V check $all | grep -v " 0 differ$" | grep -v "^all:"; true
