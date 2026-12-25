"""Turns the frames of the ignored tests `showcase`, `showcase_bars`, `dock_showcase`
and `launcher_screens` into the pictures of the README.

    python scripts/showcase.py FRAMES docs/nacre
"""

import sys
from pathlib import Path

from PIL import Image

source, out = Path(sys.argv[1]), Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)


def film(name, files, fps, edit, quality=72, hold=0):
    frames = [edit(Image.open(f).convert("RGB")) for f in files]
    times = [round(1000 / fps)] * len(frames)
    times[-1] += hold
    path = out / f"{name}.webp"
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=times,
                   loop=0, quality=quality, method=4, minimize_size=False)
    print(f"{path}: {len(frames)} frames, {frames[0].size}, {path.stat().st_size / 1e6:.1f} MB")


def wide(width):
    return lambda im: im.resize((width, round(im.height * width / im.width)), Image.LANCZOS)


def frames(folder, pattern="*.png"):
    return sorted((source / folder).glob(pattern))


def designs(im):
    """The 26 tiles of the page in three columns instead of two."""
    left, top, step = 284, 262, (517, 154)
    size, gap = (505, 142), 12
    page = Image.new("RGB", (3 * size[0] + 2 * gap, 9 * size[1] + 8 * gap), (13, 17, 23))
    for n in range(26):
        x, y = left + n % 2 * step[0], top + n // 2 * step[1]
        tile = im.crop((x, y, x + size[0], y + size[1]))
        # The last row has only two of them and stands in the middle.
        aside = (size[0] + gap) // 2 if n >= 24 else 0
        page.paste(tile, (n % 3 * (size[0] + gap) + aside, n // 3 * (size[1] + gap)))
    return wide(1200)(page)


film("opening", frames("opening"), 24, wide(1000), hold=900)
film("stage", frames("stage"), 24, wide(1000), hold=500)
film("dock", frames("dock"), 30, lambda im: im.crop((0, 0, im.width, 330)), quality=80)
film("designs", frames("bars"), 24, designs)
film("launcher", frames("launcher", "launcher-film-*.png")[::2], 12, lambda im: im, hold=1500)
Image.open(source / "stills" / "000.png").convert("RGB").save(out / "settings.webp", quality=88, method=6)
