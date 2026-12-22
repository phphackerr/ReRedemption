# ReRedemption

An open-source engine, written in Rust, that runs *Vampire: The Masquerade – Redemption* from the
game's own data files. It reads the game's levels, models, scripts and UI and plays them on
Windows, Linux and Android.

No game files are included. You need your own installed copy of the game; point the engine at the
game's folder (the one containing `Chronicles`, `scenes` and the `.nob` archives).

## Status

Early development, not playable yet. Scenes render with lighting, particles and the in-game UI, and
the game's scripts run, but the campaign cannot be played through. Current work is bringing up the
opening sequence.

## Requirements

- Rust (stable, edition 2024).
- A GPU with DirectX 12, Vulkan, Metal or OpenGL support. On Windows the order is DirectX 12
  (which also runs on DirectX 11 class GPUs), then Vulkan, then OpenGL; elsewhere Vulkan, then
  Metal, then OpenGL. Set `WGPU_BACKEND` (`dx12`, `vulkan`, `metal`, `gl`) to force one.
- For Android: the Android NDK and [`cargo-apk`](https://crates.io/crates/cargo-apk).

Bink movies play inside the game window with audio. Press a key, click or tap to skip.
The `re_video` crate uses `infinitier_bik_decoder` (GPL-3.0-or-later).
The main menu starts with `logo.bik` followed by `trailer.bik`. New Game plays
`intro.bik`. Use `--no-video` to skip Bink videos. In-game cutscenes still play.
Bink playback uses one scaling method at a time. When several switches are
specified, the last one wins.

| Switch | Video processing |
| --- | --- |
| `--video-catmull-rom` | GPU cleanup, luma sharpening and Catmull-Rom scaling |
| `--video-fsr` | GPU FSR 1.0 with EASU and RCAS |
| `--video-fsr-denoise` | Source-resolution denoising and deblocking before EASU and RCAS |
| Default or `--video-cpu` | Lanczos3 scaling on the decoder thread using `fast_image_resize`. The GPU presents the result. |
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

Started with no arguments in the game folder, it opens the game's menu. The game's own options,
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

On touch screens an on-screen joystick and buttons replace the keyboard.

### Game console

See the [console command reference in Russian](console-commands.md) for syntax, examples and current limitations.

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

`apps/re_android` is the Android launcher. It builds the engine as a native library and shows where
to copy the game files on the device:

```powershell
cd apps\re_android
gradle :app:assembleDebug
```

## Project layout

```
apps/
  re_app        desktop executable and Android library: window, input routing, CLI tools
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
  re_audio      sound, music and voice playback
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

## Legal

ReRedemption is an independent project and is not affiliated with or endorsed by the rights holders
of *Vampire: The Masquerade – Redemption*. All trademarks belong to their respective owners. This
repository contains no game assets.
