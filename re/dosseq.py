#!/usr/bin/env python3
"""Put other events in place of one of the mission's tunes, in the running original.

  dosseq.py N FILE        the bytes of FILE over the start of sequence N's events

MAIN.EXE keeps SYNGAME.XMI in memory as it is in the file, and the music driver
reads a sequence's events from there each time the tune is started. This finds
sequence N's events (the EVNT chunk of SYNDICATE_DATA's SYNGAME.XMI) in DOSBox's
memory and writes FILE over them, so the original plays what is wanted — things
the game's own tunes never do — when that tune is next called for. FILE must be
no longer than the events it replaces and end its track itself (FF 2F 00).
`SYNDUMP_MUSIC_SEQUENCE=N:FILE syndump music …` does the same to the port."""
import os, re, signal, struct, subprocess, sys, time


def events(n):
    x = open(os.path.join(os.environ["SYNDICATE_DATA"], "SYNGAME.XMI"), "rb").read()
    at = [m.start() for m in re.finditer(b"EVNT", x)][n]
    return x[at + 8:at + 8 + struct.unpack_from(">I", x, at + 4)[0]]


def main():
    n, new = int(sys.argv[1]), open(sys.argv[2], "rb").read()
    old = events(n)
    if len(new) > len(old):
        sys.exit(f"{len(new)} bytes will not go over sequence {n}'s {len(old)}")
    pid = int(subprocess.check_output(["pgrep", "-n", "-x", "dosbox"]).split()[0])
    os.kill(pid, signal.SIGSTOP)
    try:
        time.sleep(0.01)
        done = 0
        with open(f"/proc/{pid}/maps") as maps, open(f"/proc/{pid}/mem", "r+b", 0) as mem:
            for line in maps:
                span, perms = line.split()[:2]
                lo, hi = (int(v, 16) for v in span.split("-"))
                if "rw" not in perms or hi - lo > 1 << 30:
                    continue
                try:
                    mem.seek(lo)
                    data = mem.read(hi - lo)
                except OSError:
                    continue
                at = data.find(old)
                while at >= 0:
                    mem.seek(lo + at)
                    mem.write(new)
                    done += 1
                    at = data.find(old, at + 1)
    finally:
        os.kill(pid, signal.SIGCONT)
    print(f"sequence {n}'s events replaced in {done} place(s)")
    if done != 1:
        sys.exit(1)


main()
