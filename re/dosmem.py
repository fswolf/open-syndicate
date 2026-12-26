#!/usr/bin/env python3
"""Read the original game's memory out of a running DOSBox (Linux, /proc/<pid>/mem).

MAIN.EXE is found in DOSBox's guest RAM by a string of its data object; every
address below is an address of the loaded image as docs/RE-NOTES.md gives them
(code 0x10000.., data 0x50000.., mission buffer 0x80108..).

  dosmem.py base                 print where the image sits in the DOSBox process
  dosmem.py dump OUT [ADDR LEN]  write LEN bytes at ADDR (default: the mission buffer)
  dosmem.py peek ADDR [LEN]      hex dump
  dosmem.py watch N SECONDS      N samples of (RNG state, wind, awareness cursor)
  dosmem.py order OUT PLAYER CODE A B C   give a player an order (see orders.rs) and
                                 write the mission buffer as it was at that moment to OUT
  dosmem.py world OUT             the world map and the date (order writes OUT.world too)
  dosmem.py poke ADDR HEX [ADDR HEX ...]  write bytes into the game, all at one moment
  dosmem.py record N SECONDS DIR N dumps of the mission buffer, one file per new RNG state
                                 (DIR/<order>_<rng>.bin), to catch every tick from the start

With DOSGAME=revolt in the environment the game is *American Revolt*. The
addresses given stay the first game's: what the scripts here look at in the
data is found by a table (REVOLT_AT), the mission buffer 0x10000 further on.

With DOSLANG=3 or 4 it is the German or the Spanish program, GMAIN.EXE or SMAIN.EXE:
the addresses stay MAIN.EXE's for these too (OTHER_WORDS).

The process is stopped (SIGSTOP) while it is read, so a dump is one moment.
"""
import os, signal, struct, subprocess, sys, time

SIG, SIG_AT = b"data/game%02d.dat\0", 0x50004
MISSION, MISSION_LEN = 0x80108, 116010
REVOLT = os.environ.get("DOSGAME") == "revolt"
# From which address of the first game's data on, and what is there in the data
# disk's. Made for the addresses the scripts here have; others can be wrong.
REVOLT_AT = [
    (0x50004, 0x60004), (0x53EE8, 0x63E4C), (0x55030, 0x64FEC), (0x5505C, 0x65020), (0x55112,
    0x650D6), (0x55190, 0x65154), (0x55256, 0x6521A), (0x552F8, 0x652BC), (0x552FF, 0x652C5),
    (0x55308, 0x652D0), (0x55324, 0x652F0), (0x5532C, 0x652FC), (0x55594, 0x65564), (0x55780,
    0x65750), (0x57BF4, 0x67BC4), (0x5A50D, 0x6F459), (0x5BBE8, 0x70BD0), (0x5BDF8, 0x70DE0),
    (0x5C34C, 0x71338), (0x5C354, 0x71340), (0x5DF52, 0x7312E), (0x5E112, 0x732EE), (0x5E12C, 0x7330A), (0x5E284,
    0x73460), (0x5E49C, 0x73C1C), (0x5E552, 0x73CD2), (0x5E5B9, 0x73D39), (0x60554, 0x73678),
    (0x605D4, 0x761B4), (0x60A9C, 0x73B8C), (0x60AA4, 0x73B88), (0x60AA8, 0x73B94), (0x60AD8,
    0x73BC0), (0x60B0E, 0x73BFC), (0x60B10, 0x73BF4), (0x60B16, 0x73BFE), (0x60B1A, 0x73BFA),
    (0x60B1C, 0x73C06), (0x60B22, 0x73C02), (0x60B2E, 0x73C14), (0x60B36, 0x76297), (0x60B3E, 0x7629A), (0x60B43,
    0x762A5), (0x60B48, 0x762A9), (0x60B4D, 0x762B0), (0x60B52, 0x762B3), (0x61BEC, 0x77358),
]
# The programs with a single language have the same data as MAIN.EXE, but shorter words
# in the middle of it: from which address of MAIN.EXE's on, and how much further down it
# is in SMAIN.EXE. GMAIN.EXE's is GERMAN further up than that,
# but for the start of it.
LANGUAGE = int(os.environ.get("DOSLANG") or 0)
ALONE = LANGUAGE in (3, 4)
OTHER_WORDS, GERMAN = (
    ([(0x60000, 0), (0x63648, 0x21C8), (0x6366C, 0x21C4), (0x63C3C, 0x21C0), (0x64C04, 0x2910), (0x80000, 0)], 0x68)
    if REVOLT
    else ([(0x50000, 0), (0x53548, 0x20F0), (0x53568, 0x20EC), (0x53CD8, 0x20E8), (0x54C48, 0x2800),
           (0x55044, 0x2808), (0x70000, 0)], 0x64)
)


