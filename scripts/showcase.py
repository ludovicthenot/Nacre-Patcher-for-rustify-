"""Turns the frames of the ignored tests `showcase`, `showcase_bars`,
`showcase_profile`, `showcase_themes`, `dock_showcase`, `launcher_screens`, `stories_film` and `said_film` into the pictures of the README.

    python scripts/showcase.py FRAMES docs/nacre
"""

import sys
from pathlib import Path

from PIL import Image, ImageDraw

source, out = Path(sys.argv[1]), Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)


def corners(size, radius):
    big = Image.new("L", (size[0] * 4, size[1] * 4))
    ImageDraw.Draw(big).rounded_rectangle((0, 0, size[0] * 4 - 1, size[1] * 4 - 1), radius * 4, fill=255)
    return big.resize(size, Image.LANCZOS)


def rounded(im):
    """Round corners, clear outside, for a light and a dark page."""
    im.putalpha(corners(im.size, round(im.width / 52)))
    return im


def film(name, files, fps, edit, quality=72, hold=0, first=0):
    """`first` is the frame it opens with. The ones before it come at the end."""
    pictures = [rounded(edit(Image.open(f).convert("RGB"))) for f in files]
    times = [round(1000 / fps)] * len(pictures)
    times[-1] += hold
    pictures, times = pictures[first:] + pictures[:first], times[first:] + times[:first]
    path = out / f"{name}.webp"
    pictures[0].save(path, save_all=True, append_images=pictures[1:], duration=times,
                     loop=0, quality=quality, method=4, minimize_size=False)
    print(f"{path}: {len(pictures)} frames, {pictures[0].size}, {path.stat().st_size / 1e6:.1f} MB")


def wide(width):
    return lambda im: im.resize((width, round(im.height * width / im.width)), Image.LANCZOS)


def frames(folder, pattern="*.png"):
    return sorted((source / folder).glob(pattern))


PANEL = (14, 15, 20)
SIZE, STEP, GAP, EDGE = (723, 213), (741.5, 231.05), 20, 34
COUNT = 33


TILE = corners(SIZE, 27)


def designs(im):
    """The tiles of the page in three columns instead of two, on a panel."""
    rows = COUNT // 3
    wide_, high = 3 * SIZE[0] + 2 * GAP + 2 * EDGE, rows * SIZE[1] + (rows - 1) * GAP + 2 * EDGE
    page = Image.new("RGB", (wide_, high), PANEL)
    for n in range(COUNT):
        x, y = round(510 + n % 2 * STEP[0]), round(345 + n // 2 * STEP[1])
        tile = im.crop((x, y, x + SIZE[0], y + SIZE[1]))
        page.paste(tile, (EDGE + n % 3 * (SIZE[0] + GAP), EDGE + n // 3 * (SIZE[1] + GAP)), TILE)
    return wide(1200)(page)


film("opening", frames("opening"), 30, wide(1280))
film("stage", frames("stage"), 30, wide(1200), hold=700, first=75)
film("themes", frames("themes")[::2], 15, wide(1200), quality=70)
film("profile", frames("profile"), 30, wide(1200), hold=900, first=66)
film("dock", frames("dock"), 30, lambda im: im.crop((0, 0, im.width, 330)), quality=82)
film("designs", frames("bars")[::2], 15, designs, quality=70)
film("launcher", frames("launcher", "launcher-film-*.png"), 30, wide(840), hold=1200, first=112)
rounded(wide(1600)(Image.open(source / "stills" / "000.png").convert("RGB"))).save(out / "settings.webp", quality=88, method=6)


def wrapped():
    """One scene of each story, two above and three below. They come from the ignored test `stories_film`."""
    gap, big, small = 20, (790, 498), (520, 328)
    page = Image.new("RGBA", (1600, big[1] + gap + small[1]), (0, 0, 0, 0))
    for n, scene in enumerate(["1-3", "0-5", "3-2", "4-2", "2-5"]):
        size = big if n < 2 else small
        x = n * (big[0] + gap) if n < 2 else (n - 2) * (small[0] + gap)
        tile = Image.open(source / f"70-story-1340-{scene}-2.png").convert("RGB").resize(size, Image.LANCZOS)
        page.paste(tile, (x, 0 if n < 2 else big[1] + gap), corners(size, 22))
    page.save(out / "wrapped.webp", quality=88, method=6)


wrapped()
rounded(wide(1600)(Image.open(source / "51-said-big.png").convert("RGB"))).save(out / "translated.webp", quality=88, method=6)
