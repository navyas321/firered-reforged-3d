# The form of a read move (format 1)

One move of one game, as its own game made it, for the battle to play. `moves/lg.py` reads Let's Go's and `moves/bd.py` Brilliant
Diamond's into this one form; `example/move.json` is a made-up one. Nothing here is from either game.

## The file
| key | value |
|---|---|
| `format`, `move` | 1; the game's move number (our number) |
| `game` | `"letsgo"` or `"bdsp"`: whose move it is |
| `rate` | frames a second of every `at` and `to`: 60 (Let's Go), 30 (Brilliant Diamond) |
| `end` | the last frame |
| `steps` | in time order (of one frame, the file's order) |
| `solid`, `premultiplied` | `solid` for both games (Let's Go: its file draws it with blending off): the alpha is taken for 1 (lying over, it is drawn as a solid thing); the picture's colour already carries its alpha |
| `frames_at`, `first_random`, `fps` | a sheet's cells by the file's own curve `[[time, share], ...]` when it is not one straight rise; `[low, high]`: the share each particle starts from; cells a second when the sheet goes by a rate (a falling curve is taken as written: a reading) |
| `trail` | a strip drawn behind each particle: `{life, width, colour, alpha, world, dies, inherit}`: `life` a share of the particle's, `width` of its size, `colour` and `alpha` keys along the strip, `world` its points stay where they were, `dies` it goes with its particle, `inherit` it takes the particle's colour. `lay` "across": the picture's u from side to side and v from head to tail (absent: u along). `facing` "ribbon": turned by the program's formula (absent: flat to the eye). `first` "tail": the picture's top row (its left column where it lies along) is at the tail (absent: the head). `over_life` `{colour, alpha}`: keys over the particle's life, the whole strip's at its age. `scale` `[u, v]`: the share of the picture the strip shows, about its middle. `width_random`: the share of `width` a particle's strip may be narrower by. `join` "particles": one strip for the emitter, through its live particles, oldest first, each point as wide and as coloured as its particle. The strip keeps its emitter's second colour and combine. Let's Go: a plugin part EP02 or EP03 is read as one (a reading), and a move with one (`trail_part`) keeps our look until its length and width are settled |
| `draw` `own`, a trail's `alpha` (Let's Go) | For the kinds that are on: `own` (0x8aa 3, a card in its emitter's plane; a number with no row is only said as `stand <n>`) and `trail` (the part's alpha at the strip's head and tail; `square_ends` passes an end the strip fades to nothing) |
| `said`, `pictures` | Let's Go, between `made.merge` and `made.lay` only, for the kinds that are on (`channel`, `join`): the block's channel and join numbers under Brilliant Diamond's names, and the second and third picture by slot. `lay` bakes them into `picture` and takes both keys away; a mesh whose pictures slide apart cannot be joined into one: the player joins their colours and alphas (`picture.second.colour_join`, `picture.second.join`). A flat card that the joined pictures would leave with a straight edge keeps its picture as without the join |
| `unread` | `{"code", "count", "frames"}`: what the game has there and the reader does not know, by its opcode or command name |
| `counts` | `{"read", "likely", "unread"}`: `likely` = read under a name that is the best one, not a sure one |

A reader passes over keys and kinds it does not know.

## A step
`{"at": frame, "to": frame, "do": kind, ...}`. `at` = `to`: it happens at once; else it runs that long.

- `who`: 0 the user, 1 its target; other numbers as the game has them.
- `user`: 0 or 1, the step plays only when the player's side (0) or the foe's (1) uses the move; none: always. Brilliant Diamond's group option 1 (values 1 and 2; others are not read).
- `ease`: the game's own number of how a change runs from `at` to `to` (0 at once or even; which curve the others are is not known).
- `node`: the game's own number of the place on a Pokemon (the player takes the model's own point for 2 its shoot locator, never the mouth (the second locator while the move asks the user's second special clip), 3 the waist, 4
  the head (Let's Go: the point over the head, `EffOverHead01`, where the model names one), 5 its front, 7 the eyes, 8 the mouth, 9 to 14 horn, tail, hands and feet, 15 its middle: Brilliant Diamond's `SEQ_DEF_NODE`
  names, each where the model holds that bone; 2 is its SHOOT, 6 its FACE, the head's middle). `pos`, `offset`, `look`: `[x, y, z]` in the game's units (both games
  write the same scale). `rate`: per cent.
- `handle`: ties a particle's or a model's steps to it, within this move.
- `variant`: Let's Go gives some steps twice at one frame with two numbers (112 and 113, 110 and 111, 20 and 21, 10 and 13). A player takes
  A `model_light` pair is the other way round: 21 plays, and its way is placed as the shot is (x on the camera's side).
  the lower number (of two cameras numbered 112 and 113, the nearer: see below). What makes Let's Go take the other is not in the files.
  A move with a track 10 plays it alone (13, 113 and 114 are its farther standing places, and 112 another of the choice): the maker drops them.
- A key the game's record does not give is left out.

| `do` | keys | what |
|---|---|---|
| `attack_motion` | who, motion | the Pokemon's own attack clip; `motion` is the kind of attack (30 to 42), the same in both games |
| `motion` | who, motion | any clip by number (16 hurt, 0 wait; 8 of the user is its run, a reading: until the last of its moves from there ends) |
| `motion_speed` | who, speed | the clip's speed |
| `move_to` | who, toward, node, offset, rate, ease, `axes` | the body travels to a place measured from a Pokemon. `axes` (Brilliant Diamond's `enableElem`; Let's Go: words 12 to 14): three switches for x, y and z, said only where one is off; the body keeps where it is on that axis, so a jump is one step along the ground and one up |
| `move_pos` | who, pos, ease | the body travels to a spot |
| `move_back`, `move_back_all` | who, ease | back to its place |
| `turn_to` | who, toward, ease | turns to face, by its ease number (Let's Go: word 4, the values its ease numbers take; Brilliant Diamond: `move`). `turn_special` takes Brilliant Diamond's `move` the same way |
| `turn` | who, rot, relative, ease | turns by angles in degrees: x leans, y turns, z rolls (which way each goes is not read) |
| `turn_special` | who, spot | turns to face a special spot. Spot 1 is taken for the middle of the other side (a reading: the moves that have it, GROWL, ACID, EARTHQUAKE, HEAT WAVE and the like, hit that whole side); Spot 2 is taken to be between the two, as `camera_spot`'s is (a reading): a body turned to it faces as to spot 1. Any other spot's place is not known |
| `scale` | who, scale, relative, ease | the body grows or shrinks |
| `shake` | who, srate, erate, sdec, edec, axis | the body shakes: strength at start and end, how it dies down |
| `visible`, `visible_others`, `visible_all`, `shadow_visible` | who, visible | hidden and shown |
| `float` | who, on | lifted from the ground: while on, `move_to` and `move_pos` take their height too (a reading) |
| `tint` | who, colour_from, power_from, colour_to, power_to | the body's colour |
| `knock_back` | who | the target is knocked back |
| `gauge`, `gauges` | who, visible | the HP bars hidden and shown |
| `damage` | who | the moment the HP bar moves |
| `trainers` | visible | the trainers hidden and shown (Brilliant Diamond's `TrainerDisp` names one place; taken for all, a reading) |
| `camera_to` | who, node, pos, look, fov, rate, ease, `by_size` | the camera goes to a place measured from a Pokemon, looking at `look` from the same. `by_size` 1 (Let's Go, word 11): `pos` and `look` are times the body's battle size as we draw it: our drawn height times `battle_m` over `battle_drawn_m`, the height alone where a kind lacks a figure (a reading that one picture fits). Without it, a shot placed by one Pokemon in a Let's Go file is times our drawn height over Let's Go's battle height for that Pokemon (as is a `camera_spot` of spot 0 or 1). A `fov` of 0 is 34.5 degrees |
| `camera_look_at` | `who`, ease | the camera keeps its place and lens; its look point glides to the middle of that Pokemon and holds until the next camera step. Let's Go's 0x29, Brilliant Diamond's `CameraRotatePosPoke` (a reading: seen in one clip of a third game) |
| `particle_spot` | handle, `spot`, pos, ease | the particle set stands at a spot as `camera_spot`'s: 0 the user's on the ground, 1 the target's, 2 between them; x to the side, y up, z the way that one faces. Brilliant Diamond's `ParticleMoveSpecialPos` |
| `camera_spot` | `spot`, pos, look, fov, ease | a `camera_to` measured from a standing place instead of a Pokemon's point: `spot` 0 the user's on the ground, 1 the target's, 2 between them; x to the side, y up, z toward the opponent, the move's centimetres, not scaled by size. Let's Go's 0x25, Brilliant Diamond's `CameraMoveSpecialPos` (spot 0 seen; 1 and 2 a reading). A `fov` of 0 is 34.5 degrees |
| `camera_pan` | `angle`, ease | the view that stands is turned about the camera's own place by `angle` degrees about the upright, toward the side its target stands on, until the next camera step. Brilliant Diamond's `CameraRotatePos` (a reading) |
| `camera_orbit` | `angle`, ease | the camera goes round the point it looks at by `angle` degrees about the upright, at the same distance and height. Brilliant Diamond's `CameraRotateTrg` (read from the files, not seen) |
| `camera_pos` | pos, look, fov, ease, relative | the camera goes to a spot; `relative` with no shot before it: an offset on the battle's own view, in that view's axes (x to its right, y up, z away from what it looks at; a reading). Every step starts from the view as it is drawn. A `fov` of 0 keeps the lens of the view it is laid on |
| `camera_reset` | ease, all | back to the battle's view |
| `camera_shake` | srate, erate, dec, axis, who | the camera shakes |
| `camera_twist` | twist | the camera rolls |
| `camera_file` | file | Let's Go: a camera file of its own starts; what it holds is not read |
| `stencil` | on | Brilliant Diamond: empty in the game's own program; nothing is done by it |
| `screen_colour`, `screen_colour_on` | colour, alpha; visible | a colour behind the Pokemon |
| `feedback_on`, `feedback` | visible; weight, zoom, turn, bright, contrast, saturation, hue, way | the screen's feedback (Brilliant Diamond's alone): the last picture kept and laid over the new one, `weight` of it, at `zoom` of its size, turned by `turn`, its colour changed; `way` (the file's `move`, 0 to 9) is not understood. Drawn by `src/feedback.rs` (moves/FEEDBACK.md) |
| `fade_in`, `fade_out` | type; colour, alpha | the whole screen |
| `particle` | handle, file, `ahead`, `draw_type` | a particle file starts and runs to `to`; `ahead` frames of it have already run when it starts (Let's Go, a reading); `draw_type` 1: on the screen, before the lens, over the Pokemon and after the standing glow (2: by what places it, and on the screen behind the Pokemon; absent: in the world). One drawn on the screen is seen through a lens of 30 degrees whatever the shot's (Let's Go's `Cmn_ScreenPasteCAM`) |
| `particle_auto_turn` | handle, on | while on, the emitter faces the way it is travelling (a reading of "auto rotate"). Brilliant Diamond's `ParticleSetAutoRotate`. Let's Go's 0x47 is A READING: one word, 1, where Brilliant Diamond's same move has that command (ABSORB, FLASH) |
| `particle_stop` | handle | the particle fires no more; what it has fired lives out its life (until the particle's `to`). Brilliant Diamond's `ParticleStop`. Let's Go's 0x37 is A READING until a look in a video names it: it has no words, and it stands on the track of a particle that is running (321 times inside its frames, never before them) |
| `particle_place` | handle, who, node, pos, rate, ease, `by_size` | where it stands or travels to. `by_size` 1 (word 7, a model's place too): `pos` and the set's scale are times the same figure as a sized shot (`camera_to`), however large. A shot and a place record naming one Pokemon, point and frame hang on one place, taken at that frame (D-2347). With no `by_size`, in a Let's Go file, both are times our drawn height over the height Let's Go's battle draws that Pokemon (`battle_drawn_m`); a model's place too. `ease` is word 11, the travel's easing. The record's words, named by Brilliant Diamond's files of the same moves: 0 side, 1 point, 2 to 4 pos, 5 rate, 6 isFlip (not read), 7 isScale (`by_size`), 8 isRot, 9 isRotPos, 10 forceUpdate, 11 move (the easing), 12 to 14 the three axes. `axes`: as `move_to` says it; an axis that is off keeps the set's place on it (none before: the battle's middle across and along, the ground under the body in height); a model's place too |
| `particle_move` | handle, pos, relative, ease | to a position: on from where it stands (`relative`), else in the field. Brilliant Diamond's `ParticleMovePosition`; Let's Go's 0x39 is taken for its twin by its layout, that of `model_move` (likely) |
| `particle_scale`, `particle_turn` | handle, scale or rot, relative, ease | |
| `particle_turn_offset` | handle, rot, relative, ease | degrees added to the set's turn, from the offset before it, over the step's span (a reading) |
| `particle_turn_to`, `particle_follow`, `particle_shake` | handle and as above | it faces, follows, shakes. A `particle_follow` also carries `whom` (0 the user, 1 the target): a set with no place of its own stands at that one's point `node`, `offset` beside it |
| `model` | handle, file | an effect model starts |
| `model_place`, `model_move`, `model_scale`, `model_turn`, `model_visible` | handle and as the particle's | A model before the lens is seen through the same lens of 30 degrees |
| `particle_length` | handle, who, node, base | the particle stretched along its length to reach `who`'s node: by that distance over `base` (the game's units). Let's Go's 0x43, `ParticleLengthScale` |
| `particle_to_joint`, `trainer_place` | handle or trainer, `joint`, `frames`; trainer, who, node, pos, rate | Let's Go's 0x3d and 0xa2 (readings): a particle at a trainer's joint, and that trainer placed from the Pokemon. A made event holds `particle_to_point` in their place |
| `particle_lens` | handle, `length`, `ofs` | the particle of that handle stands in the lens's own space (x right, y up, z ahead) at (ofs x, ofs y, length less ofs z) in the move's centimetres, with its own scale and moves on top, from `at` on. Brilliant Diamond's `ParticlCameraAutoRotate` (a reading: a 16 x 9 card at length 17 is the view's own shape). Seen through a lens of 30 degrees whatever the shot's (a reading for Brilliant Diamond) |
| `particle_to_point` | handle, `point`, `waist`, `frames` | the particle at the subject's place plus `point` (in its own facing), its height a trainer's waist where `waist` is 1; it gets there over `frames` |
| `particle_to_model`, `particle_follow_model` | handle, `model`, `on_pos`, `on_turn`, `on_scale`, `offset` | it goes to a model; it moves with a model (`model` -1: the model lets it go, and it stays where it then was). A `particle_follow_model` with `on_turn` also carries `point_turn` where its point turns: the point's turn in the model (x y z w), a frame a place from the step's start |
| `model_to_model`, `model_follow_model` | handle, `model`, `on_pos`, `on_turn`, `on_scale`, `offset` | a model the same way: it goes to another model; it moves with another model, which need not be drawn |
| `screen_correct`, `screen_correct_on` | `inversion`; `visible` | the screen's colours turned over by that share, while it is on |
| `model_speed` | handle, `speed` | the model's own motion plays this many times as fast (a reading) |
| `away` | who, visible | that Pokemon is unseen from this step on (0), also between a two-turn move's turns, or seen again (1). Let's Go's 0xb9, Brilliant Diamond's `SpecialTameVisible` |
| `model_follow` | handle, `on`, `who`, `node`, `offset` | the model goes with that Pokemon's point, `offset` beside it, while `on` is 1; at 0 it is let go and stays (likely: named by its twin, `particle_follow`) |
| `model_turn_to` | handle, `toward`, `node`, `degrees`, `vertical`, `ease` | the model turns to face that Pokemon's point from where it stands at this step, plus `degrees`; `vertical` 1: it tips up or down to it too. The turn is taken once and kept (a reading). Brilliant Diamond's `ModelRotatePoke` |
| `model_light` | handle, `dir` | the direction a model is lit from |
| `model_config` | handle, file | which animation settings the model uses; its own, named as the model is made, is what its .glb does already |
| `trainer_seen` | trainer, visible | one trainer by its number (0 and 2 the user's side, 1 and 3 the other: a reading), seen or not; seen again at the move's end. Let's Go's 0xa6; 4 is not read |\n| `trainers_other` | visible | the trainer of the side that is not the user's is seen or not. Brilliant Diamond's `TrainerDispOther` |
| `field_fog` | visible, reset, sub_camera | the scene's distance fog is not drawn (visible 0), or is the scene's own again (reset); its own at the move's end. Brilliant Diamond's `EffFogFlg`; `sub_camera` is kept, not acted on |
| `particle_colour` | handle, colour, alpha, reset | that set's particles are multiplied by the colour, over the step's frames; `reset` brings back their own. Brilliant Diamond's `ParticleColorChange`, empty in its program: nothing is done in its own moves |
| `model_delete` | handle | the end of a model made in one frame: its `model` step stands until here. Brilliant Diamond's `ModelDelete` |
| `model_spot` | handle, `spot`, pos, ease | the model stands at a spot as `particle_spot`'s. Brilliant Diamond's `ModelMoveSpecialPos` |
| `clip_slot` | who, index, clip_start, clip_frames | a body plays the clip in that slot of its model's animation player: 5 the attack, 8 the special attack; other slots and a clip begun part way are not played (Brilliant Diamond's `DprPokemonMotionIndex`) |
| `model_shake` | handle, srate, erate, sdec, edec, axis | the model is moved off its place by a wave: the size at start and end, the files' units; the wave goes from `sdec` to `edec` turns over the step (0 to 0.5: one arch); `axis` 0 sideways, 1 up and down (Brilliant Diamond's `ModelSpMoveShake`). `particle_shake` reads the same |
| `model_state`, `model_clip` | handle, file or state or index | which animation it plays; a state is a motion named after the model, held in its .glb (`states`: model to motions, in the .glb's order). Brilliant Diamond's `model_state` is empty in its program: nothing is done in its own moves |
| `cry` | who | the Pokemon's voice, its cry (Let's Go's 0x74, likely) |
| `model_light` | handle, dir | the way the light on that effect model travels, in the move's own frame; two of one frame: the main one and a second (a reading); all nothing: the scene's own light again |
| `tint_particles` | colour, alpha, reset | every particle of the move is multiplied by it from that step, gliding over its frames; `reset`: back to none (a reading) |
| `shadow_visible` | who, visible | whether that Pokemon casts its shadow |
| `blur_on`, `blur` | visible; pos, weight, samples | the picture smeared out from `pos` (0 to 1, from the bottom left): Brilliant Diamond's radial blur (a reading) |
| `weather` | weather | Brilliant Diamond's weather sequences: the weather that stands from the step (1 sun, 2 rain, 3 hail, 4 sand; 0: none) |
| `glare` | luminance, threshold, reset | the screen's glow: that strength and threshold from the step until the next, its strength gliding over its frames; `reset`: back to the game's own. The strength is luminance times 0.00126 of added light, raised by 1 / (1 - threshold / 1.5) up to threshold 0.8; the threshold in light; each wider octave 3 times the next narrower one, with Bevy's cut at 0.40 (readings from SOLAR BEAM's strike and HYDRO PUMP's ball). Let's Go's 0x8c (words: reset, luminance, threshold). Where no step stands, a Let's Go move's light past white glows all the same (luminance 6, threshold 1.0, glided over the look's first and last 12 frames; the strength a reading) |
| `background` | visible | the arena behind, hidden: painted black under the move's own screen colour (a reading) |
| `sound` | cue; heard | the game's sound at this frame: a time mark only, the sound itself is not taken. `heard` (Let's Go's 0x78, a reading): whom it is heard from, 0 the user, 1 the target; the game pans the wave to that side |

A particle file of the camera (`_cam` in its name) that no `particle_place` or `particle_follow_model` puts beside a Pokemon stands in
the lens's own space: x right, y up, z ahead of the camera, in the move's centimetres. Its solid card is a tint over the whole view.

A move's file also holds `looks`: for each of its models' .glb, the materials the game draws unshaded, by name (`rim`: the colour added at the edge; `power`; `inner`: added where the surface faces the eye instead). Let's Go's effect shaders with a white shadow colour are these (`made.look_of`); a material not named is drawn as any other model's.

A look's `program` also carries `colour_tracks` (by place among its colours: seconds, r, g, b the model's animation moves them to) and `depth` (the material writes depth). `screen` names, by handle, its pictures stored as screen values (the format's low byte 6): the program reads them as light. An input `uv2` is the model's third set of places (the .glb's `_UV2`); `numbers` holds the first 64.

A material with a highlight table (`HighLightTableTex`) is in `looks` whatever its shadow colour, with `lit`: `shade`, `shade_range` and `shade_table` (none: how squarely the surface faces the light is its shade), `glint`, `glint_range`, `glint_table`, and `last` (added after all). Both tables are read by half of (facing the light) plus half: the shade's at that over its range, the highlight's at that times its range. For such a part `rim` is the edge colour alone and `rim_gain` its strength, held under one. The light is the model's own (`model_light`) while one is on, else the battle's sun (ours). `gloss` (a picture, read at the first picture's places) and `gloss_power`: added where the light mirrored at the surface meets the eye, to that power, times how squarely it faces the light (`SpecularEnable`).


## What the form does not carry yet
- A particle file's own emitters (how its particles are born, move and fade): the step says which file, when, where and how big.
- The sense of `ease` curves, of `node` numbers and of `variant`.

## Particle files
A step `particle` names a file. What the file holds is read into
`{"format": 1, "file": name, "game", "rate", "emitters": [emitter, ...]}` by `moves/lg_particles.py` and `moves/bd_particles.py`.
Frames are the game's (`rate`), lengths the game's units, shares 0 to 1. The two games name their emitters alike. A key the file does
not give, or the reader does not know in that game, is left out.

| key | what |
|---|---|
| `name` | the emitter's name |
| `delay`, `duration` | frames before it starts, frames it goes on firing |
| `count`, `every` | so many particles, again every so many frames while it goes on (0: once) |
| `rate` | Brilliant Diamond: particles a frame, where it fires steadily |
| `travels`, `per_unit` | it fires by the distance it goes; particles a unit (Brilliant Diamond alone gives the spacing) |
| `more_bursts` | Brilliant Diamond: `[[frame, count], ...]` after the first |
| `loop` | Brilliant Diamond: it starts over |
| `plane` | Let's Go's world effects: an `own` card's plane, turned about z, then x, then y, radians, the file's own (a world emitter's `direction` and `tilt` are turned as a move's) |
| `endless` | Let's Go's world effects and moves (byte 0x8a8, a reading): the particle is born once and never dies of its age (a move's ends with its step); what runs over its life starts over each `life` frames |
| `prewarm` | Brilliant Diamond: a looping system starts as if it had played a loop |
| `most` | Brilliant Diamond: the system's own limit of particles alive (none said: 200) |
| `life`, `life_random` | frames a particle lives, and the share a particle may live shorter |
| `size`, `size_random` | `[x, y, z]`, and the share each may fall short |
| `size_over` | Let's Go: `[[frame, x, y, z], ...]` by the emitter's frames since its effect began: a particle born then has that size in place of `size` (a reading: taken at birth) |
| `radius_over` | Let's Go: the birth shape's scale by those frames, `[[frame, x, y, z]]`: at birth, times `radius` |
| `scale_over` | Let's Go: the emitter's own scale by those frames, `[[frame, x, y, z]]`: it spreads its particles' places, not their sizes |
| `count_over` | Let's Go: how many a firing bears by those frames, `[[frame, count]]`, parts of one carried on |
| `out_over` | Let's Go: `speed` by those frames, `[[frame, speed]]`, at birth |
| `push_over` | Let's Go: `push` by those frames, `[[frame, push]]`, at birth |
| `own_colour` | Let's Go: the emitter's first colour by those frames, `[[frame, r, g, b]]`, times every living particle's |
| `own_alpha` | Let's Go: the emitter's first alpha by those frames, `[[frame, a]]`, times every living particle's |
| `own_colour_2` | Let's Go: the second colour, as `own_colour` |
| `own_alpha_2` | Let's Go: the second alpha, as `own_alpha` |
| `tilt_over` | Let's Go: the emitter's turn by those frames, `[[frame, x, y, z]]` in radians; with it `direction` is the block's own and there is no `tilt` |
| `tilt_frame` | Let's Go: the card or mesh stands in its emitter's frame and turns with `tilt_over` |
| `fall_over` | Let's Go: `fall` by those frames, `[[frame, x, y, z]]`, on every living particle |
| `life_over` | Let's Go: a particle's life by those frames, `[[frame, life]]`, at birth |
| `speed` | units a frame outward from its shape |
| `push`, `direction` | Let's Go: units a frame along `direction` |
| `parts` | the circle in this many equal parts, a particle to each in turn (Let's Go: its circle in equal parts; Brilliant Diamond: arc mode 3, BurstSpread) |
| `parts_pick` | Let's Go: how a particle's part is picked: `chance`, or `next` (each born takes the next); a burst then bears its count alone; none: all parts at once |
| `parts_start` | Let's Go: `chance`: each burst's parts are turned by a chance of their own |
| `parts_scatter` | Let's Go: each particle thrown up to this many radians either way along the circle |
| `outward` | Let's Go: units a frame out from the emitter's upright axis, before its tilt, worn by the drag (a reading) |
| `fall` | `[x, y, z]` units a frame added to the speed each frame (falling, or rising) |
| `fall_whole` | the emitter's own program works the fall out: over the frames as a whole (g t^2/2; with drag its integral), not frame by frame |
| `alpha_test` | a texel whose alpha is at most this is not drawn (the picture program's kill); left out where there is none |
| `drag` | the share of its speed a particle keeps each frame (Let's Go; Brilliant Diamond: its limit of nothing, `1 - dampen`) |
| `damps_all` | Brilliant Diamond: `drag` is of the speed laid on over the life (`velocity`, `radial`) too |
| `spin`, `spin_random`, `spin_drag` | Let's Go: radians a frame, the width of the random part about it, the share kept each frame |
| `spin_across` | a mesh's spin about x and y, `[[a frame, by chance], [the same]]` |
| `spin_keys`, `spin_across_keys`, `..._low` | Brilliant Diamond: a turn over life given as a curve: `[[share of life, share of the spin], ...]` (across: one list for x, one for y, empty where that axis has none); the turn so far is the sum of spin times the curve. `_low`: the lower of two curves, each particle between by its dice |
| `blend` | how the picture is laid on: `over`, `add`, `subtract`, `screen`, `multiply` |
| `bright` | the colour is multiplied by this (Let's Go: likely) |
| `lit_rim` | Let's Go: the emitter's program adds its second colour by the rim: `[from, to, power, strength]`; the factor is (1 - smoothstep(from, to, facing))^power x strength, facing being how squarely the surface is to the eye (made_move.rs `rim_at`) |
| `order` | Brilliant Diamond: the renderer's sorting number; of one file's parts the lower one is drawn over; left out at 0 |
| `picture_power` | Brilliant Diamond: the picture's colour is raised to this before the two colours meet (`_TexRgbPowRef`, a reading from the name) |
| `shape`, `arc` | born in a `point`, on a `circle`, in a `disc`, on a `sphere`, in a `ball`, on a `cylinder`, in a `drum`, on a `box`, in a `block`, on a `line` (`line_z`: Let's Go's, along the emitter's z) or `rectangle` (Brilliant Diamond also `hemisphere`, `cone`, `donut`), a `mesh`, at its `points`; `arc` radians of the round ones, when not the whole way, and `arc_from` the angle it starts at (none: straight ahead); on a `sphere` or `ball` the arc counts where `arc_from` is said, or where `arc_z` is: Brilliant Diamond's, about the shape's own z from +x toward +y ahead of its turn (a reading) |
| `line` | Let's Go's line: [its length, its centre]: -1 from the node on, 0 about it, 1 up to it (none: the radius says the line, as before) |
| `line_parts` | the line in this many equal parts, each particle born takes the next one up (none: each by chance; `parts_pick` "chance": a part by chance). Where the file says one at every part, `count` is the parts' number; `line_less` is the share not born. One part stands at the line's middle |
| `points` | Brilliant Diamond's shape mesh, born at its vertices: each [x, y, z, nx, ny, nz], units from the emitter and the way it flies (radius 1); each particle takes one by chance |
| `angle`, `length`, `hollow`, `tilt` | Brilliant Diamond's `cone`: radians its sides lean from its axis (+z), units it is filled along the axis, the share of the radius in from the edge that is empty, the shape's own turn in radians (z, then x, then y). Let's Go: `tilt` is a move emitter's own turn (0x788), its `direction` turned with it |
| `rotation`, `rotation_random`, `spin` | radians at birth (Let's Go: a card's turn about the line of sight, any size; a mesh's only a half turn, said again as the z pair of its `turn3`), the share it may fall short (Brilliant Diamond), radians a frame |
| `turn_random` | Let's Go: each particle starts turned from its born angle by chance, this many radians wide, either way |
| `radius`, `position_random` | how far about the emitter a particle is born, per axis; and a further scatter |
| `scatter`, `way_out`, `way_random` | Brilliant Diamond: how far along each of the shape's own axes a particle is moved by chance, to either side, turned with the shape; the shares of its way that are straight out from the emitter's middle and a way of its own. Its shapes `ball` (filled), `line_y` (an edge: its way along y) and `block_z` (a box: along z) |
| `follows` | the particles move with the emitter |
| `place_only` | with `follows`: it takes the place of the point it hangs on, not its turn (the file's follow word 2) |
| `distorts`, `bend` | Brilliant Diamond: the material bends what is behind it (`_Distortion` 1): its picture is an offset map, `bend` its strength across and down. Let's Go (byte 0x908 = 1) says `bend` too, the emitter's own strength, with the three keys below; its `picture` is the map and `picture.second` the mask, both as stored. Where the block joins further pictures, `second`'s alpha is their join over 1, its colour the first further picture's, and `picture.scale` the product of their alphas, which scales the shift where it is masked |
| `shift` | Let's Go (byte 0x908 = 2): `picture` is what is seen (the block's second picture) and `picture.second` the map that shifts where it is read, by this strength (shares of the picture read, across and down) times the keys of `bend_over` |
| `bend_over`, `bend_reach`, `bend_masked` | Let's Go: the strength over a life as keys [share, value]; how far the shift reaches (units of the game's world, divided by the part's distance); whether the mask scales the shift as well as being the alpha |
| `mesh` | Brilliant Diamond: each particle is drawn as this mesh (`pos`, `uv`, `tris`), `size` times, lying as the game made it, turned about the upright; its points' own `alpha` and `colour`, where not whole, multiply the particle's |
| `stands` | `view` where the mesh turns with the camera: Brilliant Diamond's renderer says so; Let's Go's stand byte 0x8aa = 1 does (its twins in Brilliant Diamond say Unity's Facing). `way` where Unity aligns the mesh to its velocity: its forward lies along its flight, up kept up, its own turn inside. Else it stands as made, in the world |
| `soft` | the particles thin where the solid scene is closer than this many cells behind them: Let's Go's from its file's fade distance, Brilliant Diamond's material with soft particles its far fade distance |
| `path` | Let's Go: the emitter moves of itself, `[frame, x, y, z]` keys from its start (its `EAET` part, whose frames count from the effect's start: the maker takes the delay off). A move's or a placed effect's emitter that says a place of its own (0x770) has it added to every key |
| `mix` | Brilliant Diamond: the material mixes `colour` and `colour_2` by the picture (`_ColorTextureExpression` 2: the first times the picture plus the second times one less it) |
| `colour`, `colour_2` | `[[time, r, g, b], ...]` over a life (time 0 to 1); values may pass 1 (Let's Go: an emitter without keys has its one `colour` and `alpha` here, at time 0) |
| `alpha`, `alpha_2` | `[[time, a], ...]` |
| `grow` | `[[time, x, y, z], ...]`: the size's share over a life |
| `tint`, `tint_alpha` | Brilliant Diamond: the start colour times the colour over life, over the finished colour (a reading); without custom data the colour over life is `colour` and the tint is the start colour alone |
| (read, not stored) | Brilliant Diamond's primitive colour set to ONE: the particle's colour is left out of the colour (white), its alpha kept; added (PLUS) where the particle is white: one more on each colour (our reading until a frame of the game agrees) |
| `colour_low`, `alpha_low`, `colour_2_low`, `alpha_2_low`, `tint_low`, `tint_alpha_low` | Brilliant Diamond: a colour said as two: each particle takes its own share between these and the keys without `_low`, for its whole life |
| `colour_pick` | each particle takes one colour of the keys (both games) |
| `combine` | Brilliant Diamond: `colour` (the first, the picture white), `picture` (the first times the picture), `mix` (that plus the second times one less the picture), `add` (that plus the second) (the shader's own four, by `_ColorTextureExpression`); Let's Go: the block's own word (0x8f8, the same numbers) for a kind that is switched on (`lg_particles.ON`); until then `mix`, set by `made.lay` on a record with no word, a picture and a second colour that differs. A picture's `linear` says how its numbers are stored, nothing about colours |
| `draw`, `pivot` | when not a billboard (Let's Go: `upright`, `flat`, `stretched` by its own byte; a picture that tiles is shaped by the clamped one laid over it, made into one by `made.lay`): `stretched` (along its flight), `flat` (in the ground plane), `upright` (faces the eye, stays upright), `along` (Let's Go's byte 6: its long side its flight, its width the flight crossed with the emitter's own upright, its turns with it, or with the emitter's z where the flight runs along that upright; never turned to the eye), `mesh`, `none` (no sprite); `pivot` the quad moved by these shares of its size |
| `stretch` | Brilliant Diamond and Let's Go (its word at 0x5f0, byte 0x9da on), `stretched`: `[length, speed]`: its length in its own sizes, and the frames of flight added |
| `places_by_life` | Brilliant Diamond (every part whose controller says a start, a chance or a slide on a picture it wears, `bd_particles.moving_forms`; a part whose pictures join in a way the player has no form for, stays as it was and says `unread: picture scroll`), and a pushed part (`_Distortion` 2): the steps of `places` (`slide`, `times_step`, the first number of `turn`) are per life of the particle, not per frame (a reading). `picture` is what is seen (slot 1), `picture.second` the map that shifts it (slot 0), `picture.third` slot 2; `shift` and `bend_over` as Let's Go's |
| `places_on_sheet` | Brilliant Diamond, a part with `places` on a sheet of cells: `true`: the turn, times, start and slide are laid on the place in the whole sheet, the cell already in it, and run on over the sheet (its particle program) |
| `places` | Let's Go, a card of two pictures where any of them says a place of its own, or of a held move (`made.apart`), and every Brilliant Diamond part whose controller says a start, a chance or a slide (`places_by_life`): each picture's own place, `[first, second, third]` (a shifting card's third picture is `picture.third`, laid by its `mask`, one such place), each with only what is not once and still: `times` across and down, `slide` a frame, `at` the start, `chance` (that much either way, one number a particle r), `copies` (how often the made picture holds the file's: the place is then divided by it, about the first copy's middle), `turn` (radians: a frame, at start, by chance x (1 + r)), `times_step` a frame and `times_chance` x (1 + r) added to `times`. The card's corner is turned by minus the turn before it is laid. A picture is laid about the card's middle and its place is taken away: across = 0.5 + times x (u - 0.5) - (at + chance x (1 - 2r) + slide x age), down the same with v. The second and third pictures are in `picture.second` and `picture.third`, their wraps in `picture.wrap`; nothing is baked into the first |
| `slide` | Let's Go: `[[times across, times down, across a frame, down a frame]]` of the first two pictures, where either lies more than once or moves (a reading). The steps are as the player adds them: the program takes `slide x age` away, so the reader writes the file's numbers negated. A mesh only: it wears the two multiplied (`picture.second`, with both wraps in `picture.wrap`), each laid that often and sliding by its own steps with the particle's age; over, added and screen blends; `picture.second.colour_join` says the same of the colour (`sum`: added with no clip, where the particle's colour is timed by it); `picture.second.join` `add` or `subtract` where the file joins the second picture's alpha that way (the `join` kind), else the alphas are multiplied. A third picture is not worn |
| `slide_chance` | Let's Go: a mesh's pictures' chance, `[[across, down], [across, down]]` in the exported picture's measure: each particle takes its own place that much either way; else absent |
| `erode_points` | Let's Go: `true` where the wearing program multiplies the picture by the point's alpha before it takes the wear off; else absent |
| `slide_at` | Let's Go: a mesh whose program lays a picture about its middle: where each of the two pictures of `slide` starts to be read, `[[across, down], [across, down]]` in the exported picture's measure (a sheet's: in one cell's); else absent (from the corner) |
| `shares` | Let's Go: the place in this file of the first emitter of its set that holds 1 at block byte 0x757; this one draws its chance numbers as that one does, so their particles are born alike. A reading (the kind `born_alike`) |
| `turns_with` | Let's Go: the place in this file of the emitter whose turns by chance this one's particles take too: mesh parts born alike. The grouping is ours (the kind `born_together`) |
| `turn3` | A mesh: the start turn about its own axes (Brilliant Diamond; Let's Go with its emitter's own turn about x and y) `[[x, share], [y, share], [z, share]]` in radians, Unity's own values (turned z, then x, then y; the player mirrors them) |
| `carry` | Brilliant Diamond: a particle left in the world takes this share of its set's own step at its birth, as speed (InheritVelocityModule) |
| `orbit_out` | Let's Go: the spin field's speed outward from its axis, file units a frame. A part with `orbit` is flown frame by frame: the magnet changes its speed, the spin turns its place alone and moves it outward |
| `velocity`, `radial`, `orbit` | Brilliant Diamond: units a frame along the emitter's axes, units a frame out from it, radians a frame about its axes |
| `noise` | Brilliant Diamond: the engine's drifting field (`NoiseModule`): `over`, keys of (share of life, x, y, z) units a frame it pushes along each axis; `frequency`, its cells a unit; `scroll`, cells a frame it moves through itself; `octaves` [layers, strength of each next, fineness of each next] past one layer. The field's shape is ours (a smooth value noise), and that the strength is a speed is a reading |
| `spread` | Let's Go (its word at 0x978), a row with a speed along its direction: degrees by which that speed is thrown about the direction, each particle a way of its own whose cosine to it runs from 1 - angle / 90 to 1, at `push` whole (a reading) |
| `speed_share` | Brilliant Diamond: each particle keeps between this share and the whole of its speed |
| `sheet`, `quarter` | a system read alone, before the maker lays it into `picture`: the cells across and down; `quarter`: the picture's across runs along the quad's length (a stretched particle, a reading) |
| `reversed` | Brilliant Diamond, with `quarter`: the cells count from the far end of the sheet (a reading) |
| `alpha_gain` | Brilliant Diamond, and Let's Go (0x8f9) for a kind that is on: the second colour's alpha multiplies the alpha too (`_AlphaExpression` ComboAMulA0MulA1) |
| `alpha_cut` | Brilliant Diamond, and Let's Go (0x8f9) for a kind that is on: the alpha is twice what the picture's and the particle's together have over 1 (`_AlphaExpression` ComboAMinusOneMinusA0MulTwo; Let's Go's programs: sat(2 (picture + particle) - 2), and where an emitter's program does not work it, it is not cut) |
| `alpha_erode` | Brilliant Diamond, and Let's Go (0x8f9) for a kind that is on: 1 or 4: the alpha is the pictures' less the first colour's (times this), clamped, times the second colour's (`_AlphaExpression` ComboAMinusA0MulA1, ClampComboAMinusA0MulFourMulA1; read from the names and from the keys, whose first alpha grows from 0) |
| `colour` of a mesh | Let's Go: red, green and blue of each point, where the emitter's program multiplies the picture by them |
| `second_places` | Let's Go, a mesh: which of its two pictures (0 `picture`, 1 `picture.second`) its own program reads at the mesh's second set of places (`uv2`) |
| `pivot` (Let's Go) | the card hangs by this share of its size: half the block's words 0x0d0 and 0x0d4 (two Diamond twins) |
| `toward_eye` | Let's Go: the particle is drawn this many units nearer the eye than it stands (negative: farther), along the view |
| `through` | no depth test: laid over whatever stands before it (a camera flash, the jaws of a bite) |
| `inside` | Brilliant Diamond: a mesh whose file cuts the faces toward the eye (`_Cull` 1): only its far side is drawn |
| `near` | Brilliant Diamond: a mesh whose file cuts the faces turned from the eye (`_Cull` 2): only its near side is drawn |
| `size_birth_low` | Brilliant Diamond: with `size_birth`, the lower of a start size's two curves; each particle is between them by its size's chance number |
| `size_by_speed` | Brilliant Diamond: `{range, keys}`, the size times a curve by the particle's speed (`range` in units a frame). Read and not yet played (`size by speed` in `unread`); one number or two are already in `size` |
| `dissolve` | Brilliant Diamond `dissolve_tex01_col_multi`, `combine` "dissolve": `[share of the life, j, k, m]` keys (`_CombinerAnim0_0..7`). With the noise n of the third picture: e1 = floor((2n + j) A0), e2 = floor((2n + 1) A0), each held to 0..1 (steps, not slopes; design/giga-impact-light-design-1231.md), and no soft fade; colour = C0 (k + (1 - k) T0 T1) + C1 A1 e2 (1 - e1); alpha = T0.a e2 own m. C0, A0 are the first colour and alpha (A0 is not faded), C1, A1 the second, own the particle's alpha with every fade. The pictures are the material's three, each with its place |
| (to draw) `dissolve_tex01_alpha_multi` | PERISH SONG's notes (195, two moves, five emitters). Read from variant 6031, not drawn yet: colour = C0 T0 T1 + C1 A1 e2 (1 - e1) (no k: the second key is not read); alpha = T0.a T1.a e2 own m (both pictures' alphas); e1, e2, N as `dissolve`. Steps: the maker writes `dissolve` keys with k 0 and a word for the two alphas; the player's arm takes `one.a * two.a` under that word; a unit test of each half |
| `combiner` | Brilliant Diamond: the material's combiner, by its keyword's name; it keeps the move's look until it has a drawing. A dissolve whose material has keys is drawn by a stand-in: its picture wears away (`alpha_erode`), as much as the second key has fallen or, where it does not fall, by the reader's own curve, and the second colour draws the dark parts |
| `play`, `first` | how a sheet's cells are played when not once through: `held` (the cell `first`), `random` (one cell a particle); Let's Go also `clamp` and `loop` (a table by `every` frames a cell, the last then held or round again) with `every`, and `among` with `random` |
| `unread` | the names of what the file says and the reader does not read. The move keeps our look for `colour state` (a colour record of an unknown state, or a number without end; "not a number" is read as 0, a reading), `combine`, `blend pair`, `render mode`, `sheet grid`, `fresnel`, `sub-emitter`, `trail`, `primitive colour`, `primitive alpha`, `alpha expression`, `picture channel` (a channel number past the known ones), `combiner <name>` and `keyword <name>` (a material keyword the reader has no row for); the others are only said |
| `ground` | Let's Go's stop on a plane (`FCOL`): `{at, keep, hits, slide, kind, world}`: the plane is `at` record units over the battle floor (`world`) or over the emitter's own point; a particle coming down on it bounces (its upright way turned over times `keep`, its level ways times `slide`) until `hits` are spent, or rests at the first hit (`kind` 1), and lies there to the end of its life |
| `floor` | a particle of this emitter ends where it comes down on this height (record units from the effect's root): one level plane that takes its whole life (Brilliant Diamond's collision) |
| `bounce` | with `floor`: `[speed kept, life lost]`: a particle that comes down on the floor does not end there. It hops once by that share of the speed it came down with, then lies (it keeps its way along the floor), and each time it meets the floor it loses that share of its life (lying: every frame). Brilliant Diamond's collision with one level plane |
| `born_of` | a child emitter: `{emitter, at, inherit, hit}` (`hit`: born only where the parent's particle ends on its `floor`): its parent's place in the list, the share of each parent particle's life at which this one starts from it (0 as it is born, 1 as it dies), and what it takes over then (`rotation`, `colour` with its alpha (Let's Go: the maker writes the parent's colour into the child's record IN PLACE of the child's own and lists no `colour`), `size`: it grows with the parent's as that stands at its birth, and Let's Go's file then has the maker write its own `size` from the parent's); its own delay, count, `every` and bursts run from there, at where that particle then is. Let's Go: the start share and what it takes over are readings, and it goes on as long as the parent particle lives, unless it is marked once (then for its own Duration); its own movement keys (`path`) count from the frame the parent's particle bears it; a child of such a child is born from that one's particles in turn (two generations, no more) |

The pictures and their sheet of cells are read by `lg_particle.py` (Let's Go).

### Not read yet, and what that looks like in play
| what | game | in play |
|---|---|---|
| drag | Brilliant Diamond | sparks keep their speed |
| the angle all particles of an emitter start with | Let's Go | a picture meant to lean stands straight |
| turning over a life | Brilliant Diamond: only its largest, no range | all turn alike |
| a cylinder's height, a hollow ball's or disc's thickness | both | a little thicker or thinner a cloud |
| the shader's second and third picture, and distortion | both | no moving grain in flames, no heat shimmer |
| the extra blocks of an emitter (random forces, pulls, fields: FRND, FMAG, FSPN's third number, ...) | Let's Go | less jitter and swirl |
| child emitters and emitters that start on another's particles | both | trails of sparks behind sparks are missing |
| spacing of an emitter that fires as it travels | Let's Go | a trail may be thinner or thicker than the game's |
| particles drawn as meshes | both | a flat picture where the game throws a solid shape |

### `variant`: what the files show (12-23)
Let's Go's pairs are (112,113), (110,111), (20,21), (10,13), (22,23); records of every kind carry them, not cameras alone. In
(112,113), 188 pairs: 80 identical, 51 `camera_to`. Of those 51, the second differs in: pos z 37, pos x 32, pos y 17, look y 13,
look z 13, fov 7, look x 5, node 4, ease 3, to 2; it stands nearer in 26, farther in 12, as far in 13; lower in 11, higher in 6;
it is never mirrored as a rule (same side of x in all 51). No field of a record says which plays: the choice is the game's code's.
A move that holds a track 10 plays it alone, picked in the maker (13, 113 and 114 are its farther standing places). The player takes the lower, but of two cameras numbered 112 and 113 the nearer one: a stand-in. One shot of Let's Go's film (Jump
Kick) fits the near camera; against it, Brilliant Diamond's camera of the same move matched 112 more often than 113. Of the game's 354 moves,
22 hold such camera pairs: 113 is the nearer in 14, the farther in 7, both ways in 1.

What the files do say: (20,21) is mirrored (angles and places with their signs turned; one particle file of 21 is the 20 one's
name with `_Reverse`), and moves hold 20/21 beside 110 to 113, so the side is the pair (20,21) and the hundreds are not the side.
Reading, off until `'side'` is in `lg.CONFIRMED`: 20 plays when the player's side uses the move, 21 when the foe's does (`user` 0
and 1 on the steps, in place of `variant`). (110,111) stand mostly on whom the user is (`who` 0), (112,113) mostly on the
target (`who` 1), and neither mirrors: a thing of the Pokemon shown (its size is the likeliest) that no field of the record names
and whose direction the files do not settle: the second stands nearer about twice as often as farther, not always.

Since D-2063 (12-28) the maker keeps of each such pair the far camera alone (`far_cameras`), a reading from Let's Go's films.

## The ball's light (events.py)

Five made files by name, `made/ee410.json` (the player's send-out), `ee420` (a trainer's), `ee630` (in mid battle), `ee610` (the recall)
and `ee620` (the faint): a made move (`move`, `files`, `models`), and beside it
- `marks`, frames at 60 a second read from the file. A send-out: `land` (the ball lands), `appear` (the burst), `shown`, `grown`,
  `ball_gone` (the landed ball's record ends), `cry`. A return: `fall` (the faint alone), `cry`, `unseen`.
- `view`, the two returns: the camera of the file baked as the battle's views are (`fps`, `position`, `rotation`, `fov`, told from
  the Pokemon).
The Pokemon is `who` 0. The throw, the balls, the sounds, the cry, the Pokemon's own motions and the two starts' camera are not in
the file: the battle plays them itself.

`signed` (true, on an emitter): its picture's colour may be below nothing, stored as half of it about 128 (colour = (v * 510 - 256) / 255).
An added card of it takes from what is behind where it is below nothing, and the picture is held at nothing after it.

`converge` (Let's Go, the field `FCOV`): the share of its way to its emitter's middle a particle covers each frame; its offset is
multiplied by (1 - converge) to the power of its age.

`flicker` (Let's Go): {`depth`, `cycle`, `chance`, `start`, `wave` "cosine" | "saw" | "square", `size`, `alpha`}. With p = (age + `start`) /
`cycle` + the particle's own chance number x `chance`, the factor is 1 - depth x (0.5 + 0.5 cos 2 pi p), |1 - depth x frac p| or
(|1 - depth| while frac p < 0.5, else 1); it multiplies the particle's size where `size`, its alpha where `alpha`.