def there(addr):
    """Where an address of MAIN.EXE's data is in the program that runs."""
    if not ALONE or not OTHER_WORDS[0][0] <= addr < OTHER_WORDS[-1][0]:
        return addr
    down = next(d for a, d in reversed(OTHER_WORDS) if a <= addr)
    return addr - down + (GERMAN if LANGUAGE == 3 and down else 0)


# The data disk's code lies elsewhere from its data than in the file: some of it to
# find it by (its qsort).
CODE, CODE_AT = bytes.fromhex("535657060fa00fa8c81c01008b452c8945e4c745e8000000"), 0x3EEA4 if ALONE else 0x3EF24
# Two instructions with a fixed-up operand each, where the operand is and what it is in
# the file: one of the mission object's (the people's records), one of the data's.
PEOPLE, FLAG = ((0x250E9, 0x98110), (0x264F1, 0x762A7)) if REVOLT else ((0x34119, 0x88110), (0x344D4, 0x5E12C))
if ALONE:
    up = 0x50 if REVOLT else 0xC0
    PEOPLE, FLAG = (PEOPLE[0] - up, PEOPLE[1]), (FLAG[0] - up, there(FLAG[1]))
# An order: how long, where its words are and its code. A player's record: how long.
ORDER_LEN, ORDER_WORDS, ORDER_CODE = (25, 9, 8) if REVOLT else (14, 0, 0xD)
PLAYER_LEN = 1069 if REVOLT else 1047


def pid():
    return int(subprocess.check_output(["pgrep", "-n", "-x", "dosbox"]).split()[0])


def find_base(p, sig=SIG, sig_at=SIG_AT):
    hits = []
    with open(f"/proc/{p}/maps") as maps, open(f"/proc/{p}/mem", "rb", 0) as mem:
        for line in maps:
            span, perms = line.split()[:2]
            if "rw" not in perms:
                continue
            lo, hi = (int(v, 16) for v in span.split("-"))
            if hi - lo > 1 << 30:
                continue
            try:
                mem.seek(lo)
                data = mem.read(hi - lo)
            except OSError:
                continue
            at = data.find(sig)
            while at >= 0:
                hits.append(lo + at - sig_at)
                at = data.find(sig, at + 1)
    return hits


