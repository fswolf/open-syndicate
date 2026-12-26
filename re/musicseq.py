#!/usr/bin/env python3
"""Events that make the music driver do what the game's own tunes never do.

  musicseq.py OUT

For re/dosseq.py (the original) and SYNDUMP_MUSIC_SEQUENCE (the port): written
over tune 3's events and called for by losing the mission, with the captures
set side by side by re/dromatch.py. It uses timbres the game has loaded
(patches 41, 32 and 24, and the drum 38)."""
import sys

ev = [0xC1, 41, 0xC2, 32, 0xC3, 24]
# Nine notes of channel 1, a step apart, 120 steps long: every voice taken.
for note in (48, 50, 52, 53, 55, 57, 59, 60, 62):
    ev += [0x91, note, 0x7F, 120, 1]
ev += [0xB1, 0x70, 0x7F]            # channel 1's voices protected
ev += [0x92, 40, 0x60, 80, 1]       # a note of channel 2: no voice for it, it waits
ev += [0xB1, 0x70, 0x00, 1]         # the protection off
ev += [0x93, 67, 0x10, 80, 1]       # a note of channel 3: both waiting notes take voices
ev += [0x91, 64, 0x7F, 120, 10]     # a tenth of channel 1: takes one of its own
for low, high in ((0, 0x60), (0x7F, 0x7F), (0, 0), (0, 0x40)):
    ev += [0xE1, low, high, 5]      # the pitch wheel: up, full up, full down, rest
ev += [0xB1, 1, 0x7F, 5, 0xB1, 1, 0, 5]                   # the modulation wheel
ev += [0xB1, 7, 0x40, 3, 0xB1, 11, 0x50, 3, 0xB1, 10, 0x10, 3]   # volume, expression, pan
ev += [0xB2, 0x40, 0x7F, 0x92, 45, 0x7F, 5, 20]           # a note that ends under the sustain
ev += [0xB2, 0x40, 0x00, 5]                               # and is let go when it is lifted
ev += [0x99, 38, 0x7F, 10, 3, 0x99, 39, 0x7F, 10, 3]      # a drum there is, one there is not
ev += [0x90, 60, 0x7F, 5, 0x9A, 60, 0x7F, 5]              # channels that play nothing
ev += [0xC3, 7, 0x93, 60, 0x7F, 5, 5]                     # a program with no timbre
ev += [0xB1, 0x79, 0, 5]                                  # the controllers reset
ev += [0xB1, 0x7B, 0, 5]                                  # all notes off
ev += [0xB1, 0x74, 2, 0x91, 72, 0x40, 3, 4, 0xB1, 0x75, 0x7F]   # twice round a loop
ev += [10, 0xFF, 0x2F, 0]
open(sys.argv[1], "wb").write(bytes(ev))
