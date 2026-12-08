# PAUSE-CHECKPOINT (shiny builder, part A) - do not commit

Paused (owner gaming). All of part A is WRITTEN and committed locally (173e23f8 on work/shiny), NOT compiled, NOT pushed.
When the orchestrator says resume: 
1. FB\shiny-run.ps1 -Log <log> -CargoArgs "check --release --locked --lib --bins --tests" (build slot; data is already made in the worktree; target FB\shiny-target). Fix compile errors (unchecked risks: exhaustive matches, borrowck in roaming.rs Spawned arm, bevy 0.17 API in shiny_sparkle.rs: GlobalTransform::right/compute_transform, camera.single() Result).
2. Tests: cargo test --release --locked --lib shiny / battle_director:: / models:: / ui_icons:: / mega:: / core:: / encounter::
3. solo-setup-test.ps1 -Wt shiny-wt (recipes.json changed).
4. git diff --name-only --diff-filter=A origin/next/0.17.0...HEAD (only source), push work/shiny, NO PR, report.
Scratch helper: scratchpad\shiny\ (patch scripts s1..s6.py already applied).
