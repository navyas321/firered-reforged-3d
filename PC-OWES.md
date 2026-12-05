# What the PC still owes for the move overhaul (O1 to O5 on work/moves-o1-0260)

None of the Rust on this branch from O2 on has ever been compiled. Nothing below has been run. Work from the top down; stop at the first
failure and fix it before going on. All paths are under `rust-prototype` unless they start with `installer`. Proof pictures stay on the dev PC
(MO-38): never commit them, never run these on a build host, never read the owner's own install.

## 1. cargo build
- `cargo build --release` for the game, and for `installer` (recipes.json changed: `letsgo_effects` is recipe 2).
- Expect first-compile errors in: `src/answers.rs`, `src/big_moments.rs`, `src/letsgo_dress.rs` (new); `src/battle_director.rs` (`Beat::MoveLook`
  `size`, `Shot::swing`, `BigRun::cut`, Mega marks and hold, `Player::answer` and `size`); `src/battle_stage.rs` (camera swing, marks);
  `src/models.rs` (answer pose on the models); `src/move_look.rs` (marks, `models_on_look`, `body_offsets_sized`, burst scale, `LookScenes`);
  `src/move_kit.rs` (`lg:` pictures in material keys); `src/presentation.rs` (`Gust`, `sway`); `src/main.rs`, `src/option_screen.rs`,
  `src/gamepad.rs` (BATTLE SCENES row); `src/looks_smoke.rs` (`--battle-looks-scenes`); `src/dense_smoke.rs` (`--dense-emitters`).
- The ground marks' flat ring may face the wrong way (the rotation is a guess): look at it in step 6.

## 2. cargo test
- `cargo test --release` (all). New or changed tests: `answers` (7), `big_moments` (several, incl. gust), `letsgo_dress` (7), `move_looks`
  (answers and pairs for all 536), `move_look` (wiring test now over all 536; body offsets), `presentation` (the gust).
- Python (already green on the dev tools): `python -I tools/test_move_o1.py`, `python -I tools/test_gen_move_looks.py`,
  `python -I tools/letsgo/test_lg_effects.py`. Regenerate with `python -I tools/gen_move_looks.py` and check `git status` shows no change.

## 3. The hidden runs (one real run of the game each)
1. `--battle-looks-smoke`: every one of the 536 moves plays; no look builds anything (materials made during looks must be 0); no look over 6 s;
   the no-twins, budget (MO-29 to MO-32) and same-state (MO-25) checks. Read the worst twenty frame times.
2. MO-29: a look adds at most 2 ms at the 95th percentile and never over 8 ms; between looks within 1 ms of the field (MO-30). Marks: at most 6.
3. Dense particles (MO-35): `python tools/move_dense_measure.py <exe> <out>` (counts 4, 8, 16, 24, 32). It prints the default it allows; setting
   `DENSE_DEFAULT` from it is a later change.

## 4. The proof sheets (dev PC, Pillow needed)
1. O1: `python tools/move_proof_sheets.py <exe> <out> [--before <today's exe>]`: 18 contact sheets and weak-to-strong.
2. O2: `python tools/move_big_strips.py <exe> <out>`: each big move, 12 frames FULL above PLAIN, with its length.
3. O3: `python tools/move_body_sheets.py <exe> <out>`: bodies (12 Pokemon x tail, horn, foot, jaw, wing), one sheet per type of the added moves,
   the six signature strips (own legendary above, SMEARGLE under), the Mega strip.
4. O4: `python tools/move_letsgo_strips.py --firered <exe> --letsgo <exe> <out>`: twenty moves, FireRed alone above, with Let's Go below, and
   the frame-time table. Needs two run folders of the same build: one with no `assets/letsgo_effects`, one with it (step 5).

## 5. The Setup run with Let's Go (the player's own files, on this PC only)
- Run Setup with Let's Go added: group `letsgo_effects` (recipe 2). Then `python tools/letsgo/import_letsgo_effects.py <RomFS> <out> --report`.
- Check: how many move timelines name a camera (the design says 2) and that each part of `effects.json` has `cameras`; pictures and models
  were made (`pictures_not_made`, `models_not_made`, `timelines_not_read` are listed, not hidden); no incomplete model is drawn.
- Check in the game: Let's Go pictures show on the emitters, the timeline's order reads right, effect models stand where the timeline puts
  them, camera cuts happen, nothing is built while a look plays. With FireRed alone (no `assets/letsgo_effects`) every look plays whole.

## 6. The looks to judge by eye
- The three-shot camera, the hold at the hit (4, 6 crit/KO, 10 ending plus 0.3 s half speed), the ground marks (their facing, size, 8 s fade).
- BATTLE SCENES FULL, PLAIN, OFF: FULL by default under Modern, PLAIN under the FireRed original; PLAIN floor 0.25 s.
- The seven answers (pushed, lifted, spun, pressed, shaken, stiff, pulled) and the three damage sizes (burst and answer).
- The striking part's clips (tail, horn, foot, jaw, wing) where a model has one; the legendary-only face shot of the six signature moves
  (AEROBLAST LUGIA, SACRED FIRE HO-OH, DOOM DESIRE JIRACHI, PSYCHO BOOST DEOXYS, LUSTER PURGE LATIOS, MIST BALL LATIAS).
- The Mega scene: quarter-circle camera, light and ring of wind on the ground, the 0.3 s still as the sphere breaks.
- Let's Go models are drawn static (their animation clip is not played); pictures are single images (no sheets).
- BS-7 on a battle in the world: grass bends away from a big hit and trees sway for about 1.6 s, then everything is as before; nothing under
  the strip the player walks on changes.
