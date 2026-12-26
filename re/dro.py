#!/usr/bin/env python3
"""Read a DOSBox raw OPL capture (.dro, version 2): the register writes and when.

  dro.py FILE [N]     print the first N (default 60) as  ms  chip  register  value
As a module: read(path) -> (hardware, [(ms, chip, reg, value)])."""
import struct, sys


def read(path):
    d = open(path, "rb").read()
    if d[:8] != b"DBRAWOPL":
        sys.exit(f"{path}: not a raw OPL capture")
    major, minor = struct.unpack_from("<HH", d, 8)
    if major != 2:
        sys.exit(f"{path}: version {major}.{minor} (only 2 is read)")
    pairs, ms = struct.unpack_from("<II", d, 12)
    hardware, fmt, compression, short, long_, n = d[20:26]
    codes = d[26:26 + n]
    at, now, out = 26 + n, 0, []
    for _ in range(pairs):
        code, value = d[at], d[at + 1]
        at += 2
        if code == short:
            now += value + 1
        elif code == long_:
            now += (value + 1) << 8
        else:
            out.append((now, code >> 7, codes[code & 0x7F], value))
    return hardware, out


if __name__ == "__main__":
    hw, w = read(sys.argv[1])
    n = int(sys.argv[2]) if len(sys.argv) > 2 else 60
    print(f"hardware {hw}, {len(w)} writes over {w[-1][0] if w else 0} ms")
    for ms, chip, reg, value in w[:n]:
        print(f"{ms:7} {chip} {reg:02x} {value:02x}")
