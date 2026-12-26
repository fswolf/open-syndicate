#!/bin/sh
# Check the order routine against the running original (see docs/RE-NOTES.md, "Orders").
#   dosorder.sh NAME N PLAYER CODE A B C [earlier orders for the engine...]
# In one moment the original's mission buffer is copied to NAME.bin and the order
# written into its order record; N copies of the buffer follow (NAME/). The engine
# then starts from NAME.bin, is given the earlier orders (each: 0 PLAYER CODE A B C —
# the selection made with order 6 is not in the buffer and has to be repeated) and
# the order, and after every tick whose random-number state is among the copies
# the two are compared record by record.
# A copy taken in the middle of a tick shows as one line where nearly everything
# differs; if NAME.bin itself is such a copy every line does: take it again.
S=${SYNDUMP:-target/release/syndump}; D=${SYNDICATE_DATA:?}; HERE=$(dirname "$0")
n=$1; cnt=$2; shift 2; order="$1 $2 $3 $4 $5"; shift 5
rm -rf "$n" "$n.bin"
python3 "$HERE/dosmem.py" order "$n.bin" $order && python3 "$HERE/dosmem.py" record "$cnt" 0.03 "$n"
"$HERE/dosfollow.sh" "$n.bin" "$n" "$cnt" "$@" 0 $order
