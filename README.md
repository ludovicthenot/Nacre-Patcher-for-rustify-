<p align="center">
  <img src="docs/nacre/opening.webp" alt="Three drops of light become a pearl, and the pearl opens into Rustify" width="100%">
</p>

<h1 align="center">Nacre Patcher for Rustify</h1>

<p align="center">
  <strong>A motion design layer for <a href="https://github.com/Davidonchik/rustify">Rustify</a>, the native Spotify client written in Rust.</strong><br>
  A dock at the edge of your screen, 26 living progress bars, a new full screen. As light as before.
</p>

<p align="center">
  <a href="https://github.com/ludovicthenot/Nacre-Patcher-for-rustify-/releases/latest/download/Nacre-Patcher.zip"><strong>Download for Windows</strong></a>
  &nbsp;·&nbsp;
  <a href="#install">How to install</a>
  &nbsp;·&nbsp;
  <a href="#whats-next">What's next</a>
  &nbsp;·&nbsp;
  <a href="https://github.com/Davidonchik/rustify">The original Rustify</a>
</p>

---

**Nacre Patcher is an add-on, not a new player.** [Rustify](https://github.com/Davidonchik/rustify) by [Davidonchik](https://github.com/Davidonchik) and its contributors does the hard part: sign-in, catalog, playback, cache. Nacre Patcher takes Rustify 0.1.8 and adds design, animation and a few fixes on top. The app is still called Rustify, and you can go back to the original with one click.

*Nacre* is the French word for mother-of-pearl. This is a one-person project, made in France with a lot of passion.

## Nacre Dock

<p align="center">
  <img src="docs/nacre/dock.webp" alt="The dock at the top of the screen opens from a small strip into a full player" width="100%">
</p>

A small player that lives at the top edge of your screen, over your other apps. It rests as a thin strip with the song name. Move the pointer to it and it pours open: cover, controls, volume, like, and a progress bar you can drag.

- Liquid glass that bends what is really behind it, or the colors of the cover, or a plain color of your choice
- Transparency, curved edges, size and what it shows at rest are yours to set
- A new song shows its cover for a moment, and its name arrives in the colors of that cover
- Like a song and the little bars close up into a heart
- Can show the line that is being sung
- Works over games: a keyboard shortcut opens it even when the game holds the mouse
- Can stay out of screenshots and screen sharing

**Make it yours.** *Customize the dock* opens a page with a live preview: put your own picture behind it and drag it into place, pick any font on your PC or add a file, and choose the colors, the corners, the outline, the shape of the cover, what is shown, how it opens and where it hangs. Letters turn dark or light by themselves to fit your picture.

The dock is off at first. The tour offers it, and the switch is on the Nacre Patcher page.

## A progress bar that hears the music

<p align="center">
  <img src="docs/nacre/designs.webp" alt="All 26 progress bar designs moving with the music" width="100%">
</p>

The progress bar is a live equalizer: bass on the left, treble on the right, and a pulse on every kick. Pick one of **26 designs**, then set its color, height, detail and movement. Even the cursor is yours: a wave, a pearl, or your own PNG or SVG, with a tool that cuts out the background. Choose another design and a wave runs from the cursor and turns the old one into the new one.

## A new full screen

<p align="center">
  <img src="docs/nacre/stage.webp" alt="The cover grows out of the player into the full screen, then the lyrics appear word by word" width="100%">
</p>

The cover grows out of the player and leans toward your pointer. Swipe it to change songs. Light crosses the lyrics word by word as they are sung, first in the colors of nacre, then white. Three pearls count down while nobody sings, and the next song waits at the side.

When Spotify has no lyrics for a song, or only knows the time of each line, Nacre Patcher also asks [LRCLIB](https://lrclib.net) and lyrics.ovh. They get the title and the artist, nothing about you, and you can turn it off under *Settings → Lyrics*. For local songs, a `.lrc` file with the same name is read first.

## And everywhere else

- Covers that fly to the player when you start a song
- Play, like, volume and menus redrawn with motion of their own
- A new search field, and a background that drifts with the music
- An opening animation, and a short guided tour the first time
- Your own color for the app, or the color of the song, which melts into the next one
- Previous, play, next and like in the Windows taskbar, when you point at the icon of the app
- *Start with Windows*, which waits quietly in the tray
- Crossfade between songs
- A complete French translation, next to the five languages Rustify already had
- One page for all Nacre settings. Every effect can be turned off, and the reduced motion setting is respected

<p align="center">
  <img src="docs/nacre/settings.webp" alt="The Nacre Patcher settings page" width="80%">
</p>

## Still light

More design, same memory. I measured the original 0.1.8 and the patched app on the same PC, three times each, on the sign-in screen with the dock off:

| | Rustify 0.1.8 | With Nacre Patcher |
| --- | --- | --- |
| Memory in Task Manager | 163 MB | 164 MB |

In daily use, signed in and playing, my own Rustify with Nacre 1.9.0 took roughly 300 to 400 MB. Since 1.9.1 it cleans up behind itself:

- Covers and pages you left fade after a while, like the wake of a boat, and load again when you come back. Above 150 MB they fade faster.
- A window nobody sees gives its drawing surfaces back after a few seconds.
- What is loaded but not used is handed to Windows, so Task Manager shows little of it. It comes back when it is needed.

In my test with a 2560 x 1504 window and 150 covers, the memory the app reserves went from 460 to 356 MB, and to about 180 MB once the window is hidden and the covers have faded. The number depends on your library, your window size and the options you turn on.

The part that remembers what you used is a small Rust library without dependencies, [Sillage](crates/sillage), and you can use it in your own app.

**It steps aside when you do something else.** Since 1.9.0 the window draws almost nothing while you work in another one. In my test on a 240 Hz screen, music playing behind another window went from about 17 % of one processor core to 0.2 %. *Game mode* rests the window and holds the dock still while a game fills the screen, and on battery the app draws 30 frames a second. Both can be turned off.

## Small bugs fixed on the way

I needed these for the patcher, so they are in:

- **The album cover now shows in the Windows media player.** Before, only the title and the artist arrived there.
- **Songs play at an even loudness**, and the volume slider rises smoothly instead of being loud from the start.
- **Quit in the tray menu always quits**, even if a part of the app is stuck.
- **The close button works again** after a hidden window is reopened from its icon.
- **Clearer messages when Spotify is down.** An outage is no longer called a problem with your connection.

## Install

You need Windows 10 or 11 (64-bit) and a Spotify account. **You do not need to install Rustify first: the patcher can install both.**

1. Download [**Nacre-Patcher.zip**](https://github.com/ludovicthenot/Nacre-Patcher-for-rustify-/releases/latest/download/Nacre-Patcher.zip) and open it.
2. Start **Nacre Patcher.exe**.
3. It looks at your PC, tells you what it found, and waits for your click.

<p align="center">
  <img src="docs/nacre/launcher.webp" alt="The launcher checks the PC, downloads Rustify and adds Nacre Patcher" width="420">
</p>

| Your PC | What the patcher does |
| --- | --- |
| No Rustify | Downloads Rustify 0.1.8 from its author's GitHub page, checks it, installs it and adds Nacre |
| Rustify 0.1.8 | Adds Nacre |
| An older Rustify | Updates it to 0.1.8 and adds Nacre |
| A newer Rustify | Tells you first, then sets up 0.1.8 with Nacre and keeps your version for the way back |

Your music, account and settings stay as they are. When the tour is over, the launcher removes itself.

**Windows may show a blue SmartScreen warning**, because the file is not signed. Choose *More info*, then *Run anyway*. The SHA-256 of every download is in its [release notes](https://github.com/ludovicthenot/Nacre-Patcher-for-rustify-/releases/latest).

**To go back,** open *Nacre Patcher* in the side menu, scroll down and choose *Go back to the original*.

**Updates:** from version 1.6.0 on, Nacre Patcher tells you when a new version is out. Click *Update* and it downloads it, checks it and starts again by itself. If you have 1.5.0 or older, install the new launcher once.

When a new Rustify is out, the app tells you but does not install it, because that would remove Nacre. A matching Nacre Patcher will follow here.

## What's next

This is version 1.9.1 and there is a lot more to come:

- **Themes** you can make, save and share
- Newer versions of Rustify

Ideas and bug reports are welcome in the [issues](https://github.com/ludovicthenot/Nacre-Patcher-for-rustify-/issues).

## Build it yourself

You need [Rust](https://rustup.rs) and the Visual Studio C++ build tools.

```powershell
cargo build --release --locked -p rustify --bin Rustify
powershell -ExecutionPolicy Bypass -File scripts\package-nacre.ps1
```

The first line builds the app. The second makes the launcher in `dist\nacre`. `scripts\dev.ps1` rebuilds and restarts the app each time you save a file.

This repository starts from Rustify at commit [`3fffd5b`](https://github.com/Davidonchik/rustify/commit/3fffd5bac6b5a405e4ded74585ad29616e02efac). The first commit here is that code, the second is Nacre Patcher, so you can see exactly what changed. Nacre is made for and tested on Windows only. The Linux and macOS notes come from the original.

<details>
<summary>Where things are</summary>

| Part | Files |
| --- | --- |
| Dock | `crates/rustify/src/dock.rs`, `dock/` |
| Progress bar designs | `crates/rustify/src/meter.rs`, `meter/designs.rs`, `gallery.rs` |
| Custom cursor | `crates/rustify/src/cursor.rs`, `cutout.rs` |
| Full screen and lyrics | `crates/rustify/src/stage.rs`, `verse.rs` |
| Lyrics from other places | `crates/rustify-core/src/lyrics_more.rs` |
| Opening, tour, flying covers | `crates/rustify/src/intro.rs`, `tour.rs`, `flight.rs` |
| Launcher | `crates/rustify/src/setup/launcher.rs`, `setup/patch.rs` |
| Updates | `crates/rustify/src/renew.rs` |
| Game mode, battery | `crates/rustify/src/calm.rs` |
| Memory that fades | `crates/sillage`, `crates/rustify/src/traces.rs` |
| Taskbar buttons, start with Windows | `crates/rustify/src/taskbar.rs`, `autostart.rs` |
| Liquid glass | `vendor/rust-glass/src/liquid.rs`, `overlay.rs` |

</details>

The pictures on this page are drawn by the app itself, with made-up songs and covers.

## Credits and license

- [**Rustify**](https://github.com/Davidonchik/rustify) by Davidonchik and contributors, MIT license. If you enjoy the player, [support its author](https://buymeacoffee.com/Davidonchik).
- Shell icon from [Lucide](https://lucide.dev), ISC license.
- Nacre Patcher by [ludovicthenot](https://github.com/ludovicthenot), [MIT license](LICENSE).

Nacre Patcher is an independent fan project. It is not affiliated with or endorsed by Spotify AB, or by the author of Rustify.
