"""Draws packaging/quota.ico: the website mark, white with no background.

A port of icon::render in crates/tray/src/icon.rs (same geometry).
Run: python scripts/make-icon.py   (needs Pillow)
"""
import math
from pathlib import Path
from PIL import Image

TRACK = 0.35
SS = 4  # 4x4 supersampling, as icon.rs


def cap(frac):
    a = frac * math.tau
    return 11 * math.sin(a), -11 * math.cos(a)


def render(size: int) -> Image.Image:
    img = Image.new("RGBA", (size, size))
    unit = 28 / size
    ends = [cap(0.125), cap(0.875)]
    for y in range(size):
        for x in range(size):
            cover = 0.0
            for sy in range(SS):
                for sx in range(SS):
                    fx = (x + (sx + 0.5) / SS) * unit - 14
                    fy = (y + (sy + 0.5) / SS) * unit - 14
                    ring = abs(math.hypot(fx, fy) - 11) <= 2.5
                    a = math.atan2(fx, -fy) / math.tau % 1.0  # 0 at 12 o'clock, clockwise
                    arc = (ring and 0.125 <= a <= 0.875) or any(math.dist((fx, fy), e) <= 2.5 for e in ends)
                    cover += 1 if arc else TRACK if ring else 0
            if cover:
                img.putpixel((x, y), (255, 255, 255, round(cover / (SS * SS) * 255)))
    return img


sizes = [16, 24, 32, 48, 64, 256]
frames = [render(s) for s in sizes]  # each size drawn natively, like the tray
out = Path(__file__).resolve().parent.parent / "packaging" / "quota.ico"
frames[-1].save(out, sizes=[(s, s) for s in sizes], append_images=frames[:-1])
frames[-1].save(out.with_suffix(".png"))
print(out, out.stat().st_size, "bytes")
