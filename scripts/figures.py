"""Draws the figures of the README as SVG, each for a light and a dark page.

    python scripts/figures.py docs/nacre

The memory was read from a real window with made-up songs, once with plain Rustify 0.2.2
and once with Nacre. The processor comes from the ignored test `idle_cost`, and what it
was before was measured the same way with 1.8.0.
"""

import math
import sys
from pathlib import Path

out = Path(sys.argv[1])
FONT = "-apple-system, 'Segoe UI', 'Noto Sans', Helvetica, Arial, sans-serif"
MODES = {
    "light": dict(ink="#1f2328", soft="#59636e", mark="#6a4ce2", calm="#b7bcc4", line="#d1d9e0", ghost="#eceef1"),
    "dark": dict(ink="#f0f6fc", soft="#9198a1", mark="#9887ef", calm="#565e69", line="#3d444d", ghost="#1b212a"),
}
WIDTH = 760


def bars(name, about, rows, unit):
    """One bar a row. The quiet ones are without Nacre, or how it was before."""
    left, step, thick = 236, 44, 18
    high = step * len(rows) + 8
    most = max(v for _, _, v in rows)
    for mode, c in MODES.items():
        body = [f'<line x1="{left}" y1="4" x2="{left}" y2="{high - 4}" stroke="{c["line"]}"/>']
        for n, (label, note, value) in enumerate(rows):
            y = 4 + step * n + step / 2
            w = max(value / most * (WIDTH - left - 84), 5)
            fill = c["mark"] if label.startswith(("With", "Since")) else c["calm"]
            r = min(4, w / 2)
            top, low = y - thick / 2, y + thick / 2
            body.append(f'<text x="{left - 16}" y="{y - 1}" text-anchor="end" font-size="15" font-weight="600" fill="{c["ink"]}">{label}</text>')
            body.append(f'<text x="{left - 16}" y="{y + 15}" text-anchor="end" font-size="12.5" fill="{c["soft"]}">{note}</text>')
            body.append(
                f'<path d="M{left} {top}H{left + w - r:.1f}q{r} 0 {r} {r}V{low - r}q0 {r} {-r} {r}H{left}z" fill="{fill}"/>')
            body.append(
                f'<text x="{left + w + 10:.1f}" y="{y + 5.5}" font-size="16" font-weight="600" fill="{c["ink"]}">{value:g} {unit}</text>')
        write(name, mode, high, about, "\n".join(body))


def write(name, mode, high, about, body):
    path = out / f"{name}-{mode}.svg"
    path.write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDTH} {high}" width="{WIDTH}" height="{high}" '
        f'role="img" aria-label="{about}" font-family="{FONT}">\n{body}\n</svg>\n', encoding="utf-8", newline="\n")
    print(path, path.stat().st_size)


def smooth(t):
    t = min(max(t, 0), 1)
    return t * t * (3 - 2 * t)


def wake():
    """Something moves over the pages of an app. What it has left fades, and it
    is there again when it comes back."""
    count, long, parts = 11, 12.0, 96
    size, gap, top, high = 50, 14, 62, 182
    left = (WIDTH - count * size - (count - 1) * gap) / 2
    middle = [left + size / 2 + n * (size + gap) for n in range(count)]

    def boat(t):
        """There and back, with a rest at each end."""
        t = t % 1
        k = smooth((t - 0.04) / 0.42) if t < 0.5 else 1 - smooth((t - 0.54) / 0.42)
        return middle[0] + (middle[-1] - middle[0]) * k

    # Two rounds, so the second one starts the way it ends.
    fine = 20
    light = [[] for _ in range(count)]
    now, last = [0.1] * count, [-9.0] * count
    for i in range(2 * parts * fine):
        t = i / fine / parts * long
        x = boat(t / long)
        for n in range(count):
            if abs(x - middle[n]) < size * 0.62:
                last[n] = t
            goal = 1.0 if t - last[n] < 1.1 else 0.0
            now[n] += (goal - now[n]) * (1 - math.exp(-long / parts / fine / (0.09 if goal else 0.55)))
        if i >= parts * fine and i % fine == 0:
            for n in range(count):
                light[n].append(now[n])
    total = [sum(light[n][i] for n in range(count)) for i in range(parts)]
    most = max(total)

    def frames(name, values):
        rows = [f"{100 * i / parts:.2f}%{{{v}}}" for i, v in enumerate(values)]
        return f"@keyframes {name}{{{''.join(rows)}100%{{{values[0]}}}}}"

    for mode, c in MODES.items():
        style = [frames("boat", [f"transform:translateX({boat(i / parts):.1f}px)" for i in range(parts)])]
        style += [frames(f"p{n}", [f"opacity:{light[n][i]:.2f}" for i in range(parts)]) for n in range(count)]
        track = 300
        style.append(frames("sum", [f"transform:scaleX({total[i] / most:.3f})" for i in range(parts)]))
        style.append(f".a{{animation:{long}s linear infinite}}")
        style.append(".b{animation-name:boat}.s{animation-name:sum;transform-origin:0 0}")
        style += [f".p{n}{{animation-name:p{n}}}" for n in range(count)]
        # Without motion it shows one moment of the way.
        still = parts * 3 // 10
        style.append("@media (prefers-reduced-motion:reduce){.a{animation:none}}")
        body = [f"<style>{''.join(style)}</style>"]
        for n, x in enumerate(middle):
            box = f'x="{x - size / 2:.1f}" y="{top}" width="{size}" height="{size}" rx="11"'
            body.append(f'<rect {box} fill="{c["ghost"]}"/>')
            body.append(f'<g class="a p{n}" opacity="{light[n][still]:.2f}"><rect {box} fill="{c["mark"]}"/>'
                        f'<circle cx="{x:.1f}" cy="{top + size / 2}" r="9" fill="none" stroke="#fff" stroke-opacity=".75" stroke-width="3"/></g>')
        body.append(f'<g class="a b" transform="translate({boat(still / parts):.1f} 0)">'
                    f'<text y="20" text-anchor="middle" font-size="13" font-weight="600" fill="{c["ink"]}">you</text>'
                    f'<path d="M-6 32h12l-6 9z" fill="{c["ink"]}" stroke="{c["ink"]}" stroke-width="2" stroke-linejoin="round"/></g>')
        y = top + size + 48
        at = middle[0] - size / 2
        body.append(f'<text x="{at}" y="{y + 4.5}" font-size="13" fill="{c["soft"]}">Memory kept</text>')
        body.append(f'<rect x="{at + 96}" y="{y - 4}" width="{track}" height="8" rx="4" fill="{c["ghost"]}"/>')
        body.append(f'<rect class="a s" x="0" y="{y - 4}" width="{track}" height="8" rx="4" fill="{c["mark"]}" '
                    f'style="transform-box:fill-box"/>'.replace('x="0"', f'x="{at + 96}"'))
        write("sillage", mode, high, "What you leave fades behind you and is loaded again when you come back", "\n".join(body))


bars("memory", "Memory after 5 minutes of rest: 398 MB for Rustify 0.2.2, 250 MB with Nacre. Minimized for a while: 235 MB and 3 MB",
     [("Rustify 0.2.2", "after 5 minutes of rest", 398), ("With Nacre", "after 5 minutes of rest", 250),
      ("Rustify 0.2.2", "minimized for a while", 235), ("With Nacre", "minimized for a while", 3)], "MB")
bars("processor", "Music behind another window: 17 percent of one core before, 0.4 percent now",
     [("Nacre 1.8.0", "before", 17), ("Since 1.9.0", "now", 0.4)], "%")
wake()
