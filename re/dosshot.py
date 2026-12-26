#!/usr/bin/env python3
"""One moment of the running original, for comparing pictures:
  dosshot.py NAME   the mission buffer (NAME.bin), the hand's variables as a
        hand script's first line (NAME.ui), the local player's colour, and
        the screen (NAME.png, 640 x 400) one pass later, when it shows the
        drawing of that copy - or, DOSBox being behind, of an earlier one.
        NAME.page is the game's own page of that pass's picture, 640 x 400
        colour numbers: what re/cmscan.sh compares. NAME.ui also gets the
        scanner's counts (`scan`), the outcome byte and the lines of words.
        SHOT_PASSES (default 1): how many passes later the page and the
        screen are taken; SHOT_SETTLE: ms to let DOSBox show the screen.
        SHOT_POKE="ADDR HEX [ADDR HEX ...]": bytes written a tick or two before the copy.
Needs ImageMagick's `import` and Pillow."""
import os, signal, struct, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import dosmem, doshand
from PIL import Image

def main(name):
    # A recording of another tool's may have the name (NAME.bin with no NAME.page): leave it be.
    if os.path.exists(name + ".bin") and not os.path.exists(name + ".page"):
        sys.exit(f"{name}.bin is not a shot of this tool's: pick another name")
    g = dosmem.Game()
    if poke := os.environ.get("SHOT_POKE", "").split():
        g.poke([(int(a, 0), bytes.fromhex(b)) for a, b in zip(poke[::2], poke[1::2])])
        time.sleep(0.12)
    os.kill(g.pid, signal.SIGSTOP)
    try:
        time.sleep(0.05)
        with open(f"/proc/{g.pid}/mem", "rb", 0) as mem:
            def rd(a, n):
                mem.seek(g.host(a)); return mem.read(n)
            buf = rd(dosmem.MISSION, dosmem.MISSION_LEN)
            hand = {n: int.from_bytes(rd(a, s), "little") for n, a, s in doshand.UI + doshand.WORDS + [("lang", 0x5A50D, 1)]}
            local = struct.unpack("<H", rd(0x60B16, 2))[0]
            # The scanner's: the blink's count, the ring's spread; and the screen's mode.
            blink, pulse, mode = rd(0x60B46, 1)[0], struct.unpack("<H", rd(0x53EF4, 2))[0], rd(0x80105, 1)[0]
            outcome = rd(0x60AFC, 1)[0]
            view = struct.unpack("<hh", rd(0x80000, 4))
            marks = struct.unpack("<4H", rd(0x53EF8, 8))
            colour = rd(0x5E4AB + 1047 * local, 1)[0]
            # A network game of the data disk: the flag, how many play, what the scanner in hand has left.
            net = ""
            if dosmem.REVOLT:
                def raw(a, n):
                    mem.seek(g.raw(a)); return int.from_bytes(mem.read(n), "little", signed=True)
                if raw(0x762A7, 1):
                    net = f"net {raw(0x65012, 2)} {raw(0x73C16, 2)}\n"
        # The screen shows the drawing of a pass, which comes after the wait
        # a copy is taken in: let exactly one pass go by before the picture.
        count = struct.unpack_from("<H", buf, 4)[0]
        os.kill(g.pid, signal.SIGCONT)
        late = False
        for _ in range(200):
            time.sleep(0.004)
            os.kill(g.pid, signal.SIGSTOP)
            time.sleep(0.004)
            with open(f"/proc/{g.pid}/mem", "rb", 0) as mem:
                mem.seek(g.host(dosmem.MISSION + 4))
                now = struct.unpack("<H", mem.read(2))[0]
            if now != count:
                if now != (count + int(os.environ.get('SHOT_PASSES', '1'))) & 0xFFFF:
                    os.kill(g.pid, signal.SIGCONT)
                    continue
                break
            os.kill(g.pid, signal.SIGCONT)
        if late:
            print("more than one pass went by: take it again")
        # The page the game draws a pass's picture into (the pointer at
        # 0x55368): four bit planes of 80 x 400 bytes, plane 0 the colour's
        # bit 0, the leftmost pixel a byte's top bit. Read here it is the
        # picture of the pass the copy was taken in, to the pixel and the
        # colour number - which the window's picture is only when DOSBox
        # has shown it in time.
        with open(f"/proc/{g.pid}/mem", "rb", 0) as mem:
            mem.seek(g.host(0x55368))
            at = struct.unpack("<I", mem.read(4))[0]
            # A pointer is an address in the machine's memory; the
            # code holds that of 0x88110.
            linear = struct.unpack("<I", g.behind_code(dosmem.PEOPLE[0]))[0]
            mem.seek(g.host(0x88110) + at - linear)
            planes = mem.read(4 * 0x7D00)
            # What that drawing found under the mouse, and the pointer it chose.
            def rd2(a, n):
                mem.seek(g.host(a)); return int.from_bytes(mem.read(n), "little")
            over = [rd2(a, 2) for a in (0x55390, 0x55392, 0x60B14, 0x60B12, 0x60B1A)]
            shape = (rd2(0x55324, 4) - rd2(0x55308, 4)) // 6
        # DOSBox puts the screen in its window in its own time: SHOT_SETTLE
        # (ms, far less than a pass) lets it catch up before the picture.
        settle = float(os.environ.get("SHOT_SETTLE", "0")) / 1000
        if settle:
            os.kill(g.pid, signal.SIGCONT)
            time.sleep(settle)
            os.kill(g.pid, signal.SIGSTOP)
            time.sleep(0.004)
        subprocess.run(["import", "-window", "root", "/tmp/shot.png"], env=dict(os.environ, DISPLAY=":9"), check=True)
    finally:
        os.kill(g.pid, signal.SIGCONT)
    open(name + ".bin", "wb").write(buf)
    page = bytearray(640 * 400)
    for p in range(4):
        for k, byte in enumerate(planes[p * 0x7D00:(p + 1) * 0x7D00]):
            for b in range(8):
                if byte & (0x80 >> b):
                    page[k * 8 + b] |= 1 << p
    open(name + ".page", "wb").write(page)
    open(name + ".ui", "w").write("ui " + " ".join(str(hand[n]) for n, _, _ in doshand.UI) + "\n"
                                 + f"scan {blink} {pulse}\noutcome {outcome}\n" + f"lang {dosmem.LANGUAGE if dosmem.ALONE else hand['lang']}\n" + doshand.words_line(hand) + "\n"
                                 + f"view {view[0]} {view[1]}\nmarks " + " ".join(map(str, marks)) + "\n"
                                 + "over " + " ".join(map(str, over)) + "\n" + net)
    open(name + ".shape", "w").write(f"{shape}\n")
    # The window is at (80, 100) of the root; the 640 x 400 screen 40 down in it.
    Image.open("/tmp/shot.png").convert("RGB").crop((80, 140, 720, 540)).save(name + ".png")
    print(f"{name}: colour {colour}, pass {struct.unpack_from('<H', buf, 4)[0]}, blink {blink}, ring {pulse}, screen mode {mode:#x}, mouse {over[:2]} on {over[2:]}, pointer {shape}")

if __name__ == "__main__":
    main(sys.argv[1])
