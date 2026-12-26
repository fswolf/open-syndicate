#!/usr/bin/env python3
"""The objective records, copy by copy, against the engine's.
  SYNDICATE_DATA=... dosending.py NAME [orders for the engine: AT PLAYER CODE A B C]...
Reads NAME.txt (from dosorder.sh / dosfollow.sh), NAME.bin and NAME/. For every copy
that agreed in all records, the 112 bytes of the eight objectives in it (0x1BD32) are
compared with the engine's at that tick, and each change of the engine's outcome byte
or of the first objective's status is listed. SYNDUMP_OUTCOME, if set, is passed on."""
import os, subprocess, sys
name, orders = sys.argv[1], sys.argv[2:]
D = os.environ["SYNDICATE_DATA"]
S = os.environ.get("SYNDUMP", "target/release/syndump")
rows = []
for l in open(name + ".txt"):
    p = l.split()
    if len(p) > 4 and p[0] == "tick" and p[4] == "0":
        rows.append((int(p[1]), p[3].rstrip(":")))
bad, flips, prev = 0, [], None
for t, f in rows:
    d = open(f"{name}/{f}", "rb").read()[0x1BD32 : 0x1BD32 + 112].hex()
    env = dict(os.environ, SYNDUMP_ENDING_OUT="/tmp/end.%d" % os.getpid())
    subprocess.run([S, "resume", D, name + ".bin", str(t)] + orders, capture_output=True, env=env)
    fl, ck, hx = open(env["SYNDUMP_ENDING_OUT"]).read().split()
    bad += hx != d
    st = (int(fl), hx[:8], d[:8])
    if st != prev:
        flips.append((t,) + st)
        prev = st
print(f"{name}: {len(rows)} whole copies, objective records differing in {bad}")
print("  (tick, engine's outcome byte, first status: engine, original):", flips)
