#!/usr/bin/env python3
"""The program's icons, from the banner (docs/open-syndicate-banner.jpg): the agent in front, and in
the small sizes his face alone, with the visor brighter. Needs Pillow.

    python3 icon/make-icons.py
"""

import io
import struct
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageEnhance, ImageFilter

HERE = Path(__file__).resolve().parent
NAME = "open-syndicate"
BANNER = Image.open(HERE.parent / "docs/open-syndicate-banner.jpg").convert("RGB")
# Where the visor is on the banner, and the side everything is drawn at before it is made smaller.
VISOR = (1305, 172, 1372, 206)
N = 1024


def look(n):
    """For a size: the banner's square (x, y, side), brightness, how far the visor's red is spread
    and blurred, the margin, the gold edge, the dark line in it."""
    if n >= 128:
        return (1176, 118, 288), 1.12, 3, 22, 42, 30, 12
    if n >= 48:
        return (1206, 122, 206), 1.3, 15, 34, 42, 44, 12
    return (1232, 130, 150), 1.3, 25, 34, 8, 60, 0


def plate(inset, margin):
    mask = Image.new("L", (N, N), 0)
    a, b = margin + inset, N - 1 - margin - inset
    ImageDraw.Draw(mask).rounded_rectangle([a, a, b, b], 200 - inset, fill=255)
    return mask


def icon(n):
    (x, y, side), light, spread, blur, margin, edge, line = look(n)
    art = BANNER.crop((x, y, x + side, y + side)).resize((N, N), Image.LANCZOS)
    art = ImageEnhance.Brightness(ImageEnhance.Contrast(art).enhance(1.12)).enhance(light)

    # The visor: what is far more red than anything else there, and a glow round it.
    r, g, b = art.split()
    red = ImageChops.subtract(r, ImageChops.lighter(g, b)).point(lambda v: 255 if v > 105 else 0)
    there = Image.new("L", (N, N), 0)
    k = N / side
    x0, y0, x1, y1 = VISOR
    ImageDraw.Draw(there).rectangle([(x0 - x) * k, (y0 - y) * k, (x1 - x) * k, (y1 - y) * k], fill=255)
    red = ImageChops.multiply(red, there).filter(ImageFilter.MaxFilter(spread))
    glow = red.filter(ImageFilter.GaussianBlur(blur))
    tints = [glow.point(lambda v, t=t: min(255, int(v * t))) for t in (1.1, 0.11, 0.07)]
    art = ImageChops.screen(art, Image.merge("RGB", tints))
    if n < 128:
        art.paste((255, 44, 24), mask=red.filter(ImageFilter.GaussianBlur(4)))

    # Darker towards the corners.
    middle = Image.new("L", (N, N), 0)
    ImageDraw.Draw(middle).ellipse([-120, -160, N + 120, N + 130], fill=255)
    middle = middle.filter(ImageFilter.GaussianBlur(130))
    art = Image.composite(art, ImageEnhance.Brightness(art).enhance(0.42), middle)

    gold = Image.new("RGB", (1, N))
    for row in range(N):
        t = row / N
        gold.putpixel((0, row), tuple(int(a + (b - a) * t) for a, b in zip((250, 190, 58), (142, 74, 14))))
    out = Image.new("RGBA", (N, N))
    out.paste(gold.resize((N, N)), mask=plate(0, margin))
    out.paste((18, 12, 8), mask=plate(edge, margin))
    out.paste(art, mask=plate(edge + line, margin))
    out = out.resize((n, n), Image.LANCZOS)
    return out.filter(ImageFilter.UnsharpMask(0.6, 70, 0)) if n <= 64 else out


def png(n):
    out = io.BytesIO()
    icon(n).save(out, "PNG", optimize=True)
    return out.getvalue()


def main():
    pngs = {n: png(n) for n in (16, 24, 32, 48, 64, 128, 256, 512, 1024)}
    for n in (16, 24, 32, 48, 64, 128, 256, 512):
        (HERE / f"{NAME}-{n}.png").write_bytes(pngs[n])

    # Windows: a directory, then the pictures as PNGs.
    sizes = (16, 24, 32, 48, 64, 128, 256)
    head, body, at = struct.pack("<HHH", 0, 1, len(sizes)), b"", 6 + 16 * len(sizes)
    for n in sizes:
        head += struct.pack("<BBBBHHII", n & 255, n & 255, 0, 0, 1, 32, len(pngs[n]), at + len(body))
        body += pngs[n]
    (HERE / f"{NAME}.ico").write_bytes(head + body)

    # macOS: 128 to 1024, then 16, 32, 128 and 256 for screens of twice the dots.
    kinds = {"ic07": 128, "ic08": 256, "ic09": 512, "ic10": 1024, "ic11": 32, "ic12": 64, "ic13": 256, "ic14": 512}
    parts = b"".join(k.encode() + struct.pack(">I", 8 + len(pngs[n])) + pngs[n] for k, n in kinds.items())
    (HERE / f"{NAME}.icns").write_bytes(b"icns" + struct.pack(">I", 8 + len(parts)) + parts)


if __name__ == "__main__":
    main()
