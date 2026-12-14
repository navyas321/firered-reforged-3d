# Reading one batch of the map tour

You read ONE batch folder of contact sheets (`batch-NN/`, about 12 maps; `INDEX.md` lists them). Each map has one
sheet, a 3 x 2 grid: top row the views n, e, s, w, bottom row the overhead (top) and the map name. Open every
sheet of the batch. Skip none, and say so if a sheet is missing (INDEX.md marks it MISSING).

This is a 3D rebuild of Pokemon FireRed. Every map should look like a finished place: ground, buildings, water,
people and props all drawn whole, the player's spot on walkable ground.

## What to look for

- Missing door at a warp: a doorway, mat, stairs or ladder where a way in or out should be, and nothing drawn there
  (INDEX.md's "warp gaps" column counts the warps the code found without a marker; check them first).
- Floating parts: a tree, sign, roof, fence, prop or person hanging above the ground or sunk into it.
- Two waters: two water surfaces at different heights, or water drawn over land and again under it.
- Invisible walls: a wall, cliff or building edge where no wall is drawn, or a drawn wall with a gap that should be open.
- Holes: black or sky-coloured gaps in the ground, the walls or the roof.
- Wrong scale: a door too small for the person, a house smaller than its door, a person as tall as a building.
- Flat sky: a view that is one flat colour or only sky, no ground (the world did not draw). Report it even if only one view.
- Anything else plainly wrong: stretched or smeared textures, the wrong tile set, missing floor, text cut off.

Do not report taste (colours you would choose differently) or things FireRed itself lacks.

## How to answer

One line per fault, in exactly this form, and nothing else per fault:

    map | view | fault | where

- `map`: the map id from the sheet (for example `pallet`, `ssanne_1f_corridor`).
- `view`: n, e, s, w, top, or all.
- `fault`: one of `missing-door`, `floating`, `two-waters`, `invisible-wall`, `hole`, `wrong-scale`, `flat-sky`, `other`, then a few words.
- `where`: where in the picture or the map (a cell `x,z` if you can tell it, else words such as "left of the door").

Example:

    pallet | n | floating: tree above the fence | right of Oak's lab
    ssanne_1f_room3 | top | missing-door: no door at the way out | south wall, near cell 2,1

Same fault in several views of one map: one line, view `all`. A map with no fault gets no line. After the lines write one
last line `READ batch-NN: <sheets read> of <sheets in the batch>` so a missed sheet shows.

