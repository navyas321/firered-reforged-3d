# PAUSE-CHECKPOINT (judge builder, branch work/judge-ev-pokerus) - untracked, never commit
Paused by coordinator request (owner gaming). Nothing of mine is running. No commit or push yet.

Done (edited, NOT yet compiled except one early lib check that exited 1 after 3 s; log FB\judge-check1.log, not read yet):
- lib: src/judge.rs (words, EV chart geometry, unlocked, AIDE_LINE), src/pokerus.rs (byte rules, infection, spread, new_days, ailment, NURSE_LINE), lib.rs mods
- core.rs: Pokemon/BoxPokemon.pokerus (skip if 0), Rules::modern_extras; game flag 0x0BB JUDGE_FROM_OAKS_AIDE (game-flags.json, own_scenes EXTRA_FLAGS 12, game_flags.rs)
- engine_items::gain_evs(evs, yields, held, pokerus, max_stat) + ev_stat_limit; battle.rs Mon.pokerus; field_screen 2 EV sites
- field.rs: aide text override on Route11 ExplainItemfinder (+flag), nurse line override on message Text_TakeYourPkmnForFewSeconds
- UI: pokemon_screen (Shown.judge/chart/pokerus, prompts, ev_chart, PKRS/CURED), team_screen (Team.judge, A key), ui_tokens/ui_parts (PKRS, chart tokens), start_menu (ailment, day tick), boxes_screen, field_screen after_battle x2

Left to do:
1. Read judge-check1.log; cargo check --release --locked (whole) via FB\judge-run.ps1 (build slot); fix errors.
2. Tests still to write: pokerus.rs Pokemon-based (infection/spread/new_days/save round trip, rng search helper), battle.rs real-path (pokerus 0x21 => evs [0,0,2,0,0,0]), field.rs Route11 aide + nurse (refactor talk_to_aide into talk_to(label,..), answer Multichoice 0).
3. Run touched-module tests only (judge::, pokerus::, engine_items::, game_flags, own_scenes, field::, ui_tokens::, battle first_battle).
4. STATS file (FB\design\STATS-natures-ivs-evs.md): add decision row "FireRed's code decides" correcting ST-12 (FireRed Pokerus never appears; stubs pokemon.c 5606-5688).
5. data/modern-provenance.json gets modified by importers: git checkout -- data/ before commit. reference junction is gitignored.
6. git add by name, commit with trailer, push work/judge-ev-pokerus, no PR.
Notes for report: day clock = 1 hour play seconds (TD-2, no day/night clock on this line); EV 252 cap in gain only (vitamins ST-5 and ST-4 at-once not done); JUDGE/chart/Pokerus keyed on Rules::modern_extras (preset != FireRed), EV cap keyed on MODERN BATTLES row.
