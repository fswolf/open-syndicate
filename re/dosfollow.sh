#!/bin/sh
# Follow a recording of the original from a copy of its mission buffer.
#   dosfollow.sh BUFFER.bin DIR TICKS [orders for the engine: AT PLAYER CODE A B C]...
# DIR holds copies named <order>_<rng>.bin (dosmem.py record). After every engine
# tick whose random-number state is among them the two are compared record by
# record. A state can come round twice in a long recording: the copy taken is the
# first that comes after the one matched before.
# With BUFFER.bin.world beside the buffer the calendar runs too (see calendar.rs).
S=${SYNDUMP:-target/release/syndump}; D=${SYNDICATE_DATA:?}; HERE=$(dirname "$0")
B=$1; R=$2; N=$3; shift 3
last=""
for t in $(seq 0 "$N"); do
  $S resume "$D" "$B" $t "$@" > /tmp/r.$$
  r=$(head -1 /tmp/r.$$ | awk -F, '{printf "%04x", $2}')
  f=$(ls "$R" | grep "_$r.bin" | awk -v last="$last" '$0 > last' | head -1)
  [ -n "$f" ] || continue
  last=$f
  python3 "$HERE/dosdiff.py" "$R/$f" /tmp/r.$$ > /tmp/d.$$
  bad=$(grep -E '^(people|cars|statics|weapons|effects): ' /tmp/d.$$ | awk '{s+=$4} END{print s}')
  echo "tick $t = $f: $bad differ $(grep -E '^  (people|cars|weapons|effects|statics) [0-9]' /tmp/d.$$ | tr '\n' ' ')"
done
rm -f /tmp/r.$$ /tmp/d.$$
