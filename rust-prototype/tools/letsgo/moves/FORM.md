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
| `unread` | `{"code", "count", "frames"}`: what the game has there and the reader does not know, by its opcode or command name |
| `counts` | `{"read", "likely", "unread"}`: `likely` = read under a name that is the best one, not a sure one |

A reader passes over keys and kinds it does not know.

## A step
`{"at": frame, "to": frame, "do": kind, ...}`. `at` = `to`: it happens at once; else it runs that long.

- `who`: 0 the user, 1 its target; other numbers as the game has them.
- `ease`: the game's own number of how a change runs from `at` to `to` (0 at once or even; which curve the others are is not known).
- `node`: the game's own number of the place on a Pokemon. `pos`, `offset`, `look`: `[x, y, z]` in the game's units (both games
  write the same scale). `rate`: per cent.
- `handle`: ties a particle's or a model's steps to it, within this move.
- `variant`: Let's Go gives some steps twice at one frame with two numbers (112, 113); which setting each is for is not known.
- A key the game's record does not give is left out.

| `do` | keys | what |
|---|---|---|
| `attack_motion` | who, motion | the Pokemon's own attack clip; `motion` is the kind of attack (30 to 42), the same in both games |
| `motion` | who, motion | any clip by number (16 hurt, 0 wait) |
| `motion_speed` | who, speed | the clip's speed |
| `move_to` | who, toward, node, offset, rate, ease | the body travels to a place measured from a Pokemon |
| `move_pos` | who, pos, ease | the body travels to a spot |
| `move_back`, `move_back_all` | who, ease | back to its place |
| `turn_to` | who, toward | turns to face |
| `turn` | who, rot, relative, ease | turns by angles |
| `turn_special` | | a turn whose numbers are not read |
| `scale` | who, scale, relative, ease | the body grows or shrinks |
| `shake` | who, srate, erate, sdec, edec, axis | the body shakes: strength at start and end, how it dies down |
| `visible`, `visible_others`, `visible_all`, `shadow_visible` | who, visible | hidden and shown |
| `float` | who, on | lifted from the ground |
| `tint` | who, colour_from, power_from, colour_to, power_to | the body's colour |
| `knock_back` | who | the target is knocked back |
| `gauge`, `gauges` | who, visible | the HP bars hidden and shown |
| `damage` | who | the moment the HP bar moves |
| `trainers` | visible | the trainers hidden and shown |
| `camera_to` | who, node, pos, look, fov, rate, ease | the camera goes to a place measured from a Pokemon, looking at `look` from the same |
| `camera_pos` | pos, look, fov, ease, relative | the camera goes to a spot |
| `camera_reset` | ease, all | back to the battle's view |
| `camera_shake` | srate, erate, dec, axis, who | the camera shakes |
| `camera_twist` | twist | the camera rolls |
| `camera_file` | file | Let's Go: a camera file of its own starts; what it holds is not read |
| `screen_colour`, `screen_colour_on` | colour, alpha; visible | a colour behind the Pokemon |
| `fade_in`, `fade_out` | type; colour, alpha | the whole screen |
| `background` | visible | the battle's background hidden and shown |
| `particle` | handle, file | a particle file starts and runs to `to` |
| `particle_place` | handle, who, node, pos, rate, ease | where it stands or travels to |
| `particle_scale`, `particle_turn` | handle, scale or rot, relative, ease | |
| `particle_turn_to`, `particle_follow`, `particle_shake` | handle and as above | it faces, follows, shakes |
| `model` | handle, file | an effect model starts |
| `model_place`, `model_move`, `model_scale`, `model_turn`, `model_visible` | handle and as the particle's | |
| `model_state`, `model_clip` | handle, file or state or index | which animation it plays |
| `sound` | cue | the game's sound at this frame: a time mark only, the sound itself is not taken |

## What the form does not carry yet
- A particle file's own emitters (how its particles are born, move and fade): the step says which file, when, where and how big.
- The sense of `ease` curves, of `node` numbers and of `variant`.
