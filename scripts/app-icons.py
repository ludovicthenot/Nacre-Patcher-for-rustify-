"""Makes the icons of the app from the large pictures in assets/icons.

    python scripts/app-icons.py

Needs Pillow. The pictures come from assets/macos/Rustify.icon, drawn by Icon Composer without margins.
Below 48 pixels glass turns to mud, so these sizes are drawn here: a plain body and bars on whole pixels.
"""
import io
import math
import struct
from pathlib import Path

from PIL import Image, ImageDraw
from PIL.PngImagePlugin import PngInfo

ASSETS = Path(__file__).resolve().parent.parent / "assets"
# The body from top to bottom, and the bars.
LOOKS = {
    "glass": (("8a63ff", "4a1fa8"), ("ffffff", "f1eaff")),
    "dark": (("343436", "141416"), ("b39dff", "7d55f7")),
    "silver": (("9b9b9d", "7b7b7d"), ("ffffff", "ffffff")),
    "graphite": (("4c4c4e", "2a2a2c"), ("ffffff", "ececec")),
    "midnight": (("1d1240", "0a0618"), ("9471ff", "6a41e6")),
    "classic": (("4b2499", "6b45da"), ("f8f0ff", "f8f0ff")),
    # These two have the shell of Nacre Patcher instead of bars.
    "nacre": (("2b3338", "0c1013"), ("ffffff", "cfe3e4")),
    "pearl": (("f7f6f3", "cdd2dc"), ("3a545b", "2a2740")),
}
SHELLS = ("nacre", "pearl")
# Width of a bar, the gap and the heights.
SMALL = {
    16: (2, 1, (4, 8, 12, 7, 4)),
    20: (2, 1, (5, 10, 14, 8, 4)),
    24: (2, 2, (6, 12, 16, 10, 6)),
    32: (3, 2, (9, 16, 22, 14, 8)),
    40: (4, 3, (11, 20, 28, 17, 10)),
}
# Ribs of the shell, its width and the gap between two ribs.
SMALL_SHELL = {16: (5, 14, 0.8), 20: (5, 17, 0.95), 24: (5, 19, 1.2), 32: (5, 25, 1.5), 40: (7, 31, 1.5)}
LARGE = (48, 64, 128, 256)
FINE = 16


def gradient(n, ends):
    top, bottom = ([int(c[i:i + 2], 16) for i in (0, 2, 4)] for c in ends)
    line = Image.new("RGB", (1, n))
    for y in range(n):
        k = y / (n - 1)
        line.putpixel((0, y), tuple(round(a + (b - a) * k) for a, b in zip(top, bottom)))
    return line.resize((n, n))


def body(n, corner=0.31, power=2.6):
    size, r = n * FINE, corner * n * FINE
    mask = Image.new("L", (size, size))
    draw = ImageDraw.Draw(mask)
    for y in range(size):
        up = min(max(r - y - 0.5, y + 0.5 - (size - r), 0) / r, 1)
        inset = round(r * (1 - (1 - up ** power) ** (1 / power)))
        draw.line((inset, y, size - 1 - inset, y), fill=255)
    return mask.resize((n, n), Image.LANCZOS)


def shell(n):
    ribs, wide, gap = SMALL_SHELL[n]
    size = n * FINE
    mask = Image.new("L", (size, size))
    draw = ImageDraw.Draw(mask)
    reach = wide * FINE / 2.08
    # The hinge, where all ribs come from.
    hx, hy = size / 2, size / 2 + reach * 0.62
    spread = math.radians(80)
    step = 2 * spread / ribs
    for i in range(ribs):
        turn = -math.pi / 2 - spread + step * (i + 0.5)
        far = abs(i - (ribs - 1) / 2) / ((ribs - 1) / 2)
        long = reach * (1.62 - 0.42 * far ** 1.6)
        r = math.tan(step / 2) * long / (1 + math.tan(step / 2)) * 1.12
        x, y = hx + (long - r) * math.cos(turn), hy + (long - r) * math.sin(turn)
        dx, dy = -math.sin(turn) * r, math.cos(turn) * r
        draw.polygon([(hx, hy), (x + dx, y + dy), (x - dx, y - dy)], fill=255)
        draw.ellipse((x - r, y - r, x + r, y + r), fill=255)
    for i in range(1, ribs):
        turn = -math.pi / 2 - spread + step * i
        line = [(hx + reach * k * math.cos(turn), hy + reach * k * math.sin(turn)) for k in (0.42, 1.7)]
        draw.line(line, fill=0, width=round(gap * FINE))
    foot, high = reach * 0.5, reach * 0.3
    corners = [(-0.55 * foot, -0.6 * high), (0.55 * foot, -0.6 * high), (foot, 0.7 * high), (-foot, 0.7 * high)]
    draw.polygon([(hx + x, hy + y) for x, y in corners], fill=255)
    return mask


def bars(n):
    width, gap, heights = SMALL[n]
    mask = Image.new("L", (n * FINE, n * FINE))
    draw = ImageDraw.Draw(mask)
    x = (n - 5 * width - 4 * gap) // 2
    for h in heights:
        y = (n - h) / 2
        draw.rounded_rectangle((x * FINE, y * FINE, (x + width) * FINE - 1, (y + h) * FINE - 1), width * FINE / 2, 255)
        x += width + gap
    return mask


def small(n, look):
    back, front = LOOKS[look]
    mask = shell(n) if look in SHELLS else bars(n)
    out = gradient(n, back)
    out.paste(gradient(n, front), (0, 0), mask.resize((n, n), Image.BOX))
    out = out.convert("RGBA")
    out.putalpha(body(n))
    return out


def png(image):
    # By this the app knows its own files in the folders of a Linux desktop.
    note = PngInfo()
    note.add_text("Software", "Rustify icon")
    out = io.BytesIO()
    image.save(out, "PNG", optimize=True, pnginfo=note)
    return out.getvalue()


def ico(images):
    entries, data, at = b"", b"", 6 + 16 * len(images)
    for image in images:
        bytes_ = png(image)
        n = image.width % 256
        entries += struct.pack("<BBBBHHII", n, n, 0, 0, 1, 32, len(bytes_), at + len(data))
        data += bytes_
    return struct.pack("<HHH", 0, 1, len(images)) + entries + data


for look in LOOKS:
    # The usual one is where the packages take it from.
    usual = look == "glass"
    large = Image.open(ASSETS / ("rustify_logo_512.png" if usual else f"icons/{look}.png")).convert("RGBA")
    sizes = [small(n, look) for n in SMALL] + [large.resize((n, n), Image.LANCZOS) for n in LARGE]
    path = ASSETS / ("rustify.ico" if usual else f"icons/{look}.ico")
    path.write_bytes(ico(sizes))
    print(path.name, path.stat().st_size)
