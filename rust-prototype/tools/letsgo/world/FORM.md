# The form of a made zone (format 1)

What the world's maker writes on a player's machine and the game loads. A Let's Go zone and an added zone have this one
form. `example/` holds a made-up one (a town and one room behind its door); nothing in it is from either game.

## Files
All under one folder, `assets/letsgo/world/`, among what Setup makes (beside `assets/letsgo/rooms/`):

| file | who writes it | what it holds |
|---|---|---|
| `index.json` | world reader | the list of zones and their areas |
| `lights.json` | world reader | the light sets |
| `zones/<zone>.json` | world reader | one zone: grid, heights, doors, joins, spots |
| `models/<zone>.glb` | world maker | the zone's model |
| `models/<zone>.anim.json` | world maker | if the zone's source moves its materials: the game's scene animation file (`scene_anim.rs`: `frames`, `fps`, `materials`), naming only materials `models/<zone>.glb` wears |
| `water` in `models/<zone>.json` | world maker | `1`, only when a water sheet of the zone's model or its pieces lies over every `~` cell (Let's Go's own, or one made in its form with its bank band): the game then lays no sheet and no foam of its own for the zone, and carries the zone's own water material out past a `sea` side. Absent otherwise |
| `extras.lg` of a water material | world maker | a sheet (Let's Go's FieldWaterShader01) also says `net_color` `[a, b]` (how strong its two nets are), `light_color` `[r, g, b]`, `fleck` `[Min, Max, Strength]` of the crests, and in `scroll` places 4 and 5 the third speed. A band (FieldWaterShader02) says its two speeds in `scroll` 4 to 7; `rate` `[u1, v1, u2, v2, u3, v3]` (what a second moves each net) only on a current, a sheet whose numbers are not the sea family's (-3, -3, -2, -2, +2, +2) |
| `models/<zone>.json` | world maker | if the maker places shared pieces or has tops to say: `{"pieces": [{"model": "pieces/<hash>.glb", "at": [x, y, z], "turn": t, "scale": [x, y, z]}], "tops": [[x, z, h]]}`. `sea` (absent when none): the sides of an outdoor zone that end in water with nothing past them, a list of the words `north`, `south`, `west`, `east`, each once, in that order: `"sea": ["south", "east"]`. It is the one key the game reads for this: for each side named it carries the zone's water sheet on from that whole edge (`north`: z = 0; `south`: z = `height`; `west`: x = 0; `east`: x = `width`, in the zone's cells, x east and z south) out to the horizon, at the sheet's own level; two named sides that meet take the corner between them too. Ground carried past an open side is among `pieces`. `solid` (absent when none; D-1561): `[[x, z, h]]`, each cell anything solid stands over, `h` the highest point of it in hundredths of a cell (absolute height, as `tops`): the zone's model and every piece of this list; water, grass cards and tufts are no solid, nor a walked cell's own ground; a crown over a walked cell counts for that cell; only where more than a tenth of a cell above the floor (a shut cell's floor is the zone's walked level). The camera never stands below it. `tops` (absent when none): each shut cell the model has a flat face over, 0.1 to 1.5 cells above its floor, with the highest one's height in hundredths of a cell: where a FireRed thing on furniture stands |
| `models/<zone>.json`, a piece with `"gate": [[x, z], ...]` | world maker | a gate that is a thing of the zone: the piece stands while one of those cells is shut and is not drawn when all are open; no layer row is needed. A gate built into `models/<zone>.glb` cannot be opened: it is made a piece |
| `heal` on the healing machine's row | world maker | `{"balls": [[x, y, z] x 6], "cards": [[x, y, z] x 6], "screen": {frames, fps, materials}}`, from the piece's own origin in cells: where the balls stand, where the card of each team member ends up before the screen, and the screen's slides of the heal's own clip |
| `pieces/<hash>.glb`, `pictures/<hash>.<ext>` | world maker | every piece and picture once, named by its content; models name them there; the format is the maker's |

JSON, UTF-8. A reader of these files passes over keys it does not know.

## Units and directions
- A **cell** is 100 Let's Go units. A zone's grid is `width` x `height` cells.
- `[x, z]` is a cell of THIS zone: x counts east from the west edge, z counts south from the north edge, both from 0.
- A position `[x, y, z]` is in cells and may be a fraction: the centre of cell `[x, z]` is at `x + 0.5, z + 0.5`; y is up.
- `origin` `[x, z]`: the cell of the area's own frame where this zone's cell `[0, 0]` lies (whole numbers, may be negative).
- Directions are `"north"` (towards z = 0), `"south"`, `"east"`, `"west"`.
- The model's vertices are positions in cells of this zone (scale 1 unit = 1 cell, y up): the game places it at the zone's
  own zero and moves it by nothing.
- The files stay as written here. The game stands things on cell centres, so where it places a zone's model and pieces it
  shifts them by -0.5, -0.5 (x, z) itself.
- The source files are in the area's own frame: a position `p` of this zone lies there at `(origin + p) * 100` units
  (x and z; y is `p * 100`). The maker cuts an area's model to the zone by this.

## index.json
`{"format": 1, "zones": ["<zone>", ...], "areas": {"<area>": ["<zone>", ...]}, "start": {"zone": "<zone>", "cell": [x, z]}}`.
A zone's name is Let's Go's own; an added zone has a name of ours. It is the place's id in the game. `start` is where a
walk of the world alone begins (the bedroom).

