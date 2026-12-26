#!/bin/sh
# usage: dosmatch.sh <syndump> <DATA> <GAMExx.DAT> <record dir> [max ticks]
# For each engine tick, is the engine's RNG state among the recorded states of the
# original (dosmem.py record)? Prints the last tick that is, and diffs that state.
S=$1; DATA=$2; G=$3; R=$4; N=${5:-400}
last=0; miss=0
for t in $(seq 1 $N); do
  $S snapshot $DATA $G $t > /tmp/snap.$$
  r=$(head -1 /tmp/snap.$$ | awk -F, '{printf "%04x", $2}')
  f=$(ls $R | grep "_$r.bin" | head -1)
  if [ -n "$f" ]; then last=$t; lastf=$f; cp /tmp/snap.$$ /tmp/last.$$; miss=0; else miss=$((miss+1)); [ $miss -ge 3 ] && break; fi
done
echo "engine and original share the RNG state up to tick $last ($lastf)"
python3 "$(dirname "$0")/dosdiff.py" $R/$lastf /tmp/last.$$
rm -f /tmp/snap.$$ /tmp/last.$$
