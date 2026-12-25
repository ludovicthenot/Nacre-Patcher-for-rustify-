<h1 align="center">Nacre Patcher</h1>

<p align="center">
  A motion design layer for <a href="https://github.com/Davidonchik/rustify">Rustify</a>, the native Spotify client written in Rust.
</p>

<p align="center">
  <a href="https://github.com/ludovicthenot/Nacre-Patcher-for-rustify-/releases/latest/download/Nacre-Patcher.zip"><strong>Download for Windows</strong></a>
  &nbsp;·&nbsp;
  <a href="#install">Install</a>
  &nbsp;·&nbsp;
  <a href="#performance">Performance</a>
  &nbsp;·&nbsp;
  <a href="#sillage">Sillage</a>
  &nbsp;·&nbsp;
  <a href="https://github.com/ludovicthenot/Nacre-Patcher-for-rustify-/releases">Releases</a>
</p>

<p align="center">
  <img src="docs/nacre/opening.webp" alt="The opening of the app: three drops of light become a pearl, the pearl opens, and the player is there" width="100%">
</p>

Nacre Patcher is an add-on, not a new player. [Rustify](https://github.com/Davidonchik/rustify) by [Davidonchik](https://github.com/Davidonchik) and its contributors does the hard part: sign-in, catalog, playback, cache. Nacre Patcher takes Rustify 0.1.8 and adds design, animation, a lighter use of memory and processor, and a few fixes. The app is still called Rustify, and one click brings the original back.

*Nacre* is the French word for mother-of-pearl. This is a one-person project, made in France.

**On this page:** [Performance](#performance) · [Sillage](#sillage) · [The dock](#the-dock) · [The progress bar](#the-progress-bar) · [Full screen and lyrics](#full-screen-and-lyrics) · [Your profile](#your-profile) · [Everything else](#everything-else) · [Install](#install) · [Build](#build)

## Performance

An app that plays music all day should be easy to forget.

### Memory

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/nacre/memory-dark.svg">
  <img src="docs/nacre/memory-light.svg" alt="Memory with 150 covers loaded: 460 MB before Sillage, 356 MB with it, 268 MB once the covers have faded, 179 MB when the window is hidden" width="100%">
</picture>

- Covers and pages you left are let go after a while, and loaded again when you come back.
- A window nobody sees gives its drawing surfaces back after a few seconds.
- What is loaded but not used is handed to Windows. It comes back when it is needed.

On the sign-in screen, before anything is loaded, the patched app takes as much as the original: 164 MB, against 163 MB for Rustify 0.1.8.

### Processor

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/nacre/processor-dark.svg">
  <img src="docs/nacre/processor-light.svg" alt="Music playing behind another window: 17 % of one processor core before, 0.2 % now" width="100%">
</picture>

<p align="center"><sub>One processor core, music playing behind another window</sub></p>

The animations only cost something while you look at them. As soon as you work in another window, the app stops drawing what nobody watches.

| | Frames a second | One core |
| --- | ---: | ---: |
| Behind another window, music playing | 2 | 0.2 % |
| In front, paused | 58 | 5 % |
| In front, music playing, on a 240 Hz screen | 240 | 31 % |

- **Game mode** rests the window and holds the dock still while a game fills the screen.
- **On battery** the app draws 30 frames a second. You can also set your own limit.
- **Every effect can be turned off**, and the reduced motion setting of Windows is respected.

<details>
<summary>How this was measured</summary>

<br>

The middle one of three runs of the tests `memory_use` and `idle_cost` in [`smoke.rs`](crates/rustify/src/smoke.rs), in a release build, with a window of 2560 x 1504 pixels for the memory and 2010 x 1266 for the processor, on an Intel Core 7 240H with Intel Graphics. Memory is what the process reserves, which is more than the number the Task Manager shows first. 31 % of one core is about 2 % in the Task Manager, which counts all 16 threads.

The two values from before come from the same tests in a development build: 1.9.0 for the memory, 1.8.0 for the processor. The sign-in screen was read in the Task Manager.

A real session depends on your library, the size of your window and the options you turn on. Live lyrics in a window that you can still see beside another one keep moving, at 30 frames a second.

</details>

## Sillage

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/nacre/sillage-dark.svg">
  <img src="docs/nacre/sillage-light.svg" alt="A marker moves over a row of tiles. The tiles behind it fade and light up again when it comes back" width="100%">
</picture>

*Sillage* is the French word for the wake of a boat. You move through an app and leave things behind: the covers of a playlist, a page you closed an hour ago. Most apps keep all of it, or clean everything on a timer. Sillage lets each thing fade on its own, by the time since you last used it, and faster once the app takes more memory than you like.

There are Rust crates that drop old cache entries, but they want to own the cache. So I wrote this one. It is small, has no dependencies and knows nothing about Rustify, so you can use it in your own app.

```rust
use sillage::{Pace, Sillage};
use std::time::{Duration, Instant};

let mut wake = Sillage::new(Pace {
    calm: Duration::from_secs(300),   // how long things stay
    hurry: Duration::from_secs(60),   // how long they stay above the limit
    above: 150 * 1024 * 1024,         // the limit, in bytes
});

wake.step(&"settings", Instant::now());   // something is used

for key in wake.fade(Instant::now(), sillage::process::used()) {
    // let go of `key`, and load it again when it is asked for
}
```

It never touches your data. It only remembers keys, so it works next to a `HashMap`, a texture atlas or a database. In Rustify, a cover stays for 5 minutes, or 90 seconds above 150 MB, and a page for 20 minutes, or 5.

**[Read the library in `crates/sillage`](crates/sillage)**

## The dock

<p align="center">
  <img src="docs/nacre/dock.webp" alt="The dock at the top of the screen opens from a small strip into a full player" width="100%">
</p>

A small player at the top edge of your screen, over your other apps. It rests as a thin strip with the name of the song. Move the pointer to it and it opens: cover, controls, volume, like, and a progress bar you can drag.

- Liquid glass that bends what is really behind it, the colors of the cover, or a plain color
- Your own picture, font, colors, corners and outline, on a page with a live preview
- The line that is being sung, if you like
- Works over games, with a keyboard shortcut for when the game holds the mouse
- Can stay out of screenshots and screen sharing

The dock is off at first. The switch is on the Nacre Patcher page.

## The progress bar

<p align="center">
  <img src="docs/nacre/designs.webp" alt="All 26 designs of the progress bar moving with the music" width="100%">
</p>

The progress bar is a live equalizer: bass on the left, treble on the right, and a pulse on every kick. There are 26 designs, each with its own color, height, detail and movement. The cursor can be a wave, a pearl, or your own PNG or SVG, with a tool that cuts out the background.

## Full screen and lyrics

<p align="center">
  <img src="docs/nacre/stage.webp" alt="The cover grows out of the player into the full screen, then the lyrics appear word by word" width="100%">
</p>

The cover grows out of the player and leans toward your pointer. Swipe it to change songs. Light crosses the lyrics word by word as they are sung.

When Spotify has no lyrics for a song, or only knows the time of each line, Nacre Patcher also asks [LRCLIB](https://lrclib.net) and lyrics.ovh. They get the title and the artist, nothing about you, and you can turn it off under *Settings → Lyrics*. For local songs, a `.lrc` file with the same name is read first.

## Your profile

<p align="center">
  <img src="docs/nacre/profile.webp" alt="The bubble at the top right opens the profile, and a click on the name opens the dialog that changes it" width="100%">
</p>

The bubble at the top right opens your own profile, with the artists and songs you played most this month. Change your name or your photo right there. It changes everywhere on Spotify.

## Everything else

| Part | What Nacre adds |
| --- | --- |
| **Motion** | Covers fly to the player when you start a song. Play, like, volume, menus and search are redrawn. |
| **Color** | Your own color for the app, or the color of the song, which melts into the next one. |
| **Windows** | Play, skip and like from the taskbar. *Start with Windows*, quietly in the tray. The album cover in the Windows media player. |
| **Sound** | Crossfade between songs, an even loudness, and a volume slider that rises smoothly. |
| **Languages** | French, next to the five languages Rustify already had. |
| **Fixes** | *Quit* in the tray menu always quits, the close button works after the window was hidden, and an outage of Spotify is no longer called a problem with your connection. |

All of it is set on one page in the app:

<p align="center">
  <img src="docs/nacre/settings.webp" alt="The Nacre Patcher page with the version, the progress bar and its options" width="100%">
</p>

## Install

You need Windows 10 or 11 (64-bit) and a Spotify account. **You do not need to install Rustify first.**

1. Download [**Nacre-Patcher.zip**](https://github.com/ludovicthenot/Nacre-Patcher-for-rustify-/releases/latest/download/Nacre-Patcher.zip) and open it.
2. Start **Nacre Patcher.exe**. It shows which version you have, which one it brings, and whether a newer one is out.
3. Nothing changes before your click.

<p align="center">
  <img src="docs/nacre/launcher.webp" alt="The launcher compares the installed version with its own and updates it" width="440">
</p>

| Your PC | What happens |
| --- | --- |
| No Rustify | Rustify 0.1.8 is downloaded from its author's page, checked and installed, then Nacre is added |
| Rustify 0.1.8 | Nacre is added |
| Older Rustify | It is updated to 0.1.8 first |
| Newer Rustify | You are told first. Your version is kept for the way back |
| Older Nacre | It is updated |

Your music, account and settings stay as they are. After the tour, the launcher removes itself.

> [!NOTE]
> Windows may show a blue SmartScreen warning, because the file is not signed. Choose *More info*, then *Run anyway*. The SHA-256 of every download is in its [release notes](https://github.com/ludovicthenot/Nacre-Patcher-for-rustify-/releases/latest).

**Updates.** The app tells you when a new version is out. One click downloads it, checks it and starts it. If you have 1.5.0 or older, use the new launcher once. When a new Rustify is out, the app tells you but does not install it, because that would remove Nacre. A matching Nacre Patcher follows here.

**Going back.** Open *Nacre Patcher* in the side menu, scroll down and choose *Go back to the original*.

## Build

You need [Rust](https://rustup.rs) and the Visual Studio C++ build tools.

```powershell
cargo build --release --locked -p rustify --bin Rustify
powershell -ExecutionPolicy Bypass -File scripts\package-nacre.ps1
```

The first line builds the app, the second makes the launcher in `dist\nacre`. `scripts\dev.ps1` rebuilds and restarts the app each time you save a file.

This repository starts from Rustify at commit [`3fffd5b`](https://github.com/Davidonchik/rustify/commit/3fffd5bac6b5a405e4ded74585ad29616e02efac). The first commit here is that code, the second is Nacre Patcher, so you can see exactly what changed. Nacre is made for and tested on Windows only.

<details>
<summary>Where things are</summary>

<br>

| Part | Files |
| --- | --- |
| Sillage | `crates/sillage`, used in `crates/rustify/src/traces.rs` |
| Game mode, battery, windows behind | `crates/rustify/src/calm.rs` |
| Dock | `crates/rustify/src/dock.rs`, `dock/` |
| Progress bar | `crates/rustify/src/meter.rs`, `meter/designs.rs`, `gallery.rs` |
| Cursor | `crates/rustify/src/cursor.rs`, `cutout.rs` |
| Full screen and lyrics | `crates/rustify/src/stage.rs`, `verse.rs` |
| Lyrics from other places | `crates/rustify-core/src/lyrics_more.rs` |
| Profile | `crates/rustify/src/me.rs`, `portrait.rs` |
| Opening, tour, flying covers | `crates/rustify/src/intro.rs`, `tour.rs`, `flight.rs` |
| Launcher | `crates/rustify/src/setup/launcher.rs`, `setup/patch.rs` |
| Updates | `crates/rustify/src/renew.rs` |
| Taskbar, start with Windows | `crates/rustify/src/taskbar.rs`, `autostart.rs` |
| Liquid glass | `vendor/rust-glass/src/liquid.rs`, `overlay.rs` |
| Pictures on this page | `scripts/showcase.py`, `scripts/figures.py` |

</details>

The pictures on this page are drawn by the app itself, with made-up songs and covers.

## Next

Themes you can make, save and share, and newer versions of Rustify. Ideas and bug reports are welcome in the [issues](https://github.com/ludovicthenot/Nacre-Patcher-for-rustify-/issues).

## Credits

- [Rustify](https://github.com/Davidonchik/rustify) by Davidonchik and contributors, MIT license. If you enjoy the player, [support its author](https://buymeacoffee.com/Davidonchik).
- Shell icon from [Lucide](https://lucide.dev), ISC license.
- Nacre Patcher by [ludovicthenot](https://github.com/ludovicthenot), [MIT license](LICENSE).

Nacre Patcher is an independent fan project. It is not affiliated with or endorsed by Spotify AB, or by the author of Rustify.