## zones/<zone>.json
| key | value |
|---|---|
| `format` | 1 |
| `zone`, `area` | its name; the area whose frame `origin` is in |
| `kind` | `"town"`, `"route"`, `"room"`, `"cave"`, `"gate"`, `"wood"` |
| `origin`, `width`, `height` | as above |
| `cells` | `height` strings of `width` characters: what may be walked (table below) |
| `floor_kinds` | `{"<character>": "<kind>"}`: Let's Go's floor kinds used here (`ground`, `grass`, `sand`, `woodenfloor`, `carpet`, ...) |
| `arenas` | `{"<floor kind>": "btl_N_..."}`, a value of `floor_kinds` to Let's Go's own arena for a battle on that ground (the player's ground attribute table), and `"~"` for a battle on its water (`arenas.py`) |
| `arena` | the arena of the ground most of the place is walked on, else of its kind of place: for a cell whose floor kind `arenas` does not name. Both are absent when the ground table is not in the files |
| `water_kind` | `"sea"`, `"poolhanada"` (Cerulean Cave) or `"poolice"` (Seafoam): Let's Go's name of the place's water, where its files name one; `arenas["~"]` is already chosen by it |
| `floor` | `height` strings of `width` characters, keys of `floor_kinds`; a blank where no floor lies |
| `heights` | `height` lists of `width` whole numbers: the floor's height at the cell's centre, in hundredths of a cell (0 where no floor) |
| `walls` | only an added town or route: `height` strings, what FireRed draws on each blocked cell, from its metatile lists (`layers/wall_kinds.py`): `t` tree, `b` bush, `f` fence, `s` sign, `r` stone, `h` a building's front, `m` `o` `n` `i` a market stall's crates, pots, flower tub and poles, `w` rocky shore or a rock in water, `g` a path's sand edge, `?` none of these; a blank where the cell is not blocked. The maker stands `dress.json`'s `edges` for the letters it has them for |
| `wall_faces` | only a room with a model: `[{"z", "from", "to", "top", "taken": [[x0, x1, y0, y1, part]]}]`, one per south-looking face of the room's wall part, and what of the room stands on or before it (`world/furniture.py walls()`); `layers/hang.py` hangs FireRed's wall things in what is free |
| `south_walls` | only an added town or route, and only where FireRed's tiles split: rows like `cells`, `S` on a rock cell FireRed draws with a south-wall tile (`layers/wall_kinds.py` south_walls). A top stands a course over the top one such row under it (`world/made_ground.py` tiered); absent, every top stands by its own heights |
| `south_faces` | only an added town or route: rows like `cells`, `U` on a rock cell FireRed draws with its south wall or that wall's cut end (`layers/wall_kinds.py` face_rows). Such a cell between a top south of it and a top on another side takes nothing from the south one (`world/made_ground.py` rock_field) |
| `rock_lines` | only an added town or route: rows like `cells`, on each rock cell FireRed's rock tile says which sides bear a line (`layers/wall_kinds.py` line_rows, its codes). The rock between two lines is one terrace (`world/made_ground.py` rock_terraces) |
| `band_faces` | only an added town or route: rows like `cells`, `W` on a rock cell FireRed draws with a mass's west band (the flank of the top EAST of it), `E` with its east band (`world/added_cells.py` BANDS). Such a cell stands at that top's height, found along its row (`world/made_ground.py` rock_field, rule X) |
| `rim_rock` | only an added town or route: rows like `cells`, `R` on a shut cell of one of FireRed's rim-rock tiles over water (`layers/wall_kinds.py` rim_rows). Such a cell, and the land quarter of a slanting one, wears rock, never the walked ground beside it (`world/made_ground.py` rock_field, slanted) |
| `cuts` | only an added place, only where two or more of FireRed's cut corner tiles on walked ground stand on one diagonal: [x, z, side], the rock lying east (1) or west. Laid as a slanting coast's cell, the ground behind on its outer half (`world/made_ground.py` laid_cuts) |
| `grass` | cells of tall grass, where wild Pokemon appear |
| `doors` | see below |
| `joins` | see below |
| `spots` | see below |
| `middle_shut` | rooms only, absent when none: `[x, z]` walked cells whose middle Let's Go's collision holds. The maker shuts those of them where play's camera (dress.json `views`) shows nothing of the player (`hidden_feet.py`), unless a way or something named needs the cell |
| `shut` | gyms only, and only when there are any: `[x, z]` cells free in the collision that are not come to (written `#` in `cells`): behind walls Let's Go's story may open (Cinnabar's quiz); a layer says which of them are ground |
| `cameras` | Let's Go's own cameras of parts of the place, absent when none: `[{"box": [x0, z0, x1, z1], "eye": [x, y, z], "look": [a, b], "fov": degrees}]`, all in cells; in force while the middle of the player's cell is in the box (a side is moved out by one cell where a walked or `shut` cell just past it would be in no box); `eye` is from what it looks at (y up, z south), `look` `[up, south]`, what it looks at from the player |
| `furniture` | rooms with a model of their own only: `[{"name": ..., "cells": [[x, z], ...], "at": [x, y, z]}]`, the model's named parts (the hashes left out), the cells their faces lie over and the middle of the part at its top; the layers lay FireRed's answering furniture by it. A piece that holds two or more equal stands (cups, pedestals, a tray's beds, found by shape) also has `points`: `[[x, y, z], ...]`, each stand's middle at the height under it, along the piece's longer side: where FireRed's things on it are drawn |
| `sky` | true where the place stands under the open sky (open_sky.py, the game's `Map::open_sky`); written on added places and on Celadon's two roofs |
| `light` | a name in `lights.json` |
| `light_level` | the share of full daylight the place is drawn at: 1, a cave 0.3 (Let's Go's light sets are all white, its caves are dim all the same). The game draws its sun and ambient light times this |
| `toward` | that set's directions as numbers: `{"directed": [[x, y, z], x4], "shadow": [x, y, z]}`, the way each light travels |
| `model` | `"models/<zone>.glb"`, from the folder above |
| `source` | what the maker reads for the look: `{"pack": "<area>/<model>"}` or `{"room": "<folder>/<model>"}`; absent for an added zone |

| character in `cells` | meaning |
|---|---|
| `.` | walked |
| `#` | blocked: a wall, a house, a tree, furniture |
| `~` | water: surfed, not walked |
| `^` `v` `>` `<` | a ledge, jumped north, south, east, west |
| (blank) | outside the zone: no floor, nothing there |

**A door**: `{"id": "<zone>:door:<n>", "cells": [[x, z], ...], "dir": <direction or null>, "to": "<zone>", "arrive": [x, z],
"face": <direction>}`.
A door with a leaf (Let's Go's own swinging or sliding panel) also carries `leaf`: `{"model": name, "at": [x, y, z], "turn": t}`; the maker
stands it as a piece of `models/<zone>.json` that carries `"door": "<the door's id>"`. Where Let's Go's files hold the leaf's motion,
the piece's model has one node per moving leaf, named as the file's bone and standing at its joint, and one animation, `open` (rotation and, for
a sliding door, translation), which the game plays. A placed object with motion files a step (the Center's `pc_machine`: `l`, `r`, `s`) has its
moving nodes the same way and one animation a file, named by the file's suffix (`start` and `end` for a gym's gate). A room's own motion file
that turns or shifts a joint is carried the same way by `models/<zone>.glb`, as the animation `loop`.
The game plays `open` as the player walks in or out through the door, as FireRed's door does, and plays it back behind him; a leaf with no animation is taken out of the way for that time.
The door's cells are walked or water cells inside the grid; one on water is a way taken while surfing (D-1543: Seafoam's lowest floor). With a `dir` it takes one who walks that way ON a door cell (a mat at a
room's edge); with null it takes whoever steps onto the cell. `arrive` is a walked or water cell of the zone `to`, and `face` the
way one faces on arriving. A mat and a step-on spot are all the kinds there are; a warp pad is a door too.

**A join** (a neighbour met by an edge, same area only): `{"to": "<zone>", "side": <direction>, "offset": [dx, dz]}`.
`offset` is the other zone's origin less this one's: cell `[x, z]` here is cell `[x - dx, z - dz]` there. Walking off the
grid on that side lands on that cell of `to`, if it is walked there. Joined grids never overlap.

**A spot**: `{"id": "<zone>:<kind>:<n>", "kind": k, "cell": [x, z], "at": [x, y, z]}` and, by kind:

| `kind` | what | more keys |
|---|---|---|
| `person` | somebody stands or sits | `facing`; `pose` when Let's Go names one |
| `trainer` | one who challenges | `facing` |
| `item` | a thing to find, seen or hidden | |
| `a` | answers to A: a sign, a shelf, a can | |
| `step` | a box that fires when stepped into | `cells`: every cell it covers |
| `heal` | where one wakes after a heal | `facing` |
| `helper` | a Pokemon Let's Go itself places to help (a Center's Chansey): scenery on a shut cell, says nothing | `model` (`pm0113_00`), `turn`, `scale` |
| `object` | a placed thing: a cut tree, a rock, a switch door, a pad, a machine | `model`: its name |
| `mover` | a moving floor's tile | `way`: 0 carries north, 1 south, 2 west, 3 east, 4 stops (arrows: seen in Let's Go's own picture of Viridian's gym); `type`: 0 a floor's arrow, 1 a water current (not confirmed by that picture); `half`: the box it moves over, half each way, in cells |
| `plant` | flowers and grass tufts, look only | `model` |

Of two things Let's Go puts in one spot for its two versions (the bedroom's dolls) a zone holds the Pikachu game's alone (D-1542): a row marked for the Eevee game is left out.

A `plant` that is a patch of tall grass also carries `cells`, every cell the patch covers: its one model is a clump of one cell, and the maker
stands it on each. A thing Let's Go stands only while a condition of its own holds says `conditioned`; one of those whose own clip fades it away is not stood over walked cells (it stands lifted). `object` and `plant` also carry `turn` (degrees about y, anticlockwise seen from above) and `scale` `[x, y, z]`, where the
source gives them. `facing` is left out where the source gives none. `<n>` counts from 0 within a zone and kind, in the source's row order, so
an id stays the same from one making to the next. `cell` of a spot may be blocked (a person behind a counter, a sign).

Two lists of cells tell the made ground what a building leaves to the rock:

- `gate_legs` `[x, z, height]`: the cells a cave gate's piece covers beside its way. FireRed's rock stays on them, under the gate's legs, no lower
  than a kerb over the door's floor (`height`, in hundredths of a metre). The floor (`gate_floors`) is the way alone, as wide as Let's Go cuts it.
- `lot_rock` `[x, z]`: the cells FireRed draws a building on that its piece leaves bare in a corner of the rock: rock, taking the rock's height.

## lights.json
`{"format": 1, "sets": {"<name>": {"ambient": [[r, g, b], x4], "directed": [{"color": [r, g, b], "toward": [x, y, z]}, x4],
"shadow": {"color": [r, g, b], "toward": [x, y, z]}}}}`. `toward` is the way the light travels, a unit vector in the zone's
directions. A material picks one of the four by its light number.

An added room's zone file also says `tileset`: FireRed's second tileset of the place (`pokemon_center`, `mart`, `generic_building_1`...), by which the maker chooses the room's walls (dress.json `room_sets`).

## The layers' part: `layers/<zone>.json` (seat 3, `tools/letsgo/layers/plan.py`)
What FireRed's layer lays on a zone. All cells are the zone's `[x, z]`.

| key | value |
|---|---|
| `format`, `zone`, `firered` | 1; the zone; FireRed's place id (the game's id for scripts, flags and saves with the layer on) |
| `cells` | `{"<event id>": [x, z]}`: FireRed's events. Ids: `npc:<local id>`; `warp:<x>,<y>`, `sign:<x>,<y>`, `hidden:<x>,<y>`, `trigger:<x>,<y>` with FireRed's cell |
| `spots` | `{"<event id>": "<the zone's spot or door it stands on>"}`, where it stands on one |
| `unplaced` | event ids nothing placed |
| `triggers` | `[{"events": [ids of one line of trigger cells], "cells": [[x, z], ...]}]`: the line fires on any of these cells |
| `walks` | `[{"actor": local id or 255 (the player), "movement": the movement list's offset in field.json, "kind", "steps": ["up", ...], "ends": [{"from": [x, z], "to": [x, z]}]}]` |
| `walks[].beside` | `[dx, dz]`, on a walk of somebody who comes to the player: end it on the player's cell plus this, whatever cell of the line he stands on (the written `ends` are for the line's first cells) |
| `over` | `[[x, z, hundredths], ...]`, an added place only, written by the maker: shut cells a script walks somebody across under a tree's crown; the one walked is drawn that much higher there (D-2172) |
| `shown` | `{"npc:<local id>": [x, y, z]}`: where a thing is drawn, a point of the zone, when its cell's middle is not the place (else a thing on a cell with furniture stands at that cell's `tops` height); it is reached from its cell all the same |
| `named` | `[[FireRed x, y, zone x, z], ...]`: the other cells the place's scripts name (set an object's place, a door to open, a tile to change) |
| `stands` | `[[x, z], ...]`, sorted by x then z (the order says nothing else): a small stand the maker makes there by rule, under what the layer puts on it; the cell is blocked. The game does not read it |
| `faces` | `{"npc:N": "north" / "south" / "west" / "east"}`: a trainer who is turned this way whatever his spot's `facing` says (Let's Go's own would meet a wall where FireRed's sees); the loader applies it over the spot |
| `doors_made` | `[{"cell": [x, z], "to": FireRed place, "event": "warp:x,y"}]`: FireRed ways Let's Go has no door for (a lift, a room it lacks, the way back of a one-way door): the maker stands a door on the cell (in the wall north of it; in a room only where its model draws a plain wall there, else the way is left unmarked), the game takes FireRed's warp there |
| `trees` | `[[x, z], ...]`: more cut trees than FireRed has, across a way its one tree shut and Let's Go leaves wider: the game stands a cut tree object on each (the maker stands nothing there), and CUT on the tree beside them takes them all |
| `poses` | `[{"cell": [x, z], "turn": degrees, "off": [x, z]}]`: how the cut tree on a cell stands (D-1743): on one of Let's Go's own cut tree placements its turn and place, else beside a cell Let's Go shuts east or west turned to its narrow side and moved half a cell off it; no row: as it was. The game turns and moves the drawing only |
| `open` | `[[x, z], ...]`, only where the zone lists `shut`: those cells, ground with the layer on (FireRed's story opens what stands before them) |
| `blocked` | `[{"cell": [x, z], "what": name}]`: cells shut for good with a thing seen on them, never a gate. `what` is `tree`, `fence`, `rock`, `bush` or `wall` (what FireRed has on the cell it stands for, or a block row's word), `what the thing lies on` (the furniture's end under a thing), or a row's model name. The maker stands it; extra cut trees are under `trees` instead |
| `gates` | `[{"cells": [[x, z], ...], "model": name, "spot": id, "at": [x, y, z], "turn": t}]`: what a script opens or shuts (its set-tile commands change the walking of those cells); it stands while a cell of it is shut. `model` is the zone's own object spot's model name (the maker knows its `pieces/<hash>.glb`); `null` when no object spot stands within 2 cells, and then `"make"` names what the maker stands on each cell while it is shut: `rock_barrier`, `counter`, `electric_beam`, `shutter`, `gym_barrier`, `mansion_gate`, `league_door`, `barrier`. `shut`: whether it stands at a new game (no flag set, every variable 0, nobody beaten), as FireRed's does. `opens`, where the on-load script says (a list, one entry per distinct condition of its cells): `{"flag": id, "set": bool}`, `{"var": id, "op": "==" / "!=" / "<" / "<=" / ">" / ">=", "value": n}` (true when open) or `{"trainers": [ids]}` (open when they are beaten). `veils`: the gate stands before a way a script shows (the Game Corner's stair): no cell of it is in `named`, the save's flag alone holds and opens it |
| `steps` | `false` on the Safari's first field alone (GO Park's meadow, place `safari_meadow`, D-1507): no step of the Safari Game is counted on it |
| `land` | `[[x, z], ...]`: FireRed land with something on it (grass, a person, a sign, an item) where the zone has sea: walked ground, whatever the zone's `~` says there, reached by surfing to it. The maker makes the ground, the game walks it |
| `grass` | `[[x, z], ...]`, only where the zone lists no `grass` and FireRed has tall grass: walked cells that are tall grass, one per FireRed grass cell while walked cells last. The game takes them as it takes the zone's own (wild Pokemon), the maker draws the grass clump on each |
| `currents` | `[[x, z, way]]`, way `"north"`, `"south"`, `"east"`, `"west"` or `"waterfall"`: the water cells FireRed forces a surfer on (MB_*_CURRENT, MB_WATERFALL). The cell answers as FireRed's cell of that behaviour (0x52, 0x53, 0x50, 0x51, 0x13). The zone's first form only: a place's form with its currents stopped has none |
| `fall_shut` | `[[x, z]]`, an added place only: shut cells (`#`) of a fall that comes out of the rock. They are drawn as falling water on one slope with the fall's open cells; nobody walks them |
| `currents_stopped` | as `currents`: those FireRed's `current_stopped` layout keeps (Seafoam's B3F and B4F), for the place's stopped form |
| `acts` | `[{"cell": [x, z], "behavior": n}]`: FireRed furniture that answers by its cell's behaviour (bookshelf, Mart shelf, TV, trash can, ...; `metatile_scripts.rs`): A facing `cell` runs what behaviour `n` runs there, when no person, sign or hidden item answers first (FireRed's own order and facing rule). A hole FireRed drops through is one too: `behavior` 102 (`MB_FALL_WARP`) on the cell its warp is laid on. Where the zone has no piece of the kind on the cell, the maker stands one: a Let's Go room's named part, Pallet's signboard for a sign, a wall phone made by rule for a telephone (`made_furniture`) A made wall thing also says `hang` `[x0, x1, y0, y1, z]` (where on a wall face it hangs) and `from`, the cell it is read from; `instead_of` names the picture whose place it takes; a telephone with no wall near says `on_top`. |
| `dress2` | `{"set": name, "grade": "A" / "B" / "C" / "B slide, C rest"}`, only on the added places that have a second dress from Sinnoh's pieces (`layers/dress2.py`); a dress maker writes `models/<zone>.sinnoh.glb` beside the zone's model and changes neither zone nor layer |
| `effects` | `[{"name": "ef_env_torch_fire01", "file": "bin/field/effect/particle/ef_env_torch/ef_env_torch_fire01.ptcl", "at": [x, y, z], "turn": t, "scale": [x, y, z], "when": "<16 hex digits>"}]`: Let's Go's placed environment effects (its placement list 9), `at` in the zone's cells and height; `when` only where the row carries a condition mark. world/effects.json holds `{"effects": {name: {"emitters": [...]}}, "not_made": [names]}`, each emitter as the made moves hold one (moves/FORM.md, "Particle files") with its set's name (`made_effects.py`); a `picture.file` is said from world/effects/. A Diamond fall's row (made_effects.py) also carries `water`: `{"fall": [x0, x1], "pool": [x0, x1], "z": [north, foot, south], "level": y, "high": H}`, the box its cards may show in (BUG-5e1a7bcc). Absent when the zone places none |
| `fog` | `{"colour": [r, g, b], "near": n, "far": f, "box": {"at": [x, y, z], "half": [x, y, z]}}`: Let's Go's fog volume (its placement list 28; the Pokemon Tower's floors): the fog's colour, the distances from the eye it grows over, and the box it fills about `at` (`half` to each side), all in the zone's cells and height. Absent when the zone places none |
| `sounds` | `[{"event": "3fff38d4", "at": [x, y, z], "half": [x, y, z]}]`: Let's Go's sound points (its placement list 21: three towns' fountains, one gym): the event of its sound bank, where it is, and half the sides of the box it is heard whole in (none: a point). `world/sounds.json` says each event's wave (`file`, under `world/`), its own `volume` (a gain) and its `curve` [[cells from it, gain]] |
| `pc` | in a Center, `{"cell": [x, z], "from": [x, z]}`: the maker stands Let's Go's `pc_machine` on `cell` (blocked), the game opens storage for one standing on `from` and facing north; `null` elsewhere |

A piece the layers themselves place says `"ours": true`: a gate with `make`, a `blocked` thing, a `doors_made` door and the `pc`. What carries none is Let's Go's own.

For a gate with `make` the maker adds to `models/<zone>.json` one piece for each straight run of its cells: a Let's Go gate piece as wide as the run, turned 90 for a run down a column, with `gate`: the cells it shuts. The game shows it while one of those cells is shut. A spot's piece a `gates` row names carries `gate` too, and
A piece that is a thing FireRed takes away (a cut tree, a boulder, a fossil, the Old Amber, a paper) says `"removable": [x, z]`, the cell of the FireRed object it stands for (`make_zone.removable`): the game draws it, or the object's own actor, never both, and draws neither once FireRed has taken the object away.

Of Let's Go's placement lists, what is scenery of its world is laid, drawn and saying nothing: the warps' and doors' things, the plants, the environment effects, the fog and the Pokemon it stands about. What is part of Let's Go's game is not laid, since the game is FireRed's: its item balls and quiz dolls, its camera areas, its remark, sound and marker points and its warp panels.

Let's Go's own gates built into an area's model (its shutters, the League's gate) are taken out of `models/<zone>.glb` as pieces of their own, each with the
cells it stands on as `gate`. A gate Let's Go has no piece for (`electric_beam`, `gym_barrier`, `barrier`, `counter`) is made by rule, as FireRed draws it (`made_gates.py`).
A gym gate's clip `start` moves its leaves apart: it opens (`end` draws them across each other).

**A walk**: take the `ends` entry whose `from` is nearest the actor. `still`: play the list as it is. `short`: play the steps
when their cells are free, else walk to `to`. `straight`, `turn`: walk to `to` by the path finder.
**FireRed cell to plan cell**: the event's cell (`cells`), else `named`, else the nearest of those two by FireRed distance, moved
by the same offset.

A FireRed place Let's Go cuts in two (route2, route4) has a layer file on each of its two zones, both with that `firered`, each with its own part's events: the two files together are the place.
A zone that holds two FireRed places (route21) has one layer file: the first place's keys at the top, the second's under `also` (a list of the same form).
Each of the two then carries `part`: `[x0, z0, x1, z1]`, the zone's cells that are that place's (x0, z0 in, x1, z1 out). The two parts do not overlap and cover the zone.
**What the game makes of it** (seat 3's proposal to seat 4): one map per FireRed place, so place ids, local ids, flags, scripts, wild tables and saves stay FireRed's
(the two places both have `npc:1`, so one map cannot hold them). Each map is the zone's grid with the cells outside its `part` blank, the coordinates unchanged; the two
are joined where the parts meet, offset [0, 0] (FireRed's own connection between them); the zone's model is drawn once for both. A join or a door of the zone belongs to
the map whose part holds its cells; a wake, a save or a walk to a cell of the zone goes to the map whose part holds the cell. A zone without `also` has no `part`.

## Added zones (places Let's Go lacks; maker: seat 3 from wave 4)
An added zone is `zones/<zone>.json` in exactly the form above, its model under `models/`, and it is listed in `index.json`. The game cannot tell it from a zone read out of Let's Go. What differs in what is written:

| key | in an added zone |
|---|---|
| `zone` | FireRed's place id (`one_island`): a name of ours, no Let's Go name looks like it |
| `area` | the zone's own name; `origin` `[0, 0]` |
| `width`, `height`, `cells` | FireRed's map cell for cell: `~` where the game's water rule holds, `^v<>` where FireRed's ledge behaviours are, `.` where its collision is 0, `#` else; blank is not used |
| `floor_kinds`, `floor`, `heights`, `grass`, `walls` | floor `ground` or `path`, heights 0, as the zone is born; then it takes its cell table (`world/added_cells.py`): the ground's kind on each cell (`grass`, `tallgrass`, `sand`, `path`, `rock`, `stairs`, `plank`, `ice`, `thin_ice`, `cave`, `ladder`, `pit`, else `ground`), heights by FireRed's levels (a ledge a step of 50, rock stairs 100, land 31 over its water, a shut cell at the highest walked level nearest it), and a cave's walls. Grass cells stay where FireRed rolls land encounters on tall grass |
| `doors` | one for each of FireRed's warps (cells touching and leading to one place are one), `to` the zone of that place |
| `joins` | FireRed's connections: `offset` from FireRed's own connection offset |
| `spots` | one for each FireRed event, on the event's own cell (`person`, `trainer`, `item`, `a`, `step`, `object`) and a `mover` for each current, spin or ice cell (ice: `type` 2, `way` 0 and unused; one slides on the way one stepped and is put down on the first cell past the ice) |
| `source` | absent |
| `spots` of kind `heal` | on a place FireRed wakes one in that is no copy of a Let's Go room (One Island's Center): the cell of the game's `respawns`, facing north |
| `forms` | only where FireRed gives the place other layouts (the Trainer Tower floors' `doubles` and `knockout`, Seafoam's stopped current, the dug-out tunnel): `{"<FireRed layout name>": {"cells": [...]}}`, same size; the game walks that grid while the story has that layout on, and the pieces for it are the maker's (`models/<zone>@<name>.json`) |

A place that is a Let's Go room of its kind (a Sevii Center, Mart or plain house) is a copy of that zone's file under the FireRed name: the same keys, only `zone`, `area` and the doors' `to` and `arrive` differ.

### The dress of one added place (`make_zone.dressed`; until a kind names Let's Go's pieces, a flat floor tile and wall block made by rule, `plain_dress`)
1. In: `zones/<zone>.json` (no `source`) and the dress of its kind: `{"floor": {floor kind: piece uri}, "wall": piece uri}`, each piece one cell wide, cut once from a Let's Go zone.
2. Out: `models/<zone>.json` `pieces`, the same rows a spot's model makes (`model`, `at`, `turn`, `scale`). The place has no model of its own: no `.glb`.
3. Under a made ground, a walk that rock walls in on all sides is drawn as that rock. A shut cell's top is said once, by the made ground: in a town or on a route by the cliff rule below; else a cell of a letter that rises is a flat bank where water on any side lies 0.5 or more under it, else a mass, and a cliff length stands only on the upright sides the made ground has, stretched 0.75 to 2.0 (else the made face shows). A shut cell takes the highest walked level nearest it, counted from the walked cells alone; only one no walk reaches, or a `w` cell, takes the water's. A floor piece in every cell that is not `#`, at its floor kind's piece and the cell's height. A town's or a route's walked cells where FireRed draws a path are the floor kind `path` (`layers/wall_kinds.py` PATHS), Let's Go's soil. A path cell takes the tile whose sides against grass open the soil over the floor's grass by Let's Go's leaf band (made_land.path_tile). An arrow door of an added town or route that no building stands at, and that does not lead to another town or route (that is a path out, left open) and does not lead south (its back would be all that is seen), gets Let's Go's dark doorway (Route 2's) one cell beyond each of its cells, open to the cell (`way`: the door's id). Two stall poles (`walls` 'i') in a row carry a yellow awning cloth over the two rows behind them, made by rule (FireRed's awning).
4. A wall piece in every `#` cell that touches a floor cell by a side; `#` further in is left empty.
5. Water (`~`), ledges, grass and the spots' own things are not the floor's: water the game's, grass and things by their spots as in every zone.
6. A zone with `forms` has, for each, `models/<zone>@<form>.json`: the same pieces laid on that form's cells; the game draws it while the floor script has set that layout.
7. Which of Let's Go's pieces a kind wears is `dress.json`: a cave (Rock Tunnel's floor and rock wall), a room (Pallet's house floor and wall), a route and a town (Route 1's grass and one of its trees), the Safari (the park's grass and one of its trees). A kind with `tree` puts in each wall cell of step 3, in place of the block, one tree: the first trunk of that material in the zone's merged forest with the crown about it, shrunk to 1.5 cells and set on the ground (`one_tree`). In a town or a route, each door that leads into a room (entered from the south) has a building of its kind, cut whole from a Let's Go town (`buildings` of dress.json: Pallet's house; Pewter's Center, Mart and gym, the gym's for any hall), its door leaf with it, no tree stands in the cells it covers (`made_buildings`). Where Let's Go's building would stand on a walked cell or a way (`fit`), its door moves to the far edge of FireRed's door cell, and then it shrinks (down to 0.6), until it stands on none.
To check in the game's code (seat of the game): that a zone with no `models/<zone>.glb` is drawn from its pieces.

**Past an open edge** (`border`, added places under the open sky: towns, routes, woods, and a crag's summit): four letters for FireRed's 2 x 2 border block, as the walls' letters plus `~` water and `.` ground. Every cell past the edge that no joined place lies beside takes `border[(x & 1) + 2 * (z & 1)]`, stands at its edge cell's height and is dressed as a shut cell of that letter (`skirt.past`, 22 cells; 6 to the south).

**The made ground** (`made_ground.py`): on an added town, route or cave the floor, the lids of rock and every side between two heights are one made model per donor (`pieces/`), by the cell table: a face over every half cell, a flight of stairs a slope of the ground, a closed wall wherever two heights differ. Sand, plank, mountain rock and ice wear the material under the donor's own cells of that floor kind, else dress.json `ground_from`'s; where Let's Go has no ice sheet, ice is made by rule (`made_ice.py`), the same in both dresses, never a tint of another surface, with a frost strip along its outline; it is named in a line. Let's Go's trees and things stand on it, and in a cave its cut lengths; a cut stands only where its cliff is within a quarter of the side's height, stretched to it. An added place's `grass` cells each stand Let's Go's clump; a wood (`walls` 't') stands a tree on every cell of it, but in a forest of one material (dress.json: trunk and crown the same; the dress holds `wall_big`) a fir stands by the cell's room, the steps to the nearest cell that is no tree: a fir 3.5 cells wide where the room is 2 or more, no two side by side, and one 1.5 wide on every other tree cell with no big trunk within one cell (`forest_rooms`; the tree is a trunk with every leaf cluster nearest to it, `whole_tree`). No fir stands in the 4 cells south of a walked cell (`TREES_BACK`), where it would hide him from the camera; those cells wear the forest's own grass clump and shade card (dress.json `cover`), and stay shut. A ladder down stands Let's Go's ladder in a pit one cell deep in its cell's north half; one that only goes up (`ladder_up`) stands it on the floor; a pit a floor hole, and each thin-ice cell two `shown` rows (`shown_when` [{"cell", "ice": cracked | broken}]; whole is the sheet itself). A Brilliant Diamond dress lays its floor picture, the made ice and a room's props on the same laid ground (furniture cells floored, a stair down open) and draws no wall and no top: the first dress's wall pieces (`dress`: "wall") stay. An added room's outline is walls by rule (`made_rooms.py`): the donor wall's own height (else 3.0) north, east and west, a sill to the south (`room_pitch`), and black flat at the walls' top out past the room, 0.3 under the floor to the south (`bm_combg*`); a lift wears the wall of the room behind its door, the nearest Let's Go has. In a cave, a face that would draw a cut more than 1.25 times its height takes the cut's raised one (`made_edges.raised`): its whole course alone, with the lip and the grass at its foot at their own size and only the rock between them drawn longer, so no lip reads as a row of long teeth. In the Icefall places the floor is snow made by rule (`made_ice.snow_picture`): FireRed draws it icy though only its thin cells behave as ice, and the bluer sheet is seen on it.

**The fourth wall** (BUG-5e1a7c5d; `fourth_wall.py`, `made_rooms.fourth`): a room or gate house with no sky and no water to the south gets, south of its floor, a wall of its own side wall's plain stretch (or its own walls by rule), the side walls carried on to it, a dark doorway of door height at each south way out, and black above and behind. Every material of it ends `_fourthwall`: the game draws none of it for an eye behind it; it is no solid to the maker's rules or the game's.

**The cliff rule of a town or a route.** Rock is the side of a height step, never a block on a cell. A flight climbs half a cell for each cell of its length; a shut stair cell past a way out is such a flight too: its heights and the level behind it are written with the zone (`world/added_cells.py`), and nothing stands on it; a ledge stays half a cell, land half over its water plus 0.31. Rock nobody walks has two forms (the zone's `tops`, `T` on a top cell: a tile FireRed all but never draws beside a walked or water cell, `wall_kinds.tops`). A TOP cell is flat, and all top cells that touch stand at one height, a course over the highest walk nearest them, wearing the floor's rock. Every other rock cell is a FACE, flat like a top: counted outward through rock from the walked cells and the tops together, a ring at a time, it takes the height of the nearest of them, the higher on a tie, and wears that ground (a top's is the bare rock); water is no source (`made_ground.rock_field`). A face a walk touches does not lie level with that walk unless its own drop shows it (`made_ground.clear_of_walks`): from the walk straight across it, on through the faces level with it, higher rock or higher ground under a wood, a fence or a house raises the whole run to it; with nothing higher behind one cell alone it stands a kerb over its walk, unless a walk at least 0.2 lower, a fall or water shows it. A boulder's cell and its sand lane as FireRed writes them, a spot, a door, a flight and a fall are never taken. So every change of height is one banded side on one line, each with its own lip along its top and fringe along its foot. A patch of faces with no top beside it and one height all round (the water's land counted) stands half a course over that. Past an open edge the edge cell's built height is carried on. A side whose high cell is rock leans back, and a line of the ground is moved only at right angles to itself and by one amount along its whole run: sides on one line, facing one way, end to end under one flat lean half the run's greatest height (at most half a cell), so the crest is one straight line, and beside a fall or a flight they all go down to the run's lowest foot with the slope carried under them (`runs_of`). A flat's corner moves only for its own drops (walked ground that drops upright keeps its line, the rock beside it turning square with a closed end); where three heights meet, the hip runs to the lowest foot and the lower face runs half a cell on under the higher side. No point of the land is moved for water: each wet side has its own level strip out to the wall's line, wearing the ground above it (`shore_strips`); two sides of different courses on one upright line leave it straight and take each other's row points. Each side is part of the made ground's own mesh, wearing Let's Go's cliff material (dress.json `cliffs`, by the ground on top, then the place and FireRed's tileset, `cliff_sets`) by Let's Go's own rows (`made_edges.profile`): the side's leaning face is divided into the rows of a whole course for each cell of height and a half course for a last half (`made_ground.banded`), each row at its own height and way back, two faces that share an end sharing every row point. A side's rows pass through every point its upright line bends at, and leave the line only where two sides share it whole; a wall in water stands upright. Each row carries the donor's picture coordinates, fringe and colour; along the side they run on by the place, so lengths of one run carry one picture. Water has three forms of bank (`made_ground.faces`): a side less than half a cell over the land's level is a low shore (a water wall to the land's level and a level strip out to the wall's line); half a cell or more over it is a cliff in water, one face from its crest to the bed on the wall's line with no ledge; a pier's planks stand on their own wood, an edge face at the deck and a face to the bed, with no wall of the ground under them. Two added places that join meet level: where walked cells face each other across a join at different heights, the lower place's land at that seam is lifted (`added_cells.levelled`); heights only place the walker, walking is by the cells. Over water the face up to the land's height wears the wall's rows. No cut piece stands on a side; a flight's cells alone wear Cerulean's stone stair, its width cut to the flight's (`stair_pieces`).


**Falls, tall sides, inside corners, sand** (towns and routes):
- A fall is no shore: each pool takes its level from its land, and the fall is one slope of water from the upper pool to the lower (`added_cells.table`, `made_ground.surface`).
- Over water the ground and its shore face reach the upright wall, 0.2 cells out from the cell's line.
- A step with sand on top wears the bare rock's rows and the sand's wall: Let's Go has no sand cliff.
- A course's stored normal points up by 0.6 at most (`COURSE_UP`): flatter, the piece writer gives its top band the ground's picture at an inside corner.
- Water that touches no edge of the zone is a pool: all its walls wear one row, that of most of its wet sides (sand loses a tie).

**A made cave's walls** (design 12-25) are the sides of the made ground itself, worn by the course of the cave's own rock (`cliff001_01`, rows `CLIFF_ROWS['cave']`): the kind by FireRed's tileset (`cave_sets`). A shut cell stands one course 1 step from a walked cell, two at 2 and 3, three from 4 on (`COURSES`), and the top goes on past the grid (`skirt.BORDER_REACH`). A side is a slope from its foot on the cell's line to a crest half a cell in (upright at a door); corners and stubs are folds that come to points (`slope_sides`); the picture runs by (x - z) of each line's foot, so two faces read one value where they meet. A hot spring's water and foam run in under the slope. Three steps and more from any walk, one shut cell in five carries one of the kind's boulders (`top_rocks`). Such a cave stands no cuts of its rock. A flight of steps is a slope of the floor.

**A wall of ours** (design 12-25, cave made walls): a goal a boulder already reaches opens no wall (`boulders.place_goals`). A box of ours (`dress_wall`) wears no cliff or rock blend. In a cave a `wall` row is no box: one of the family's own boulders a cell (dress.json `lone`).
Where the donor gives no course (the maker writes the line), the wall is the plain slope with the cut course standing on its back line: a cut is a box, only what looks out of the wall, from the crest's line to 0.1 in front of the foot's; nothing is squeezed.

A thing moored on the water (4 cells wide or more: the S.S. Anne) stands `DRAFT` deep in it, against its pier.

## Recipe rows (installer/recipes/letsgo_world): what a player's next Setup makes again

A player's second Setup keeps every place it made: each has a record (`.made/<zone>.json`), and the maker takes it as it is unless its zone
file, what the layers ask of it, or `make_zone.MADE` changed. A release that changes what some places look like adds one row:

| `areas` | What the player's update makes |
|---|---|
| `["road001", "town001"]` | those places, and whatever differs by zone file or layers |
| `"all"` | whatever differs by zone file or layers |
| `"none"` | nothing: only a new install is different |

A change of one rule (a wall, an edge, a thing) that the zone files do not carry: name the places it shows in. Do not raise `MADE`, which makes
every place again. A row is added only with a change of the files; `id`, `changes`, `gains` and `at` are as in every group's rows. An update
that makes every Let's Go group again (new game files, a first install) makes the world from nothing.
