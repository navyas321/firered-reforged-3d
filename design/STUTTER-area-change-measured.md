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