class Game:
    def __init__(self):
        self.pid = pid()
        bases = find_base(self.pid)
        if len(bases) != 1:
            sys.exit(f"MAIN.EXE's data found {len(bases)} times in DOSBox's memory: {bases}")
        sig = dict(REVOLT_AT)[SIG_AT] if REVOLT else SIG_AT
        self.base = bases[0] + SIG_AT - there(sig)
        if REVOLT:
            self.code = find_base(self.pid, CODE, CODE_AT)[0]
        # DOS/4GW does not keep the objects the same distance apart as the file
        # does. The mission object's shift is read off two instructions whose
        # operands were fixed up at load (in the first game 0x34118 `mov ebx,
        # 0x88110` and 0x344D1 `cmp word [0x5E12C], 0`).
        people, flag = (struct.unpack("<I", self.behind_code(at[0]))[0] for at in (PEOPLE, FLAG))
        self.shift4 = (people - PEOPLE[1]) - (flag - FLAG[1])

    def behind_code(self, addr, n=4):
        """n bytes of the code, by the address in the game's own file."""
        with open(f"/proc/{self.pid}/mem", "rb", 0) as mem:
            mem.seek((self.code if REVOLT else self.base) + addr)
            return mem.read(n)

    def raw(self, addr):
        """Where an address of the game's own file is."""
        return self.base + there(addr) + (self.shift4 if addr >= (0x90000 if REVOLT else 0x80000) else 0)

    def host(self, addr):
        if REVOLT:
            if addr >= 0x80000:
                addr += 0x10000
            elif addr >= 0x50000:
                addr += next(new - old for old, new in reversed(REVOLT_AT) if old <= addr)
        return self.raw(addr)

    def read(self, addr, n):
        os.kill(self.pid, signal.SIGSTOP)
        try:
            time.sleep(0.01)
            # (A stretch over one of the places where the words are shorter is in pieces.)
            cuts = [c for c, _ in OTHER_WORDS if ALONE and not REVOLT and addr < c < addr + n]
            out = b""
            with open(f"/proc/{self.pid}/mem", "rb", 0) as mem:
                for at, end in zip([addr] + cuts, cuts + [addr + n]):
                    mem.seek(self.host(at))
                    out += mem.read(end - at)
            return out
        finally:
            os.kill(self.pid, signal.SIGCONT)

    def pieces(self, which):
        """The (address, length)s asked for, at one moment; the addresses are the game's own."""
        os.kill(self.pid, signal.SIGSTOP)
        try:
            time.sleep(0.01)
            out = []
            with open(f"/proc/{self.pid}/mem", "rb", 0) as mem:
                for addr, n in which:
                    mem.seek(self.raw(addr))
                    out.append(mem.read(n))
            return out
        finally:
            os.kill(self.pid, signal.SIGCONT)

    def order(self, player, code, a, b, c, pokes=()):
        """One moment: write the pokes (address, bytes) if any, copy the mission
        buffer, then write an order for a player (0x605D4 + 14 x player: three
        words, and the code at +0xD; the data disk's are laid out otherwise). The copy has the pokes in it."""
        os.kill(self.pid, signal.SIGSTOP)
        try:
            time.sleep(0.01)
            with open(f"/proc/{self.pid}/mem", "r+b", 0) as mem:
                for addr, data in pokes:
                    mem.seek(self.host(addr))
                    mem.write(data)
                mem.seek(self.host(MISSION))
                before = mem.read(MISSION_LEN)
                self.last_world = self._world(mem)
                at = self.host(0x605D4) + ORDER_LEN * player
                mem.seek(at + ORDER_WORDS)
                mem.write(struct.pack("<HHH", a, b, c))
                mem.seek(at + ORDER_CODE)
                mem.write(bytes([code]))
            return before
        finally:
            os.kill(self.pid, signal.SIGCONT)

    def _world(self, mem):
        """The world map and the date (calendar.rs, WORLD_FILE_LEN): 510 bytes from
        0x5539C, 12 of the local player's record, 0x60B36, 0x60B52, the local
        player's number, the dword at 0x60B06."""
        def rd(addr, n):
            mem.seek(self.host(addr))
            return mem.read(n)
        local = struct.unpack("<H", rd(0x60B16, 2))[0]
        return (rd(0x5539C, 510) + rd(0x5E49C + PLAYER_LEN * local, 12) + rd(0x60B36, 1)
                + rd(0x60B52, 1) + bytes([local & 0xFF]) + rd(0x60B06, 4))

    def world(self):
        os.kill(self.pid, signal.SIGSTOP)
        try:
            time.sleep(0.01)
            with open(f"/proc/{self.pid}/mem", "rb", 0) as mem:
                return self._world(mem)
        finally:
            os.kill(self.pid, signal.SIGCONT)

    def moment(self):
        """The mission buffer and the world map's file, of one moment."""
        os.kill(self.pid, signal.SIGSTOP)
        try:
            time.sleep(0.01)
            with open(f"/proc/{self.pid}/mem", "rb", 0) as mem:
                mem.seek(self.host(MISSION))
                return mem.read(MISSION_LEN), self._world(mem)
        finally:
            os.kill(self.pid, signal.SIGCONT)

    def write(self, addr, data):
        os.kill(self.pid, signal.SIGSTOP)
        try:
            time.sleep(0.01)
            with open(f"/proc/{self.pid}/mem", "r+b", 0) as mem:
                mem.seek(self.host(addr))
                mem.write(data)
        finally:
            os.kill(self.pid, signal.SIGCONT)

    def behind(self, pointer, n):
        """n bytes behind a pointer of the game's (a linear address, as the
        code holds them)."""
        os.kill(self.pid, signal.SIGSTOP)
        try:
            with open(f"/proc/{self.pid}/mem", "rb", 0) as mem:
                mem.seek(self.host(pointer))
                at = struct.unpack("<I", mem.read(4))[0]
                people = struct.unpack("<I", self.behind_code(PEOPLE[0]))[0]
                mem.seek(self.host(0x88110) + at - people)
                return mem.read(n)
        finally:
            os.kill(self.pid, signal.SIGCONT)

    def poke(self, pairs):
        """One moment: write each (address, bytes)."""
        os.kill(self.pid, signal.SIGSTOP)
        try:
            time.sleep(0.01)
            with open(f"/proc/{self.pid}/mem", "r+b", 0) as mem:
                for addr, data in pairs:
                    mem.seek(self.host(addr))
                    mem.write(data)
        finally:
            os.kill(self.pid, signal.SIGCONT)


