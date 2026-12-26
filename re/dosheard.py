#!/usr/bin/env python3
"""dosheard.py WAV CLOCKS...: which samples of the screens' bank (SOUND-1) are
in a recording of the original (DOSBox's, Ctrl+F6), and when.

re/dosends.py makes both: CLOCKS is a list of "sample file frame clock", what
ours asks for and the original's timer (72 a second) when that frame of its
own was first seen. Every sample is looked for in the whole recording by its
first quarter of a second; the places found, less one offset that is the same
for all, should be the clocks. There each is then looked for by more of it, for
a tune that plays as well makes it less like.

    UNPACKED=... python3 re/dosheard.py cap/won.wav won.clocks

UNPACKED is where `syndump unpack-all` has put the game's files.
"""
import os, struct, sys, wave

import numpy as np

DATA = os.environ["UNPACKED"]


def bank(name="SOUND-1"):
    """The samples by number, as (rate, values, whether it repeats)."""
    tab, dat = (open(f"{DATA}/{name}.{e}", "rb").read() for e in ("TAB", "DAT"))
    found = {}
    for n in range(1, len(tab) // 32):
        at, length = struct.unpack_from("<I4xI", tab, 32 * n + 0x12)
        voc = dat[at : at + length]
        if voc[:8] != b"Creative":
            continue
        p, rate, values, again = struct.unpack_from("<H", voc, 20)[0], 0, b"", False
        while p < len(voc) and voc[p]:
            size = int.from_bytes(voc[p + 1 : p + 4], "little")
            if voc[p] == 1:
                rate, values = 1_000_000 / (256 - voc[p + 4]), values + voc[p + 6 : p + 4 + size]
            again |= voc[p] == 6
            p += 4 + size
        if values:
            found[n] = rate, np.frombuffer(values, np.uint8).astype(float) - 128, again
    return found


def places(sound, at_rate, rate, values, seconds=0.25):
    """How like the sample's beginning the recording is, from every place."""
    n = int(min(seconds, len(values) / rate) * at_rate)
    want = np.interp(np.arange(n) * rate / at_rate, np.arange(len(values)), values)
    want -= want.mean()
    size = 1 << int(np.ceil(np.log2(len(sound) + n)))
    dot = np.fft.irfft(np.fft.rfft(sound, size) * np.conj(np.fft.rfft(want, size)), size)[: len(sound) - n]
    total, squares = (np.concatenate(([0.0], np.cumsum(x))) for x in (sound, sound**2))
    power = squares[n:-1] - squares[: -n - 1] - (total[n:-1] - total[: -n - 1]) ** 2 / n
    return dot / np.sqrt(np.maximum(power, 1.0) * (want @ want))


def main():
    with wave.open(sys.argv[1]) as w:
        rate = w.getframerate()
        sound = np.frombuffer(w.readframes(w.getnframes()), "<i2").reshape(-1, w.getnchannels()).mean(1)
    told = [l.split() for l in open(sys.argv[2])]
    samples, hits = bank(), []
    for n, (r, values, _) in samples.items():
        like = places(sound, rate, r, values)
        while like.max() > 0.8:
            at = int(like.argmax())
            hits.append((at / rate, n, like[at]))
            like[max(0, at - rate // 5) : at + rate // 5] = -1
    # (Samples that begin alike: the likest at a place is the one.)
    hits = [h for h in hits if not any(abs(h[0] - o[0]) < 0.1 and o[2] > h[2] for o in hits)]
    print(f"{len(sound) / rate:.1f} s recorded; heard:", *(f"{n} at {t:.2f} s ({like:.3f})" for t, n, like in sorted(hits)), sep="\n  ")
    begun = [(int(c) / 72, int(n), f"{f} {k}") for n, f, k, c in told]
    offsets = [t - c for t, n, _ in hits for c, m, _ in begun if n == m]
    if not offsets:
        sys.exit("none of what ours asks for is in it")
    offset = max(offsets, key=lambda o: sum(abs(o - p) < 0.15 for p in offsets))
    offset = np.median([o for o in offsets if abs(o - offset) < 0.15])

    def near(n, t, seconds):
        """Whether the sample is heard about then, tunes and all: how much
        later, how like, and how many times that is the usual likeness."""
        like = places(sound, rate, *samples[n][:2], seconds)
        first = max(0, int((t - 0.1) * rate))
        there = like[first : first + rate // 5]
        if not len(there):
            return None
        best, usual = there.max(), like.std()
        return ((first + int(there.argmax())) / rate - t, best, best / usual) if best > 0.3 and best > 10 * usual else None

    print("ours asks for:")
    explained = []
    for k, (c, n, where) in enumerate(begun):
        # What repeats does until something else begins.
        at, turn = c + offset, len(samples[n][1]) / samples[n][0]
        until = begun[k + 1][0] + offset if k + 1 < len(begun) else len(sound) / rate
        again = 0
        while at < until - 0.3 and (again == 0 or samples[n][2]):
            found = near(n, at, min(2.5, turn, until - at))
            what = f"  sample {n} at {where}:" if again == 0 else f"    and again {turn:.2f} s later:"
            print(what, f"heard {found[0]:+.3f} s from it (likeness {found[1]:.2f}, {found[2]:.0f} times the usual)" if found else "NOT HEARD")
            if found:
                explained.append((n, at + found[0]))
            at, again = at + turn, again + 1
    left = [h for h in sorted(hits) if not any(abs(h[0] - t) < 0.1 for _, t in explained)]
    print("heard and not asked for:", *(f"{n} at {t:.2f} s" for t, n, _ in left) if left else ["nothing"])


if __name__ == "__main__":
    main()
