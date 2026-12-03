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

## Running

```powershell
# start a Chronicle location the way the game does
cargo run --release -p re_app -- --game-data <game folder> --window-chronicle Prague --window-location PragueCastle

# open a single scene or a raw level
cargo run --release -p re_app -- --game-data <game folder> --window-scene scenes\sew2_35_1.nsd
cargo run --release -p re_app -- --game-data <game folder> --window-level P1_CAST.nil
```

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
| `Esc` | Game menu (Resume, Quit) |
| `` ` `` | Developer console (`help` lists commands) |

While you control a character the cursor stays inside the window so it can push against the
edges; switching to another window frees it. Without a character (a level opened on its own) the
camera flies free: `W` `A` `S` `D` / `Q` `E` move it, `Shift` moves faster, right drag looks around
and the mouse wheel zooms.

On touch screens an on-screen joystick and buttons replace the keyboard.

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
