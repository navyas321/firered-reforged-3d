# Area-change stutter, measured (0.15.0 report)

Test: `--stutter-smoke` (hidden, run only via run-smoke.ps1). Walks Pallet <-> Route 1 (x3), Route 1 <-> Viridian (x2),
Viridian <-> Route 2 (x2) and two doors in/out, writing every frame's time with crossing markers. Rule: slowest frame in
the window -0.25 s..+1.5 s of a crossing <= average + 4 ms.

| run | average | p99 | slowest | note |
|---|---|---|---|---|
| BUSY, before fix | 6.06 ms | 13.1 | 189 ms | PC as it is (other builds running) |
| QUIET attempt, before fix | 6.58 ms | 15.0 | 485 ms | NOT quiet: owner's game and stream capture, rustc outside the lock |
| after fix (busy) | 6.14 ms | 13.7 | 183 ms | |

Crossing frames, before -> after (busy): Pallet->Route 1 about 43-56 -> 44-49 ms (frames over limit 35 -> 3-4 on repeats),
Route 1->Pallet about 21-32 -> 26-28 ms. Average frame is ~6 ms, so the limit is ~10 ms; every crossing is still over it.

## Verdict

A real fault, not load: the crossing frame is 4-10x the steady frame on every border, deterministically, at the same frame
each time. The machine could not be made fully quiet (owner's game running), so the QUIET number is not clean; the
deterministic spike at the crossing frame, repeating identically on every pass, is the evidence.

Cost split at the crossing frame (after): game systems 36-49 ms, of which scene instantiation (SpawnScene) 11-30 ms and
`rebuild` 8-17 ms. First visits and doors are 72-183 ms (rebuild 140 ms indoors: inside the door fade, V-12).

## What changed

Let's Go scenes of maps in the ring around the player are made once, one map per frame, hidden (`keep_instances`), and
shown by the border that brings them into view instead of being thrown away and made again (SW-3). Repeat crossings improved;
the 4 ms rule is NOT yet met.

## Not done

Remaining crossing cost: scene entities still spawned in the crossing frame for newly in-view maps, and map-piece geometry,
border fill and RED/NPC models rebuilt per crossing. Next: pre-make those over frames before the border (D-34 warm) and
spread `rebuild`. Camera inside a plant: the bush in the owner's photo was not reproduced in the route pictures
(Route 2 looked fine); not touched.

## Second try: the parts of a crossing (one busy run, two runs at once, so noisier: average 14.5 ms)

Per crossing into a map (typical Pallet<->Route 1 / Route 1->Viridian), from the `[S1]` line and the frame log:

| part | ms |
|---|---|
| ring scenes queued in the crossing frame (SW-3) | 0.0 (0 spawned: the pre-made scenes work) |
| map geometry made | 0.6-1.3 |
| border fill | 4.4-6.4 |
| rebuild system and its applied commands (frame log) | 8-12 (up to 26 under load) |
| scene spawner (SpawnScene) | 21-30 (up to 42) |
| the rest of the frame (render/present) | 2-5 |

Findings:
- The cost is not the maps' geometry (about 1 ms) and not the ring scenes (none spawned at the border). It is the scene spawner
  instantiating glTF scenes that `rebuild` spawns anyway: everything tagged 0 (the border fill's pieces, the player and
  the people's models, kit pieces) is despawned and spawned again at every border.
- Spreading new maps over frames (tried, committed, reverted) gains nothing: geometry is 1 ms.
- Left for 0.17.0: keep the tag-0 pieces (player, people, border fill) across a border, moving them, instead of despawn and
  respawn; or build the border fill ahead in the ring. A measurement of which of those two is the 21-30 ms needs the scene
  spawner split by spawner (add the counts of scene roots per section to the log first).

## Third try (0.17.0): the scene spawner split by source, and what was done about each

What the scene spawner makes in a crossing frame is every glTF scene root added that frame. The frame log now counts them by source
(`stutter-frames.csv` columns scenes, trees, pieces, loose, people, other; each crossing's slowest frame in the result names
them): Let's Go area scenes (`LetsGoScene`), the border fill's trees, a map's own kit pieces (fences, signs, doors, grass:
`MapPiece` of a map), pieces of no map (tag 0), people's models, the rest. The milliseconds of each source need the hidden run
(`proof-0170\stutter\proof.ps1`); no hidden run was made for this piece, so no new millisecond figure is claimed here.

Counted from the game's own data (the walk Pallet Town -> Route 1 by the player's own steps, every map taken as a kit map, an
upper bound): the border fill wants 588 trees at Pallet Town and 908 on Route 1. The code before made EVERY tree of the border
fill again at every border (tag 0 pieces are despawned and spawned at each rebuild): 908 scene roots in the crossing frame, the
biggest source by count. 540 of Route 1's 908 are trees Pallet Town already had (a tree is the owner map's own cell).