def main():
    cmd = sys.argv[1] if len(sys.argv) > 1 else "base"
    g = Game()
    if cmd == "base":
        print(f"pid {g.pid}: image address A is at host {g.base:#x} + A; the mission object (0x80000..) is shifted by {g.shift4:#x}")
    elif cmd == "dump":
        addr = int(sys.argv[3], 0) if len(sys.argv) > 3 else MISSION
        n = int(sys.argv[4], 0) if len(sys.argv) > 4 else MISSION_LEN
        open(sys.argv[2], "wb").write(g.read(addr, n))
    elif cmd == "peek":
        d = g.read(int(sys.argv[2], 0), int(sys.argv[3], 0) if len(sys.argv) > 3 else 64)
        for i in range(0, len(d), 16):
            print(f"{int(sys.argv[2], 0) + i:06x}  " + d[i : i + 16].hex(" "))
    elif cmd == "order":
        # order OUT PLAYER CODE A B C: the buffer as it was goes to OUT.
        # DOSPOKE="ADDR HEX [ADDR HEX ...]" in the environment is written first,
        # in the same moment, so the copy the engine starts from has it.
        v = [int(x, 0) for x in sys.argv[3:8]]
        pk = os.environ.get("DOSPOKE", "").split()
        pokes = [(int(pk[k], 0), bytes.fromhex(pk[k + 1])) for k in range(0, len(pk), 2)]
        open(sys.argv[2], "wb").write(g.order(*v, pokes=pokes))
        open(sys.argv[2] + ".world", "wb").write(g.last_world)
    elif cmd == "world":
        open(sys.argv[2], "wb").write(g.world())
    elif cmd == "page":
        # page OUT: the 320 x 200 page the screens between missions show
        open(sys.argv[2], "wb").write(g.behind(0x55368, 64000))
    elif cmd == "poke":
        # poke ADDR HEX [ADDR HEX ...]: bytes written into the game, all at one moment
        v = sys.argv[2:]
        g.poke([(int(v[k], 0), bytes.fromhex(v[k + 1])) for k in range(0, len(v), 2)])
    elif cmd == "record":
        record(g, int(sys.argv[2]), float(sys.argv[3]), sys.argv[4])
    elif cmd == "watch":
        for _ in range(int(sys.argv[2])):
            d = g.read(MISSION, MISSION_LEN)
            seed, cursor = struct.unpack_from("<HH", d, 0)
            wx, wy = struct.unpack_from("<hh", d, 0x9BC70 - MISSION)
            strength, heading = d[0x9BC77 - MISSION], d[0x9BC78 - MISSION]
            clock = struct.unpack("<I", g.read(0x60AD8, 4))[0]
            print(f"clock {clock} rng {seed:04x} cursor {cursor:3} wind ({wx},{wy}) strength {strength} heading {heading}")
            time.sleep(float(sys.argv[3]))


def record(g, n, gap, out):
    os.makedirs(out, exist_ok=True)
    last, k = None, 0
    for _ in range(n):
        d = g.read(MISSION, MISSION_LEN)
        seed = struct.unpack_from("<H", d, 0)[0]
        if seed != last:
            open(f"{out}/{k:04}_{seed:04x}.bin", "wb").write(d)
            last, k = seed, k + 1
        time.sleep(gap)


if __name__ == "__main__":
    main()
