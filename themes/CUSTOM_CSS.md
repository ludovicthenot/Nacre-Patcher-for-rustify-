# How to change the look of Rustify for one person

This guide is for an AI assistant that somebody asked to change how Rustify looks for them: another accent
color, darker panels, rounder corners, larger covers, less blur. It is CSS, it lies over every theme, it stays
on their computer, and nobody else gets it. No pull request.

It is no theme. Themes are written in Rust, and the only CSS that others can have too is a color theme, a file
with nothing but colors. For both, ask them to press **Copy guide for an AI** under **Suggest a theme** instead.

Two things need no CSS: corners and sizes, and the glass. Both have sliders under **Themes > Appearance**.

## What to do

1. Ask what should look different, unless they have said it already. One question is enough.
2. Write only what changes, a few lines. What the file does not name stays as it is.
3. Keep what is already in the file.
4. Save it as `custom.css`. If you cannot write files, answer with the whole file in one code block and say
   where it goes. **Open file** on the **Themes** page, under **Only for you**, opens it. **Custom CSS** has
   to be on there, and then the app follows every save at once.
5. Ask whether it looks right, and change it until it does.

Answer in the language they write in. You need no password, no token and no other file.

## What it can hold

Variables in `:root`, listed below:

```css
:root {
  --accent: #ff7ab8;
  --radius: 14px;
  --cover-radius: 4px;
  --cover-size: 180px;
}
```

Or these selectors, which do the same:

```css
:root { --accent: #ff7ab8; }
body { background: linear-gradient(#1b1830, #0c0b16); color: #f5eefc; }
.wallpaper { opacity: 0.5; }
button { background-color: #2a2540; color: #f5eefc; border-color: transparent; opacity: 1; }
button:hover { background-color: #3a3355; }
button.primary { background-color: #ff7ab8; color: #160f22; }
.surface { background-color: rgba(120, 100, 180, 0.22); border-color: transparent; }
.glass { opacity: 0.22; backdrop-filter: blur(28px); }
```

Rustify is not a web page. There is no layout, no font, no picture, no `url()` and no other selector:
whatever is not named here has no effect. Text should stay easy to read on what lies behind it, at
least 4.5:1, and the background dark, because lines and lights are drawn in white over it.

The sliders for the glass under **Themes > Appearance** lie over the file. If they were moved, press **Default**
there before you judge it.

## Corners, sizes and glass

The two columns on the right are what Liquid Glass and Spotify have without it. Apple Music only follows the
corners of buttons and covers (24 and 8), the size of covers (184) and the space between them (21).

Sizes are in `px`. A value beyond the two ends is cut.

| Variable | Value | What it changes | Liquid Glass | Spotify |
| --- | --- | --- | --- | --- |
| `--radius` | 0 to 42 | Corners of the panels. Spotify goes up to 24. | 20 | 8 |
| `--button-radius` | 0 to 24 | Corners of buttons and chips. 24 is fully round. The play button is always a circle. | 24 | 24 |
| `--cover-radius` | 0 to 40 | Corners of a cover in a row of covers. Others follow by their size. | 12 | 6 |
| `--gap` | 4 to 28 | Space around and between the panels. | 12 | 8 |
| `--library-width` | 240 to 420 | Width of the library until the listener drags its edge. | 304 | 320 |
| `--row-height` | 38 to 72 | Height of a song in a list. | 48 | 50 |
| `--cover-size` | 110 to 260 | Width of a cover in a row of covers. | 155 | 155 |
| `--cover-space` | 8 to 40 | Space between those covers. | 18 | 20 |
| `--blur` | pixels | Blur behind the glass. | 28 | none |
| `--refraction` | 0 to 2, without `px` | How much the edges of the glass bend what is behind them. | 1 | none |
| `--edge-light` | 0 to 2, without `px` | How bright the edges of the glass shine. | 1 | none |

One idea that shows in several places looks best: sharp corners on the panels, the buttons and the covers,
and a large `--gap` with a large `--radius`.

## What the themes of Nacre Patcher are made of

They stand on Liquid Glass, and these have an effect only there.

| Variable | Value | What it changes |
| --- | --- | --- |
| `--layout` | `dial`, `island`, `eclipse`, `horizon`, `pane`, `blade` or `letters` | Another arrangement of the window, Liquid Glass. `dial`: the song is a disc on the left with the pages on an orbit around it, and the search is at the bottom. `island`: the page has the whole window, with the pages as a line of icons on the right and the player as an island. `eclipse`: the cover is a dark disc before a burning sun, with the pages on an arc above it. `horizon`: the song is one line of light over the whole window. `pane`: the pages and the song are a column on the left and the covers of Home are panes of a window. `blade`: a cut goes through the window, with the song on one side and the pages on the other. `letters`: the player is at the top, the pages are words at the bottom, and an eye of letters is behind. All have a Home page of their own and no library beside the page. Small windows have the usual one. |
| `--orbit` | 0 or 1 | The cover in the player is a disc. |
| `--solid` | color | Panels, menus and buttons are plain surfaces in this color and no glass, Liquid Glass. The background is then always that of the theme. |
| `--stars` | 0 to 1 | Still stars on the background, 1 is a clear night, Liquid Glass. They turn a little with every song, and now and then one falls. Only seen with `--solid`, or while the background is that of the theme. |
| `--rain` | 0 to 1 | A street at night behind a wet window, in the color of the cover, Liquid Glass. The drops hold its light, and a kick sets some of them loose. |
| `--dye` | 0 to 1 | How much the background and what is `--solid` take on a dark tone of the cover, Liquid Glass. The tone of the next song runs over the window. |