What changed:
- Border trees are kept across a crossing and moved by the origin shift (`BorderTree`, `border_trees`, `tree_plan`); a crossing
  makes at most `TREES_PER_FRAME` (12) new ones a frame, nearest the player first, so the crossing frame makes none of the 908
  and the 368 new ones (far edge of the fill) follow over the next frames. A door, a setting or a new game still makes all at once.
- A door's darkness is drawn before the new place is built (`Fade::fresh`; `rebuild` waits one frame for it): the frame that
  makes the place is under full black, so a door's 72-345 ms is not a frozen picture. The smoke leaves frames under full
  darkness out of a crossing's slowest frame and reports them as `slowest_hidden_ms`.

Not done: people's models (tag 0, made again at every border) and the kit pieces of a map newly in view are still made in the
crossing frame; they are the next sources to keep or pre-make, by the counts above. First visits (Viridian 228 ms) are not explained yet: the hidden run's per-source counts will say whether they are the new map's pieces or loads.
of the ring's scenes, not spawner work.

## Fourth try (code only, no run): spans by source, and the crossing's pieces spread over frames

Written 2026-12-05 on `work/area-change-stutter` (it already holds the third try). Nothing was compiled or run for this piece: the PC was
shared. The numbers below come from the earlier hidden runs; the new log is for the next PC run to read.

