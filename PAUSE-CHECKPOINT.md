# PAUSE-CHECKPOINT (bgrich, 2026-12-04; do not commit)

Branch work/battle-near-lens in this worktree (bgrich-wt). Base: merged fork/next/0.17.0 and fork/work/camera-foliage-fade (tip 26716f21).
No process of mine is running. No PR opened yet. Nothing from this branch pushed yet.

Committed (2bf50722): one near-lens rule in battle_stage::clear_strip (hide every game-drawn mesh, Geometry or under LetsGoScene, whose world
bounds come within 4.2 m of the lens, except ground the lens stands over).

UNCOMMITTED (builds+tests not yet run on it; the 141 battle_ + 8 letsgo_material tests passed on the commit before these edits):
- shaders/letsgo_field.wgsl: removed both per-fragment clutter discards (corridor + near-lens); they cut banks into hard slabs. Encounter-grass clear stays.
- src/battle_stage.rs: clear_strip also hides whole pieces across the camera-to-foe corridor (rise > 0.3 m); ground = reaches strip ground and (holds lens/RED/foe place or half extent > 6 m), lip mesh never ground.
- src/presentation.rs: Art::is_lip restored (used by that rule).

Next (when told to resume): build exe (scratchpad build.ps1 -Cmd exe), copy to bgrich-run\exe-dbg, run bgrich-run\nl1.ps1 (Route 1 + Route 3, assets = FB\m4-fr, FR3D_HEAVY_SLOTS=2), read nl\*\main.png: bank slab must be gone, ground under battlers stays; make bgrich-run\contact-nearlens.jpg (before = nl-prev or dbg\route1 / after\route3; field cams), commit, push work/battle-near-lens to fork, open DRAFT PR into next/0.17.0 titled "0.17.0: battles in the world, nothing in the lens", update FB\design\BATTLE-scene-richer-facts.md frame numbers.
Last frame numbers (noisy, PC loaded): Route 1 field 33.1 / battle 12.3 ms; Route 3 field 56.3 / battle 48.0 ms (battle - field -20.8 / -8.3).
Junction rule: runs-quick dirs hold junctions to the asset folders; never delete them recursively. bgrich-before-wt left for the planner's clean.
