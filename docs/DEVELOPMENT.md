# Developing FireRed Reforged 3D

The player-facing guide is the [README](../README.md). This page covers building, testing and
releasing. Background on the three projects in this repository is in [PROJECTS.md](PROJECTS.md).

## Layout

| Folder | What it is |
|---|---|
| `rust-prototype/` | The game: Rust + Bevy 0.17 (`src/`), data importers (`tools/import_*.py`), Let's Go importers (`tools/letsgo/`) |
| `installer/` | The setup program (Rust + egui) and the script that packs the game into it |
| `FireRedLeafGreenRecomp/` | The C++ Remaster; its `variants/firered/symbols/*.tsv` symbol tables are used by the importers |
| `.github/workflows/build.yml` | CI: builds the game and the setup, tests them, publishes releases |
| `.github/workflows/game-exe.yml` | CI: a pull request's release game exe (the `game-exe` artifact), built only while it carries the label `game-exe` |

## Build the game from source

Needs Windows, [Git](https://git-scm.com/), [Python](https://www.python.org/) 3.10+ with `pillow`, and
[MSYS2](https://www.msys2.org/) at `C:\msys64` with `pacman -S mingw-w64-x86_64-gcc mingw-w64-x86_64-binutils`.

```powershell
cd rust-prototype
.\tools\setup.ps1             # Rust GNU toolchain, installed into tools\
.\tools\fetch-reference.ps1   # pinned pret/pokefirered decompilation
.\tools\fetch-modern.ps1      # Pokemon Showdown's base data at its pinned commit (Modern's numbers)
foreach ($s in 'world','art','actors','field','core','encounters','battle','intro','shops') { python "tools\import_$s.py" }
python -I tools\import_modern.py   # data\modern.json: the game is built with it (the split's categories)
python tools\check_battle_source.py
.\tools\build.ps1 -Release    # add -CI to skip the in-game checks (no ROM files / no GPU)
.\run.bat
```

`build.ps1` runs the core check, the library tests and the binary unit tests (controller mapping and
prompts, display), builds the exe and packages it into `rust-prototype\output\`. Without `-CI` it also
runs the packaged data check and the field, scene and controller smoke tests, which need your own
ROM-derived battle sprites, music and sounds.

The importers use a ROM only when one is present
(`FireRedLeafGreenRecomp\variants\firered\roms\firered_usa.gba`, USA v1.0 or Rev 1). With it they
cross-check maps, tiles and palettes; without it they build from the decompilation alone.

## Import your own game files by hand

The setup program does this for players. By hand, from `rust-prototype`:

```powershell
# Battle sprites and music from your FireRed ROM (copied to the path above)
python tools\import_battle_art.py
.\tools\fetch-music-reference.ps1
python tools\import_music.py
python tools\import_sound.py   # FireRed's sound effects, fanfares and 388 cries (assets\music\sound)

# Let's Go models, scenery and battle arenas from an extracted Let's Go RomFS (the folder holding bin\archive)
python -m pip install numpy lz4 texture2ddecoder pillow
python tools\letsgo\import_all.py "D:\path\to\romfs"
```

Copy `assets\battle`, `assets\music`, `assets\letsgo` and `assets\models` into the `assets` folder next
to the game exe.

## The setup program

`installer/` is one exe with the game and the import tools appended to it
(`installer/src/payload.rs` has the format). It installs per user (no admin rights), recognises the
player's files (`src/files.rs`), runs the imports with a bundled, hash-pinned Python 3.12 and
hactool 1.4.0 (`src/install.rs`), and adds shortcuts and an Add/Remove Programs entry (`src/system.rs`).

```powershell
cd installer
cargo test --release
cargo build --release
python make_payload.py        # after build.ps1: writes dist\FireRed-Reforged-3D-Setup.exe
```

Use the same toolchain environment as the game (`RUSTUP_HOME`/`CARGO_HOME` under
`rust-prototype\tools`, `C:\msys64\mingw64\bin` on `PATH`). `make_payload.py` downloads only pinned
files (checked by SHA-256) and never packs the player-only asset folders (`battle`, `music`, `letsgo`,
`models`).

Command line, for tests and for Windows' Add/Remove Programs:

```
Setup.exe --unattended --dir <folder> [--rom <gba>] [--letsgo <nsp> --keys <prod.keys> [--update <nsp>]]
          [--no-shortcuts] [--no-register | --register-as <name>] [--fullscreen] --result <json>
Setup.exe --unattended --uninstall --dir <folder> [--keep-save] --result <json>
Setup.exe --uninstall          # opens on the remove page
```

A test or proof run of Setup never writes the player's Add/Remove Programs entry: it passes `--register-as <name>` (with `--unattended`),
which registers, reads and removes the entry HKCU\Software\FR3DSetupTest-<name> through the same code the player's run uses, or `--no-register`
(no entry). The player's key is read by no other name.

### Setup speed

The one timed first install on record is the published v0.19.4 Setup on 12-10 (a first install, from Setup's own log; PC job `20261210-035823-4487-install-copy-0194`, one install running alone). It finished: Setup ran 5558 s, 92.6 minutes. FireRed part 94 s (1.6 minutes); copying the game's program out of the files 84 s; Let's Go unpacking 238 s (4.0 minutes); the Let's Go import until 5501 s, in which the rooms stage took 5084 s (84.7 minutes, `== import_letsgo_rooms.py took 5084 s`; the other stages ran beside it and printed no time); copying the result into the game's folder 57 s. The PC was not idle: Windows' System Restore task ran beside the install from 04:32. Setup writes `setup-log.txt` in the install folder with a `[ N s]` mark per step and a `== <script> took N s` line per stage; time a Setup from those lines, not from a stopwatch.

### When an import changes what it makes: add a row

`installer/recipes.json` lists, per group of imported files (scenery, rooms, people, Pokémon, music ...),
the `rows` its import is made by. Setup writes the ids of those rows into the group's note
(`import.json` beside the files) and makes a group again for a player when the table has a row the
note lacks. So when a change to an importer changes what a group's files are, add **one row file**,
and nothing else:

`installer/recipes/<group>/<your row id>.json`:

```json
{"id": "look-route-24-ledges", "areas": ["route24"], "changes": "Route 24's ledges are Let's Go's own cliffs", "gains": "Route 24's ledges as Let's Go's own cliffs", "at": "0.20.0"}
```

then run `python tools/join_recipes.py` and commit the file it writes, `installer/recipes.json`. That is the
table every reader (Setup, the game, the tools) reads, and it is **never edited by hand**: a test fails when
it is not the join of the row files (`python tools/join_recipes.py --check` says the same). Two pull requests
that add rows never conflict in the row files (different names). The rule at a merge: on a conflict in
`installer/recipes.json` take the line's side, make your row a file, run `tools/join_recipes.py`.

- `id` is the id of your board piece, and the file is `<id>.json`. It is unique, so two branches never pick the
  same one and the order they merge in does not matter. Never a number.
- `at` is the version the row is made for (`"0.20.0"`). Setup lists a group's rows oldest first: the rows that
  existed when the table was split (their `at` is a place number, 0, 1, 2 ...) first, then the rows with a
  version, by version, then by id. Never type a number.
- `areas` is what the change touches: map ids, or `kit`, `battle`, `spawns`; `"all"` when it touches
  everything, and always for a group that is not the field's.
- `changes` says what the row adds; `gains` ends Setup's sentence "Choose your files again to get ...".
- A row is never edited, renumbered or removed. A later change to the same area is a new row.
- A group's own fields (`folder`, `stages`, `takes` ...) are `installer/recipes/<group>/_group.json`; the groups'
  order and the table's comment are `installer/recipes/_order.json`.
- Do not raise `recipe`, and do not type a recipe number anywhere else. The number is frozen at the
  last one typed by hand and stays only so older versions can read the notes; the rows with `was` are
  those old numbers (a note that says recipe R holds every row with `was` up to R).

`installer/src/notes.rs` (Setup), `rust-prototype/src/imports.rs` (the game's one line) and
`tools/letsgo/scenery_kinds.py` (`older_import`, for the tools that read an import) all read the rows;
`test_scenery_kinds.py` and the installer's tests hold that every id is unique and every `areas` entry
names a map that exists.

## Testing

Work for a release goes to one working branch (`next/<version>`) as small commits. Two local gates:

| Gate | When | What it runs |
|---|---|---|
| Quick: `tools\quick.ps1` | Before every commit (about two minutes) | The wording and licence checks; if game code or data changed, the core check, the library tests, all of the game's unit tests and the development build; then only the smokes that the changed files need (`tools\smoke-map.json`; a file with no row there runs every smoke), several at a time. Results go to `runs-quick/<build>` and never count for the full gate |
| Full: `tools\smokes.ps1` | Before a milestone pull request and before a release | Every smoke, three at a time, on a build of the exact commit (the release build for a release); `runs/<build>/smokes-summary.json` keeps one row per run |

`tools\quick.ps1 -List` shows what the gate would run without running it. A build with uncommitted
changes is stamped `<commit>-dirty-<hash>`; the smoke runner accepts such a build only with `-Quick`.
The stamp is the game's own: `build.rs` puts it into the exe, and the runners read it out of the exe file
(`tools\exe-stamp.ps1`, no process started), name the run folder by it and write it into each result as `build_stamp`.
No script works a stamp out of a worktree or takes one as an argument.

Every change is checked at four levels before it reaches main (the PR template asks for them):

| Check | How |
|---|---|
| Build | `build.ps1 -Release`, `cargo test --release` and `cargo build --release` in `installer/` |
| Smoke | `tools\smokes.ps1` runs every in-game smoke test (below); `installer\test-setup.ps1 -Setup dist\FireRed-Reforged-3D-Setup.exe [-Rom <gba>] [-LetsGo <nsp> -Update <nsp> -Keys <prod.keys>]` installs, checks and uninstalls |
| Regression | Capture the same scenes before and after (`--capture <png>` with `--classic`, `--settings`, `--battle`, `--interior`, `--route`, `--fullscreen`, `--no-hud`) and compare; captures must not log `panicked` |
| Negative | What happens without the precondition: no ROM files, wrong files, a running game, a minimised window |

### README pictures

Taken hidden and silent from a release build's own folder (as `tools/run-smoke.ps1` prepares one), 1280x720:

| Picture | Arguments after `--capture <png> --ignore-controllers` |
|---|---|
| `reforged-wild.jpg`: wild Pokémon around Red | `--map route1 --at 18 11.4 3.0 --roaming --roam-seed 23 --capture-after 39 --no-hud` |
| `reforged-pallet.jpg` | `--no-hud --capture-after 8` |
| `reforged-route1.jpg` | `--route --no-hud --capture-after 8` |
| `reforged-battle.jpg`: the rival battle, Charmander's flame lit | `--battle --capture-after 8` |
| `reforged-learn.jpg` | the battle-flow smoke's `battle-flow-forget-forget.png` |
| `reforged-rules.jpg` | the Team smoke's `option-rules.png` |
| `screen-first.jpg`, `screen-load-game.jpg` ("The screens") | the launcher smoke's `launcher-continue.png` and `launcher-picker.png` |
| `screen-option.jpg` | the Team smoke's `option-controls.png` |
| `screen-start-menu.jpg`, `screen-pokemon.jpg`, `screen-pokedex.jpg` | the Team smoke run with `-Arguments '--team-smoke','--pad-prompts'` (controller prompts): `team-menu.png`, `team-actions.png`, `pokedex.png` |

`--roaming` keeps the wild Pokémon walking in a capture run (test runs otherwise switch them off) and gives
Red his starter, since they only come out for a player with a team. `--capture-after <seconds>` takes the
picture after that much real time instead of on frame 160. Take scenery pictures with `--capture-after 8`: right after a start the leaf materials are not all ready on frame 160.

Rules that hold for every change:

- **Independent review only at milestones, right before a release.** Someone other than the author
  audits everything since the last release against what was asked, and its findings are fixed before
  the tag. Individual commits and fixes between releases are not sent for review.
- **A green CI run is not the test.** CI builds, unit-tests and smoke-tests the setup on a runner
  without a GPU or game files; in-game behaviour is verified on a real PC with real files.
- **Never ship a red check.** If a smoke test or capture fails, fix it or revert; never commit around it.
- Capture runs exit 0 even when a system panics, so always check their stderr for `panicked`.

### Smoke tests and where they run

Each smoke test runs through `tools/run-smoke.ps1`, which runs it from this build's own folder
(`rust-prototype/runs/<build>`) and counts its result only if this run of this build wrote it: no
result, an old one, another build's or a crash all fail. Every smoke but the controller smoke runs with
`--ignore-controllers`, so a controller on the PC cannot change a result.

| Where | What runs |
|---|---|
| CI (no GPU, no game files) | Unit tests, the core check, the battle reference vectors, Setup's own tests and `test-setup.ps1`, the wording check, and `tools/test-run-smoke.ps1` (the runner refuses old and foreign results). No in-game smoke test. |
| `build.ps1 -Release` on a PC | `--check`, the field, scene and controller smoke tests |
| `tools/quick.ps1` on a PC | The smokes the changed files need, on the development build (`runs-quick/<build>`) |
| `tools/smokes.ps1` on a PC | All of them: `--check`, the replay (`--smoke`, `--diagonal-smoke`, `--free-smoke`), field, scene, battle, controller, grass, roam, battle flow (in three parts, `--battle-flow-cases`; together they must play every case once), Team, services and shop smoke tests |

`tools/smokes.ps1` runs before every milestone pull request; its summary goes in the pull request.
Before a release, the release's author runs it on the release build of the release commit and sends its
run folder (`rust-prototype/runs/<build>`) with the request for the release review.

## Builds and releases

[`build.yml`](../.github/workflows/build.yml) runs on every push and pull request to `main` (docs-only
changes skip it): it builds the game and the setup, runs the setup's unattended install/check/uninstall
test and uploads `FireRed-Reforged-3D-Setup.exe` as a workflow artifact.

Releases are standard tags, and each one is a large wave: a minor release (0.2.0 → 0.3.0) collects
many finished backlog items around a theme, never a single change. A patch release (0.2.1) is only for
fixes to the last release. Versions stay below 1.0 until the project is called stable. `VERSION` holds
the version being released; the tag must match it or the build fails.

```powershell
git tag vX.Y.Z      # same as VERSION
git push origin vX.Y.Z
```

The tag build publishes a GitHub release with only the setup exe and the notes from
[`.github/release/NOTES.md`](../.github/release/NOTES.md). `VERSION` is bumped only in the release
pull request, once the wave's planned items are done and tested (that PR also updates NOTES.md).
Until then work merges with `VERSION` unchanged; CI builds call themselves `<VERSION>-dev.<run>`.

**What counts as a release pull request:** one from a `release/...` branch, or any pull request into
`main` whose `VERSION` has no published tag yet. Either way CI compiles the game's and Setup's own code
fresh and takes Bevy and the other crates from the build cache that the last push to `main` saved, gives it
the release's own version, and runs the update test. Only pushes to `main` and to the working line save a
build cache; a pull request (and a run started by hand) only reads one, and the run's summary says so when none was read (the build then
takes about twenty minutes longer). `keep-cache.yml` reads `main`'s entry every third day so that GitHub
keeps it between releases. The reviewer names the run whose update-test step passed: the same
commit in two pull requests carries the first one's green check.

**The update test runs in CI, not on the development PC.** On every release pull request and tag
build, CI downloads the last published release, lets that version's own game write a save, updates
over it with the file just built, and fails unless the save and settings come through byte-identical
and read the same in the new game (`installer\test-update.ps1`). Nobody has to fetch a file or
approve a download for a release. To carry a real save through as well, run the same script locally:
`installer\test-update.ps1 -Previous <last release's setup> -Setup <new setup> -Save <native-state.json> -Config <config.ini>`.

**Every release pull request also brings the README up to date.** Read it from the first line to the
last, every section, and change whatever this release adds, changes or removes: what is new moves from
"What's coming" into "What makes it special", and controls, questions, pictures and captions that the
release changed are redone. The pull request's text lists each section with what changed, or "read,
nothing to change". A release is not tagged without that list.

## Contributing

- One feature or fix per branch and pull request, against `main` of this repository only.
- Commit messages: `type: short description`, then what and why (`feat`, `fix`, `docs`, `chore`,
  `test`, `refactor`).
- Fill in the pull request's test checklist (build, smoke, regression, negative) with what you ran.
- Keep the README a present-tense, non-technical description of what the game is and does; technical
  detail belongs here.

## Writing for players

README, release notes and every line setup or the game shows are read by players, not developers.
CI runs `.github/scripts/check_wording.py` on them.

- Say a fact once, plainly, where the reader needs it. "Setup only reads these files." is enough;
  stacking reassurances ("Nothing is downloaded, your files never leave your PC, no files are
  included") reads as machine-written filler.
- Say what to do, not how easy it is: "Run a newer setup to update", not "Easy to update".
- No sales words (seamless, effortless, out of the box, unleash, journey) and no emoji.
- Name things by what the player sees: "Save my progress", not "Native save/load".
- Release notes list what changed for the player, in the player's words, one line each.