What the earlier runs say (per border: scene spawner 21-30 ms, doors 72-345 ms, Viridian's first visit 228 ms): the scene spawner makes every
entity of a glTF scene in the frame its root is added. Map geometry is about 1 ms; the ring's Let's Go scenes are already made ahead (SW-3);
the border fill's trees are kept and made 12 a frame (third try). What was still made in the crossing frame: the kit pieces of the maps newly
in view (grass, bushes, fences, signs: `piece`, `Filler::Fence`, `Filler::Sign`, a map's fence runs, kit signposts) and the people's models.

### The spans (timing, by source)

- `presentation::rebuild` times what it queues, by source, with `timed!` spans: terrain (ground, blocks, floors, ponds, ledge lips, mats,
  markers), scenery (area scenes queued, kit fillers, kit doors, grass, slot machines, gym beams, the border fill), people (everyone drawn
  except their models), models (the `models::spawn` calls). One line per rebuild on stderr, `[SPANS] <map> (crossing): total .. = terrain .. + scenery ..`,
  and one row per rebuild in `stutter-spans.csv` next to the result (`terrain_ms, scenery_ms, scene_queue_ms, border_fill_ms, people_ms, models_ms,
  scenes_queued, people_made`). These are QUEUE times: the commands are applied after, and the scene spawner makes the entities after that.
- The scene spawner's own time is one system, so it cannot be timed per source. `stutter-frames.csv` now has, per frame, the entities each source made
  (scene roots and everything under them: `e_scenes, e_trees, e_pieces, e_loose, e_people, e_other`) and the frame's `scene_ms` shared by them
  (`scene_ms_terrain` = Let's Go area scenes, `scene_ms_scenery` = border trees + kit pieces, `scene_ms_models` = people and Pokemon models,
  `scene_ms_other`). It is an estimate by proportion; each crossing in the result JSON has `window_scene_ms_by_source`.
- What to read after the run: for each crossing, `window_scene_ms_by_source` (which source the spawner's time goes to), the `[SPANS]` line of the
  crossing (what queueing costs), and `slowest_roots` / `e_*` in the frame log (how many entities came in which frame). First visits (Viridian
  228 ms): compare the `[SPANS]` line of the first and the second visit; if `scenes_queued` is the difference, it is the area scenes; if not, loads.

### The fix: spread the pieces

A border's crossing no longer gives its kit pieces their scenes in the crossing frame. While `rebuild` makes a crossing (`DEFER`), `spawn_scene` spawns
each piece without its `SceneRoot`, with a `Deferred(handle)` instead; `release_pieces` (Update, after `rebuild`) adds the roots `PIECES_PER_FRAME` (24)
a frame, nearest the player first, and all at once when the last rebuild was not a border (a door, a setting, a new game: `BorderTrees::all_at_once`).
Pieces kept across the border keep their scenes and are moved, as before. Doors' pieces, rooms' furniture and the people are untouched.

Together with the kept area scenes (SW-3) and the kept border trees: the crossing frame makes no area scene, no tree and no kit piece; they arrive over
the next frames, nearest the player first. Expected: the scene spawner's 21-30 ms at a border falls to the people's models and whatever the
span log names; the 4 ms rule is NOT claimed met until the hidden run says so.

### Not done, next (by the span log)

- People's models are still made in the crossing frame: neighbours' people (`people_in_view`) are decoration that could be made over frames the
  same way, and the new map's own people could reuse the neighbour's entities (key map + local id, retag `NpcPart::id`).
- Pre-building a ring map's kit pieces before the border (hidden, like `keep_instances`) needs the pieces under a hidden root, which changes how
  `rebuild` moves them; left until the span log shows the spread above is not enough.
- Doors (72-345 ms): inside the fade (V-12), so not seen; the span log names what the place costs.

### Scenes made ahead of the border (0.18.0, `SceneAhead`)

The two sources the list above left: the kit pieces of the maps a border brings into view, and the people's models. `build_ahead_scenery` (Update,
after `rebuild`) makes them while the player walks toward the border, under the same `AheadStamp` as the terrain (`build_ahead`): within `AHEAD_NEAR` (8)
tiles, let go beyond `AHEAD_DROP` (12).

- Kit pieces: one planned map a frame, its blocks, fillers, doors, ponds and ledge lips (`spawn_scenery`, the part of `rebuild`'s per-map block that is not the
  terrain), hidden (`AheadPiece`, `Visibility::Hidden`), the pieces carrying `ahead_tag(map)` (not the map's tag). Their scenes are given `PIECES_PER_FRAME` (24) a
  frame, nearest the player first, by this system and not by `release_pieces`. At the crossing `rebuild` keeps the pieces of the maps it draws (tag set right,
  shown, moved by the shift) and does not make them again; the rest go.
- People: the models of the planned maps' people, `PEOPLE_AHEAD_PER_FRAME` (2) a frame nearest first (`tree_plan`, as the border trees), hidden by
  `models::update` while `AheadPerson` stands. A crossing now carries every person's model whose map is still drawn (`PersonModel(map tag, number)`): the
  neighbours' people become the new map's own people (`Character::set_npc`), the old map's people the neighbours', those made ahead the new neighbours';
  only a person with no model standing is made in the crossing frame.
- Tests: `walking_to_a_border_and_back_makes_each_maps_pieces_once_and_leaves_none_behind`, `a_crossing_keeps_what_was_made_ahead_for_the_maps_it_brings_into_view`
  and `walking_across_a_border_and_back_doubles_nothing_and_the_crossing_frame_stays_in_the_budget` (Pallet Town to Route 1 and back by `Game::tick`).

PC proof (not run yet): `tools/run-smoke.ps1` stutter smoke. In `stutter-smoke-result.json`, each crossing has `ahead_pieces_before` and `ahead_people_before`
(scene roots made hidden in the 20 s before it), `crossing_frame_pieces` / `crossing_frame_people` (the most any frame at the crossing made) and
`crossing_frame_roots` (the per-source counts of those frames); the check "a border's crossing frames make no more kit pieces than the budget" must pass. In
`stutter-frames.csv` the new columns `ahead_pieces`, `ahead_people` give the same per frame, and `stutter-spans.csv` has `ahead-scenery:<map>` rows (what one
map's pieces cost to queue). Read: the slowest frame at a border should fall from 24-171 ms toward the average, `scene_ms_scenery` and `scene_ms_models` of the
crossing's window toward 0, and `crossing_frame_people` toward 0 on Pallet to Route 1 and Route 1 to Viridian.
