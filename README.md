# ReRedemption

[![Build](https://github.com/phphackerr/ReRedemption/actions/workflows/build.yml/badge.svg)](https://github.com/phphackerr/ReRedemption/actions/workflows/build.yml)

An open-source engine, written in Rust, that runs *Vampire: The Masquerade – Redemption* from the
game's own data files. It reads the game's levels, models, scripts and UI and plays them on
Windows, Linux and Android.

No game files are included. You need your own installed copy of the game; point the engine at the
game's folder (the one containing `Chronicles`, `scenes` and the `.nob` archives).

## Status

In testing. The single-player game runs from its opening on: exploring, conversations, combat,
disciplines, companions, shops, the haven, cutscenes, saving and loading, with saves the game itself
reads and writes. It has not yet been confirmed from beginning to end in one go, so expect bugs.
Network play and the Storyteller mode are not implemented. Android is at an early stage.

## Playing

Take the archive for Windows or Linux, or the package for Android, from the
[releases](https://github.com/phphackerr/ReRedemption/releases) and unpack it anywhere.

On Linux the program needs glibc 2.35 or newer (Ubuntu 22.04 and later), the libraries of ALSA,
Fontconfig and libxkbcommon, and a driver for Vulkan or OpenGL. A desktop usually has them all; a
bare Ubuntu or Debian gets them with
`sudo apt install libasound2-plugins libfontconfig1 libxkbcommon-x11-0 mesa-vulkan-drivers`.

Start `ReRedemption`: its launcher opens. If the program is not in the game's own folder, choose that
folder there. *Settings* has a page each for the screen (window, borderless window or full screen,
resolution, DirectX 12, Vulkan or OpenGL), detail, sound, controls, gameplay and the launcher
itself, where the folder can be changed later. **Play** starts the game, and leaving the game brings
the launcher back. With *Start the game at once* the launcher stays out of sight until then.

The launcher speaks English and Russian, on Android too: the system's language, or the one chosen on
its last page. To add another, translate a copy of [`en.txt`](apps/re_app/languages/en.txt) in the
same folder; nothing else has to change.

Settings are kept in `reredemption.ini` in the game's folder and saves go to its `SaveGames` folder,
so keep a copy of saves you care about. The launcher remembers the game's folder in `launcher.ini`
under `%APPDATA%\ReRedemption` (`~/.config/ReRedemption` on Linux). `game.log` beside it holds what
the last game had to say if there was no console to say it in.

## Requirements

- Rust (stable, edition 2024) to build it. On Linux also `pkg-config` and the
  development files of ALSA, Fontconfig and udev (`libasound2-dev`, `libfontconfig-dev`,
  `libudev-dev`).
- A GPU with DirectX 12, Vulkan, Metal or OpenGL support. On Windows the order is DirectX 12
  (which also runs on DirectX 11 class GPUs), then Vulkan, then OpenGL; elsewhere Vulkan, then
  Metal, then OpenGL. Choose one in the launcher, or set `WGPU_BACKEND` (`dx12`, `vulkan`, `metal`,
  `gl`), which counts for more.
- For Android: see [its launcher](apps/re_android/README.md).

Bink movies play inside the game window with audio. Space, Enter, Escape or a tap skips them.
The `re_video` crate uses `infinitier_bik_decoder` (GPL-3.0-or-later).
The main menu starts with `logo.bik` followed by `trailer.bik`. New Game plays
`intro.bik`. Skip them with the launcher's *Skip videos* or `--no-video`. In-game cutscenes still play.
Bink playback uses one scaling method at a time, chosen in the launcher or with a switch. When
several switches are specified, the last one wins.

| Switch | Video processing |
| --- | --- |
| `--video-catmull-rom` | GPU cleanup, luma sharpening and Catmull-Rom scaling |
| `--video-fsr` | GPU FSR 1.0 with EASU and RCAS |
| `--video-fsr-denoise` | Source-resolution denoising and deblocking before EASU and RCAS |
| Default or `--video-lanczos` | GPU Lanczos scaling over three pixels to each side |
| `--video-linear` | Bilinear scaling for lower GPU load |

The WGSL implementation of FSR 1.0 is based on [AMD's reference](https://github.com/GPUOpen-Effects/FidelityFX-FSR).
No external player is needed.

Single-player saves are the game's own version 5 files in
`SaveGames/SP0` through `SaveGames/SP29`, read and written by the `re_save` crate. Load lists
occupied slots, including the game's autosave in SP0. Manual saves use SP1 through SP29. Select
a row with the mouse or arrow keys, then use Enter or the dialog button. To replace an existing
save, confirm by pressing Save again; the new save replaces the slot's folder whole, as the game
does.

Saves are read record by record in the order the game writes them, and an unchanged save is
written back byte for byte. The engine restores the party, including companions who joined or left in
play, their inventories, experience and lasting effects, the journal, the travel graph, and the
things of each visited location. Effect scripts, and the scripts of things whose save callbacks
the engine cannot run, keep the data they were saved with. New worlds are written as
`location_N.nsw` files from the installed NIL and NSD resources, with scene objects, transforms,
container state, script arguments, save callbacks, timers and captures.

To test existing saves, set `GAME_DATA` to the game directory and run
`cargo test -p re_app --lib save_slot_roundtrip -- --ignored`. On Windows,
`save_window_roundtrip` also checks loading in a hidden game window.
Both tests write their saves to temporary directories.

The Options screens use the game's NUI layouts. Menu changes are saved in
`reredemption.ini` in the game folder, with `masquerade.ini` providing defaults.
Display settings apply to the game window and subsequently loaded scenes. Sound
uses the system default output. Legacy speaker layouts and colour depths are
stored as preferences only.

## Running

```powershell
# start a Chronicle location the way the game does
cargo run --release -p re_app -- --game-data <game folder> --window-chronicle Prague --window-location PragueCastle

# open a single scene or a raw level
cargo run --release -p re_app -- --game-data <game folder> --window-scene scenes\sew2_35_1.nsd
cargo run --release -p re_app -- --game-data <game folder> --window-level P1_CAST.nil
```

Started with no arguments, it opens the launcher; with any, the game starts without it
(`--game-data <game folder> --window` opens the game's menu). The game's own options,
such as `-size 1024 768`, `-full`, `-nosound` or `-level <name>`, are understood too.

`cargo run -p re_app -- --help` lists every option, including the headless checks below.

### Controls

| Input | Action |
| --- | --- |
| Left click | Move, interact, attack, use UI |
| `Shift` + left click, or middle click | Attack with the weapon's second attack mode |
| Right click | Use a thing or item |
| Push the mouse against a window edge | Turn the camera (left and right edges) or tilt it (top and bottom) |
| Number pad `4` `6` / `8` `2` | Turn / tilt the camera |
| `-` `=` (number pad `-` `+`) | Zoom out / in |
| Hold number pad `5`, `X` or mouse button 5 | Free look with the mouse |
| `F` | Interact with the nearest thing |
| `Esc` | Game menu (Resume, Save, Load, Options, Quit) |
| `` ` `` | Game console (`commands` lists commands, Tab completes names, Page Up/Down scrolls history) |

While you control a character the cursor stays inside the window so it can push against the
edges; switching to another window frees it. Without a character (a level opened on its own) the
camera flies free: `W` `A` `S` `D` / `Q` `E` move it, `Shift` moves faster, right drag looks around
and the mouse wheel zooms.

On a touch screen:

| Touch | Action |
| --- | --- |
| Put a finger down on the lower left and pull | Walk that way |
| Drag on the right | Turn and tilt the camera |
| Pinch | Zoom |
| Tap / hold on something | Left click / right click |
| The large round button | Act on the nearest thing ahead: strike, take, open, talk; hold it to go on striking |
| The round buttons beside it | Second attack mode, discipline (hold it to choose another), feeding |
| A portrait | Lead that character; hold it for the party's orders |
| Items, map and menu at the top right | The windows; Android's Back works as `Esc` |
| In a window | Drag items, tap one to read about it, double-tap to use it; slide a list along; tap next to a small button and it is still pressed |
| When raising a character | The first tap tells the price, the second one pays it |
| In a conversation | Tap to pass over what is said, lift the finger off an answer to give it |

A gamepad works on the computer and on Android. The names are those of an Xbox gamepad:

| Gamepad | Action |
| --- | --- |
| Left / right stick | Walk / camera; press the right one to zoom |
| `A` / `X` | Act on what is ahead / second attack mode |
| `Y` | Cast the discipline; hold it and lean a stick to choose another |
| `LB` `RB` | Previous / next target |
| `LT` / `RT` | Feed / strike |
| Left, right / up on the D-pad | Choose something on the belt / use it |
| Down on the D-pad | Lead the next character |
| `Start` / `Back` | Menu / items; hold `Back` for the map |
| In a window | The stick or the D-pad moves the pointer, `A` and `X` are left and right click, `LB` `RB` change the window, `B` closes it |

The launcher's *Controls* page sets the speed of the camera, the size and visibility of the touch
buttons, a layout for the left hand, and whether the game's own bar stays on a touch screen.

### Game console

The [console command reference](console-commands.md) describes every command with the values it takes,
among them every location for `jump`. The longest lists (templates, scenes, camera paths, texts,
chronicle flags) are in [console-values.md](console-values.md).

Press the physical backquote key to open or close the console. Use Up and Down to recall
commands, Tab to complete a name and Page Up or Page Down to scroll. Command names ignore
case. Quote arguments containing spaces. The launch switches `-console` and `-devmode`
are accepted for compatibility. The console is also available without them.

| Task | Commands |
| --- | --- |
| Look up a command | `commands [prefix]`, `help`, `echo "text"`, `clear` |
| Explore a chronicle | `getcls`, `scenelist`, `whereis`, `jump #2,1`, `jump location [entrance]`, `changechronicle name [location]`, `changescene scene`, `endgame` |
| Control time | `pause`, `resume`, `timescale 1`, `speed 1` (party boost, `speed 0` cancels), `maxfps 60` (0 removes the cap), `framerate 1` |
| Character | `cash 100`, `dropcash 10`, `xp 100`, `humanity 75`, `rename "name"`, `revive`, `god 1`, `advancement`, `vault`, `pack` |
| Disciplines | `adddiscipline name`, `addalldisciplines 1`, `castdiscipline name [target]`, `freecasting on` |
| Scene and scripts | `advance 1 2`, `addthing template`, `getchronflag number`, `setchronflag number`, `clearchronflag number`, `stcmd command [integer x y z w]`, `stcmd2 "message"` |
| Audio | `playmusic name`, `stopmusic`, `musicvolume 50`, `playambient name`, `stopambient`, `ambientvolume 50` |

Gameplay commands require a running game. Changes to character and world state can be saved.
`savepath name` exports the active camera path to a new file under the game data's
`paths` directory. The commands `enemycount enemies.txt` and `totals loot.txt` create reports in the game data directory. Scripts cannot write reports or camera paths. Network statistics and ping
require multiplayer. Room reflections, rendering switches and diagnostic commands use the
features available in this engine.

### Android

`apps/re_android` is the Android launcher. It builds the engine as a library, finds the game
wherever it was copied to on the phone, changes its settings and starts it:

```powershell
cd apps\re_android
.\gradlew :app:assembleRelease
```

## Project layout

```
apps/
  re_app        desktop executable and Android library: launcher, window, input routing, CLI tools
  re_android    Android launcher (Gradle)
crates/
  re_core       math, asset paths, binary readers, deterministic random streams
  re_formats    parsers for every game file format
  re_assets     game data file system over loose files and .nob/.zip archives
  re_config     settings files: the game's masquerade.ini and the engine's own options
  re_codex      script engine: class loading and bytecode interpreter
  re_scene      scene model: render plans, animation, particles, lighting, camera
  re_game       the game: script host, world state, AI, combat, items, party, conversations
  re_ui         UI model: pane contents, layout and hit-testing
  re_render     wgpu renderer for scenes, particles, shadows and the UI
  re_save       the game's save files
  re_audio      sound, music and voice playback
  re_video      Bink movie playback
  re_input      keyboard, mouse and touch state
```

Dependencies only point down the list: the game knows nothing about windows, GPUs or audio devices,
and the renderer knows nothing about game rules.

```
re_app ─┬─ re_render ─┬─ re_ui ─┐
        │             └─────────┼─ re_scene ─┬─ re_config ─┐
        ├─ re_game ── re_codex  │            └─────────────┼─ re_assets ── re_formats ── re_core
        ├─ re_audio ────────────┴──────────────────────────┘
        ├─ re_config
        └─ re_input
```

`re_save` rests on `re_formats` and serves `re_game` and `re_app`; `re_video` stands on its own below
`re_app`.

The launcher is written with [Fused](https://github.com/phphackerr/fused). Its windows are the
`.fused` files in `apps/re_app/src/launcher`.

## Development

```powershell
cargo fmt --all
cargo test --workspace
```

Checks that run against an installed game without opening a window:

```powershell
cargo run --release -p re_app -- --game-data <game folder> --check-assets
cargo run --release -p re_app -- --game-data <game folder> --scene-smoke-limit 1000 --scene-smoke-strict
cargo run --release -p re_app -- --game-data <game folder> --render-scene-smoke-limit 1000 --render-scene-smoke-strict
cargo run --release -p re_app -- --game-data <game folder> --render-scene-gpu-smoke scenes\sew2_35_1.nsd
```

GPU smoke frames differ slightly between backends; compare hashes on the same backend.

### Making a release

```powershell
python tools/licenses.py   # after changing dependencies: renews THIRD_PARTY_LICENSES.txt
python tools/package.py    # builds the program and packs it with its papers into dist/
```

GitHub tests and builds every change for Windows, Linux and Android. To publish a release, raise
`version` in `Cargo.toml`, commit, and push a tag with that version:

```powershell
git tag v0.1.0
git push origin v0.1.0
```

Started by hand on the *Actions* page, the same workflow prepares the release as a draft instead.
The Android package only joins a release if the repository has the
[key to sign it with](apps/re_android/README.md#build).

## Licence

Copyright (C) 2026 phphackerr and contributors.

ReRedemption is free software: you can redistribute it and/or modify it under the terms of the
[GNU General Public License](LICENSE) as published by the Free Software Foundation, either version 3
of the License, or (at your option) any later version. It is distributed in the hope that it will be
useful, but WITHOUT ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR
A PARTICULAR PURPOSE.

It stands on the work of many others: see the [credits](CREDITS.md) and the
[licences of the software it uses](THIRD_PARTY_LICENSES.txt).

## Legal

ReRedemption is an independent project. It is not affiliated with or endorsed by
Nihilistic Software, Activision, Paradox Interactive or any other holder of rights in *Vampire: The
Masquerade – Redemption*. All trademarks belong to their respective owners. This repository and its
releases contain no files of the game; a legally acquired copy is needed to play.
