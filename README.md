# FireRed Reforged 3D

**Pokémon FireRed, rebuilt as a native 3D PC game, with downloadable Windows builds and controller support.**

[![Build and release](https://github.com/navyas321/firered-reforged-3d/actions/workflows/build.yml/badge.svg)](https://github.com/navyas321/firered-reforged-3d/actions/workflows/build.yml)
[![Latest release](https://img.shields.io/github/v/release/navyas321/firered-reforged-3d?include_prereleases)](https://github.com/navyas321/firered-reforged-3d/releases)
![Platform](https://img.shields.io/badge/platform-Windows-blue)
![Non-commercial](https://img.shields.io/badge/licence-non--commercial-green)

> [!IMPORTANT]
> **Everything here is a work in progress.** The 3D remake is a playable slice, not the full game. Download it from [Releases](../../releases); see [Download and play](#download-and-play).
>
> **No ROM, BIOS or Let's Go files are included, in the repo or the releases.** Battle sprites, music and Let's Go visuals come only from your own legally obtained copies ([Use your own game files](#use-your-own-game-files)). Please don't ask for game files or share them in issues.

## Table of Contents

- [Features](#features)
- [Download and play](#download-and-play)
- [Controls](#controls)
- [Use your own game files](#use-your-own-game-files)
- [Build from source](#build-from-source)
- [How builds and releases work](#how-builds-and-releases-work)
- [Known limitations](#known-limitations)
- [About the content](#about-the-content)
- [The three projects](#the-three-projects)
- [1. FireRed Remaster](#1-firered-remaster)
- [2. FireRed Native (Rust rewrite)](#2-firered-native-rust-rewrite)
- [3. FireRed Let's Go Remake](#3-firered-lets-go-remake)
- [Status](#status)
- [FAQ](#faq)
- [For developers](#for-developers)
- [Projects referenced and thanks](#projects-referenced-and-thanks)
- [Legal](#legal)

## Features

The game is the 3D remake ([project 3](#3-firered-lets-go-remake)), built on the [Rust rewrite](#2-firered-native-rust-rewrite) of FireRed's game logic.

- **Downloadable Windows build.** GitHub Actions builds the game from the pinned pret/pokefirered decompilation alone (no ROM needed) and publishes tagged versions on the [Releases](../../releases) page.
- **Controller support.** Xbox and PlayStation pads work through gilrs. Buttons map to what each screen needs: walking, dialogue, Yes/No prompts, starter pick, settings and battle. The right stick moves the camera.
- **On-screen controller prompts.** Every prompt that names a key shows the matching controller button while you play on a controller, and switches back as soon as you touch the keyboard or mouse. The settings screen becomes a list you move through with the D-pad.
- **Keyboard and controller together.** A key held on one is never released by the other, and held buttons survive the window losing focus. Holding a button while the screen changes, for example into a battle, never triggers the next screen's action.
- **Fullscreen and 1080p.** Borderless fullscreen with F11, Alt+Enter or the Settings screen, remembered between runs. The 3D scene renders at 1080p or higher: at your screen's own resolution in fullscreen (up to 4K, ultrawide included), and at 1080p in a window, which at 100% Windows display scaling is shown scaled down for smoother edges. On-screen text scales with the window.
- **USA Rev 1 ROM support.** The importers accept USA v1.0 or Rev 1 ROMs and read the matching symbol table: `all_symbols.tsv` for v1.0, `all_symbols_rev1.tsv` for Rev 1.
- **Let's Go import in one step.** `tools/letsgo/import_all.py` runs the five Let's Go importers in the right order. A model list next to the exe (`assets/models/slice-models.json`) overrides the built-in one, so imported models work with release builds.
- **Let's Go field shader.** The original `letsgo_field.wgsl` shader was never published, so without it every Let's Go mesh rendered invisible. A stand-in ships under `rust-prototype/shaders/`.
- **Fixes.**
  - No crash when Let's Go models are missing; NPCs fall back to simple shapes.
  - `fetch-reference.ps1` checks out every map the importers read.
  - Music offsets are looked up by symbol instead of being hard-coded.
- **Tests.**
  - `--pad-smoke` drives a virtual controller through the game.
  - Controller mapping, prompt and display (render size, fullscreen) unit tests run in `build.ps1` alongside the existing checks.

## Download and play

1. Open [Releases](../../releases) and download **FireRed-Reforged-3D-windows-x64.zip** from the latest release.
2. Unzip it anywhere, open the **`FireRed-Reforged-3D`** folder and double-click **`FireRed Native 3D Prototype.exe`**.
3. The exe is not code-signed, so Windows SmartScreen may ask you to confirm: choose **More info**, then **Run anyway**.
4. The game opens in a 1280×720 window. Press **F11** (or Alt+Enter) for borderless fullscreen; it is remembered next time.

You need 64-bit Windows 10 or 11 and a graphics card with DirectX 12 or Vulkan. Settings are saved in `config.ini` in that folder. Your save goes in `native-state.json` when **Native save/load** is on in Settings.

On its own, the download gives you the FireRed maps with simple 3D characters. Add your own game files (below) for battle sprites, music and the Let's Go look.

## Controls

| Action | Keyboard / mouse | Controller |
| --- | --- | --- |
| Move | WASD or arrow keys | Left stick or D-pad |
| Interact / continue | Space or Enter | A |
| Run | Hold Shift | Hold B |
| Camera | Mouse (click to capture, Esc to release), Q / E | Right stick, LB / RB |
| Settings | Tab or F1 | Menu (Start) |
| Fullscreen on / off | F11 or Alt+Enter (or F in Settings) | In Settings, select **Fullscreen** and press A |
| Rival battle | B | Y |
| Choose a starter | 1 / 2 / 3 | X / Y / B |
| Yes / No | 1 / 2 | A / B |
| Battle moves | 1–4 | A / B / X / Y |
| Poké Ball / Run | C / 5 | LB / RB |
| Leave a battle | Esc | View (Back), or A once it is over |
| In Settings | Number and letter keys toggle rows | D-pad to select, A to toggle, B or Menu to close |

## Use your own game files

The release never includes game files. These optional imports run from a clone of this repository and use only files you supply. Copy what they produce into the **`assets`** folder next to the exe.

**One-time setup:**

- Install [Git](https://git-scm.com/) and [Python](https://www.python.org/) 3.10 or newer.
- Install [MSYS2](https://www.msys2.org/) at `C:\msys64`, then run this in the MSYS2 shell:

  ```
  pacman -S mingw-w64-x86_64-gcc mingw-w64-x86_64-binutils
  ```
- Clone the repository and open a PowerShell in `rust-prototype`:

  ```powershell
  git clone https://github.com/navyas321/firered-reforged-3d
  cd firered-reforged-3d\rust-prototype
  python -m pip install pillow
  ```

**Battle sprites and music from your FireRed ROM** (USA v1.0 or Rev 1):

```powershell
New-Item -ItemType Directory -Force ..\FireRedLeafGreenRecomp\variants\firered\roms
Copy-Item "C:\path\to\your\FireRed.gba" ..\FireRedLeafGreenRecomp\variants\firered\roms\firered_usa.gba
python tools\import_battle_art.py
.\tools\fetch-music-reference.ps1
python tools\import_music.py
```

Then copy `rust-prototype\assets\battle` and `rust-prototype\assets\music` into the game's `assets` folder. In the game, open Settings and turn **Music** on (Tab then 7, or select it with the D-pad and press A). The ROM file stays on your PC: it is listed in `.gitignore` and never shipped.

**Let's Go models, scenery and battle arenas from your own Let's Go RomFS:**

The RomFS root is the folder that contains `bin\archive`. Extract it from your own copy of *Pokémon: Let's Go, Pikachu!* or *Let's Go, Eevee!*, with its latest update applied.

```powershell
python -m pip install numpy lz4 texture2ddecoder pillow
python tools\letsgo\import_all.py "D:\path\to\your\LetsGo\romfs"
```

Then copy `rust-prototype\assets\letsgo` and `rust-prototype\assets\models` into the game's `assets` folder. The game picks up the imported models and scenery on its next start; switch them on or off with Settings **L** (scenery) and **V** (player model).

## Build from source

Prerequisites: the one-time setup above.

```powershell
cd rust-prototype
.\tools\setup.ps1             # Rust GNU toolchain, installed into tools\
.\tools\fetch-reference.ps1   # pinned pret/pokefirered decompilation
foreach ($s in 'world','art','actors','field','core','encounters','battle') { python "tools\import_$s.py" }
python tools\check_battle_source.py
.\tools\build.ps1 -Release -CI
.\run.bat
```

- **What `build.ps1` does:** it runs the core check, the library tests and the controller and display unit tests, builds the exe, and packages everything into `rust-prototype\output\`.
- **The `-CI` switch:** skips the in-game checks, which open a window and need the ROM-only sprites and music.
- **With your ROM files imported:** drop `-CI` (or use `.\build.bat`) to also run the packaged data check, the field, scene and controller smoke tests.

The importers use a ROM only when one is present. With `firered_usa.gba` in place they cross-check every map, tile and palette against it; without it they build from the decompilation alone.

## How builds and releases work

[`.github/workflows/build.yml`](.github/workflows/build.yml) runs on Windows:

1. Install MSYS2 GCC, Python and the Rust GNU toolchain.
2. Fetch the pinned decompilation and generate the game data.
3. Run `build.ps1 -Release -CI`.
4. Zip `rust-prototype\output` together with a `README.txt`.

| Trigger | Result |
| --- | --- |
| Push or pull request to `main`, or a manual run (Actions tab, **Run workflow**) | The zip is attached to the run as an artifact |
| Push a tag that starts with `v` | The same build is published as a GitHub release |

To cut a release, tag the commit with the next version number (replace `vX.Y.Z`, for example `v1.4.0`) and push the tag:

```powershell
git tag vX.Y.Z
git push origin vX.Y.Z
```

## Known limitations

- **Partial slice:** the 3D remake is still a partial port. See [project 3](#3-firered-lets-go-remake) and `rust-prototype/README.md` for what is ported.
- **Audio:** music is limited to the Pallet Town and Route 1 themes, with no sound effects and no battle audio.
- **Shader:** the stand-in Let's Go shader uses standard lighting and the importer's baked colours. It has no toon ramps, water scrolling or fire effect, so Charmander's tail flame shows as a white shape.
- **Not built by CI:** the C++ Remaster and the Android port. The Remaster needs a USA v1.0 ROM and a GBA BIOS.
- **Unsigned exe:** see the SmartScreen note above.

## About the content

The repository and releases contain no ROM, BIOS or Let's Go files. Release builds include map, script and table data generated from the public [pret/pokefirered](https://github.com/pret/pokefirered) decompilation, and tile textures decoded from its graphics. Battle sprites, music and Let's Go assets only ever come from files you supply. There is no top-level licence file; the sub-projects keep their own licences (see [Legal](#legal)).

---

## The three projects

| | What it is | Runs the original code? |
|---|---|---|
| **[FireRed Remaster](#1-firered-remaster)** | The original GBA game, statically recompiled into a native Windows program, with optional PC features on top | Yes, recompiled to C++ |
| **[FireRed Native](#2-firered-native-rust-rewrite)** | FireRed's game logic rewritten in Rust as a standalone, renderer-free library, ported from the decomp | No, rewritten from scratch |
| **[FireRed Let's Go Remake](#3-firered-lets-go-remake)** | A 3D game built on the FireRed Native library, using Pokémon: Let's Go models, maps and animations | No, uses the Rust library |

---

## 1. FireRed Remaster

### Overview

The Remaster *is* Pokémon FireRed (USA), but running as a native PC program instead of in an emulator. The game's ARM/Thumb code is translated into C++ ahead of time using [gbarecomp](https://github.com/mstan/gbarecomp), so every rule, script and bug behaves exactly like the cartridge. Everything new sits on top as presentation, and **every extra can be switched on or off in-game**. With everything off, it's simply FireRed in widescreen.

### Screenshots: the game with every extra switched off

| | |
|---|---|
| ![Pallet Town](docs/screenshots/remaster-pallet.jpg) | ![Viridian City](docs/screenshots/remaster-viridian.jpg) |
| Pallet Town in native 16:9 widescreen | Viridian City |
| ![Route 1](docs/screenshots/remaster-route1.jpg) | ![Route 1 north](docs/screenshots/remaster-route1-north.jpg) |
| Route 1's tall grass | Route 1, further north |

### Settings and UI rundown

All settings live inside the game's own menus and are saved to `config.ini` automatically. There are three ways in:

- **In game:** press **Esc**, or open the Start menu → **OPTION**, then switch to the second page (Game / System tabs).
- **Title screen:** the title menu has its own **OPTION** entry.
- **First launch:** a one-time setup screen lets you pick the main options before you start.

Navigation: **L / R** switches category, **B or right-click** goes back one level, **Esc** (or the controller's Guide button) returns straight to the game. The mouse can hover and click every row.

#### System

| Setting | Options | What it does |
|---|---|---|
| Display Mode | Window / Borderless / Fullscreen | How the game window is shown |
| Widescreen | On / Off | 16:9 view that shows extra map columns; off gives the original 3:2 |
| Window Size | Scale | Window size in windowed mode |
| Smoothing | On / Off | Pixel filtering when scaling |
| Interface | Submenu | Classic or modern UI for each part of the game (see below) |
| Volume | 0–100 | Master volume |
| Auto Run | On / Off | Run without holding the run button |
| Mouse Control | On / Off | Hover and click menus, scroll lists with the wheel |
| Extras | Submenu | Fast forward, Rare Candy, 3D view (see below) |
| Controls | Submenu | Keyboard and controller bindings (see below) |
| Quit Game | Press twice | Closes the game |

#### Interface: Classic or Modern for each part

Each part of the UI can be switched on its own between **Classic** (the original GBA look) and **Modern** (a sharp HD redraw at full resolution):

| Setting | Covers | `config.ini` key |
|---|---|---|
| Battles | Battle HUD, HP bars, move and command menus | `hd_battle` |
| Dialogue Boxes | Text boxes for NPCs, signs and story | `hd_dialogue` |
| Field Menus | Start menu and other in-field menus | `hd_text` |
| Title Menu | Title screen menu (Continue, New Game, Option) | `hd_title` |
| Pokédex | Pokédex list and entry pages | `hd_dex` |
| Menus & Screens | Full-screen menus and screens | `hd_screens` |
| Text Style | Classic pixel font or modern font | `modern_text` |

#### Extras

| Setting | Options | `config.ini` key |
|---|---|---|
| Fast Forward Speed | 2×, 3×, 4×, 5×, 6×, 8×, 10× (music mutes while active) | `ff_speed` |
| Fast Forward Key | Any key you press | `ff_key` |
| Key Mode | Hold / Toggle | `ff_toggle` |
| Infinite Rare Candy | On / Off: the Bag always keeps 99 Rare Candies | `rare_candy` |
| 3D View (test) | On / Off: also toggled any time with **F3** | `diorama` |

#### Controls

| Setting | Options |
|---|---|
| Controller Buttons | Xbox or Nintendo A/B layout |
| Left Stick Moves | On / Off |
| Confirm, Back, Menu, Use Item, Up, Down, Left, Right, L, R | Rebind each to any key |
| Restore Default Keys | Back to the default WASD + arrow keys layout |

#### Experimental 3D view

The **3D View** extra (or **F3**) uses a multithreaded software renderer to turn the 2D map into a tilted 3D diorama. The game underneath is unchanged:

| | |
|---|---|
| ![3D Route 1](docs/screenshots/remaster-3d-route1.jpg) | ![3D Route 1 gate](docs/screenshots/remaster-3d-route1-gate.jpg) |
| ![3D Pallet Town](docs/screenshots/remaster-3d-pallet.jpg) | ![3D Viridian City](docs/screenshots/remaster-3d-viridian.jpg) |

---

## 2. FireRed Native (Rust rewrite)

### Overview

FireRed Native is FireRed's **game logic rewritten in Rust**, ported by hand from the [pret/pokefirered](https://github.com/pret/pokefirered) decompilation (pinned to revision `037335f4`), with its data imported from the decomp and checked against the original ROM.

The core is a **plain Rust library with no renderer, emulator or GBA runtime**: just the rules of the game as ordinary Rust types and functions. That makes it usable on its own: for a different engine, a fan game, a battle simulator, a bot, a randomiser or tooling. The Let's Go Remake is one front-end built on top of it.

Where behaviour comes from a specific function in the decomp, the Rust code names it (for example `CalculateBaseDamage`, `CreateMon`, `TryStandardWildEncounter`, `ScrCmd_*`), so you can check the port against the original C.

### How much has been ported

**Status: 🚧 work in progress.** Library code so far is about **7,800 lines of Rust** with **73 automated tests**.

| System | Ported from (pokefirered) | Progress |
|---|---|---|
| **Maps and movement:** collision, elevation, ledges, doors, warps, map connections, walk/run timing | `field_player_avatar.c`, `event_object_movement.c`, `field_control_avatar.c` | ✅ Done. **180 maps** imported (103,723 cells, 554 NPCs) |
| **Pokémon data:** species, moves, items, natures, growth rates | `src/data/` | ✅ All imported: **411 species, 356 moves, 375 items** |
| **Pokémon creation and stats:** CreateMon, personality/IVs/nature, stat formula, EXP and levels, starting movesets, PP | `pokemon.c` | ✅ Done |
| **Party, PC and Bag:** give Pokémon, 14 PC boxes × 30, bag pockets, money | `pokemon_storage_system.c`, `item.c` | ✅ Done |
| **Pokédex:** seen/caught flags, Kanto/National counts | `pokedex.c` | ✅ Done |
| **Field script VM:** runs FireRed's original event scripts (flags, vars, text, items, trainers, movement) | `script.c`, `scrcmd.c` | 🔨 **~109 of 213 script commands (~51%)**. All 9,731 script labels and 4,580 text entries imported |
| **Wild encounters:** encounter rate, cooldown, slot and level rolls, Repel, flutes, ability modifiers, nature/personality generation | `wild_encounter.c` | ✅ Land and cave encounters done (124 encounter tables imported). ⏳ Surfing, fishing and Rock Smash not yet |
| **Battle engine:** damage formula, physical/special split, full type chart, STAB, stat stages, accuracy/evasion, critical hits, turn order | `battle_util.c`, `battle_script_commands.c` | 🔨 Core maths done |
| **Move effects** | `battle_script_commands.c`, `data/battle_scripts_1.s` | 🔨 **24 of 214 effects (~11%)**: poison, burn, paralysis, sleep, freeze, confusion, stat changes, drain, healing and more |
| **Status conditions:** poison/toxic, burn, paralysis, sleep, freeze; field poison steps | `battle_util.c`, `field_poison.c` | ✅ Done (except a few ability interactions) |
| **Catching and fleeing:** catch formula, ball bonuses, shake checks, run odds | `battle_script_commands.c`, `battle_main.c` | ✅ Done (Safari Ball pending) |
| **Trainer AI** | `battle_ai_script_commands.c` | 🔨 Early-game commands only |
| **Whiteout, respawn, money loss** | `overworld.c` | ✅ Done |
| **Random number generator:** global RNG stream, persisted like the original | `random.c` | ✅ Done |
| **Saves** | `save.c` | ✅ Native save format (not compatible with GBA `.sav` files) |
| **Not started yet** | | ⏳ Evolution, HM field moves (Surf, Cut, etc.), Safari Zone, most items, double battles, later-game systems |

### Using it as a library

The crate is `firered-native-prototype` in [`rust-prototype/`](rust-prototype). Turn off the default `renderer` feature to get only the game logic, without Bevy:

```toml
[dependencies]
firered-native-prototype = { path = "rust-prototype", default-features = false }
```

```rust
use firered_native_prototype::{Game, Input, World, NORTH};

let world = World::load(std::path::Path::new("data/world.json"))?; // generated, see below
let mut game = Game::new(&world, "pallet");
game.tick(&world, Input { direction: Some(NORTH), run: false, interact: false });
println!("{} {:?}", game.map, game.position);
```

Modules: `lib` (world, collision, movement), `core` (Pokémon, party, storage, bag, Pokédex), `field` (script VM), `encounter` (wild encounters), `battle` (battle engine and AI), `actors` (NPCs and scenes). Game data (`data/*.json`) isn't included. Generate it with `rust-prototype/tools/import_*.py` before building, because the tables are compiled into the library.

---

## 3. FireRed Let's Go Remake

### Overview

The Let's Go Remake is FireRed Native with its visuals replaced by models, maps and animations from **Pokémon: Let's Go, Pikachu! / Eevee!**, converted from your own copy of the game with the importer in this repo. Underneath, it's still FireRed: same maps, same NPCs, same encounters, same battle maths.

### Screenshots

| | |
|---|---|
| ![Pallet Town](docs/screenshots/letsgo-pallet-town.jpg) | ![Route 1](docs/screenshots/letsgo-route1.jpg) |
| Pallet Town with Let's Go scenery, FireRed's NPCs and collision | Route 1, seamless from Pallet Town |
| ![Battle](docs/screenshots/letsgo-battle.jpg) | ![Settings](docs/screenshots/letsgo-settings.jpg) |
| Wild battle with Let's Go Pokémon models and animations | Let's Go layers, effects and models can each be toggled |

### Features

- **Let's Go scenery.** Pallet Town and Route 1 are built from Let's Go's own field models, fitted onto FireRed's map layout and terrain heights.
- **Let's Go characters.** Red, NPCs and Pokémon use Let's Go models with their real skeletons and animations (idle, walk, run, attack, hurt, faint).
- **Seamless world.** No loading zones between connected outdoor areas.
- **Modern rendering.** HDR, bloom, shadows, anti-aliasing and wind sway (switchable).
- **Importer.** A pure-Python converter for Let's Go's GFPAK / GFBMDL / GFBANM / BNTX formats to glTF; no other tools are needed.

---

## Status

**Everything is a work in progress.**

| Project | Status |
|---|---|
| FireRed Remaster | 🚧 Work in progress |
| FireRed Native (Rust) | 🚧 Work in progress |
| FireRed Let's Go Remake | 🚧 Work in progress |

There are no releases or downloads yet. Development notes are kept in [`docs/STATE.md`](docs/STATE.md).

## FAQ

#### Can I download and play this?
Not yet. Everything is still a work in progress and there are no releases. You're welcome to look through the code and watch progress.

#### Will there be downloads in the future?
Maybe. If there are, they'll contain only this project's own code. You'd need to supply your own legally obtained copy of the game.

#### Is this an emulator?
No. The Remaster turns the game's machine code into native C++ ahead of time (static recompilation). FireRed Native and the Let's Go Remake don't use the original code at all: they're a new Rust program that reimplements FireRed's logic from the decomp.

#### What's the difference between the three?
The Remaster *is* FireRed with PC features added. FireRed Native is a new engine that plays like FireRed. The Let's Go Remake is FireRed Native with Let's Go visuals.

#### Why Let's Go visuals with FireRed gameplay?
Let's Go is a modern 3D remake of the same region. Pairing its look with FireRed's original rules, maps and battles gives the best of both.

#### Will it cover the whole game?
That's the goal. The Remaster runs the full game, though it's still being polished. The Rust versions currently have Pallet Town and Route 1 fully playable, with battles and wild encounters.

#### Which platforms are supported?
Windows only for now.

#### Is this affiliated with Nintendo, Game Freak or The Pokémon Company?
No. It's an unofficial, non-commercial fan project made for fun and learning.

## For developers

<details>
<summary>Repository layout and building</summary>

| Folder | Contents |
|---|---|
| `FireRedLeafGreenRecomp/` | The Remaster. All remaster code is in `src/fr_*`. |
| `rust-prototype/` | FireRed Native and the Let's Go Remake (Rust + Bevy). |
| `rust-prototype/tools/import_*.py` | Rebuild the Rust game data from the decomp and your ROM. |
| `rust-prototype/tools/letsgo/` | The Let's Go importer (GFPAK / GFBMDL / GFBANM / BNTX → glTF). |
| `letsgo-pipeline/` | Earlier research scripts from working out the Let's Go formats. |
| `tools/`, `docs/`, `deps/` | Build scripts, design notes, bundled SDL2 + toml++. |

Building needs your own game files. Generated code, game data and assets are not in the repo.

- **Remaster:** `tools\SETUP.bat` once, then `tools\build.bat` (see [`docs/BUILD.md`](docs/BUILD.md)).
- **Rust:** run `rust-prototype/tools/import_*.py`, then `rust-prototype/tools/letsgo/import_letsgo_*.py` for the Let's Go assets, then `rust-prototype\build.bat`.
- Launcher and box-art images can be copied from [mstan/recomp-ui](https://github.com/mstan/recomp-ui).

</details>

## Projects referenced and thanks

- [pret/pokefirered](https://github.com/pret/pokefirered): the FireRed decompilation everything here is checked against
- [mstan/gbarecomp](https://github.com/mstan/gbarecomp) and [FireRedLeafGreenRecomp](https://github.com/mstan/FireRedLeafGreenRecomp): the static recompiler the Remaster is built on
- [mstan/recomp-ui](https://github.com/mstan/recomp-ui): launcher UI
- [Bevy](https://bevyengine.org/): the Rust game engine
- [SDL2](https://www.libsdl.org/), [toml++](https://github.com/marzer/tomlplusplus), [Dear ImGui](https://github.com/ocornut/imgui)

## Legal

This is an unofficial fan project and is not for sale. Pokémon is © Nintendo / Creatures Inc. / Game Freak / The Pokémon Company. This project is not affiliated with or endorsed by them. No copyrighted game content is included; screenshots are shown for documentation only.

`FireRedLeafGreenRecomp/`, `gbarecomp/` and `recomp-ui/` keep their upstream licence (PolyForm Noncommercial 1.0.0, see their `LICENSE` files). `deps/` keep their own licences.

FireRed Reforged 3D's GitHub Actions build, controller support, fullscreen and render-resolution options, Rev 1 support, Let's Go import helper and stand-in field shader are offered under the same non-commercial terms as the code they build on. The releases contain no ROM, BIOS or Let's Go files; they include data and tile textures generated from the public pret/pokefirered decompilation (see [About the content](#about-the-content)).
