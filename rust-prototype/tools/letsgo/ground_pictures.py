"""route4-ground: the picture the GAME gives a FireRed cell, read from the one table presentation.rs draws by (ground_pictures.json, included there too).
The game draws every ground quad as grass and lays soil over it where `path_weight` is over 0 (full on FireRed's path cells ('p') and a little beyond, fading out
over a third of a tile), so a point is a grass cell's exactly where the weight is 0. The weights are pinned to presentation.rs's by the table's own `pins`
(test_ground_pictures.py here, presentation.rs::the_path_weights_are_the_importers_table there)."""
import json
import math
import os

with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'ground_pictures.json'), encoding='utf8') as _f:
    TABLE = json.load(_f)


def path_weight(tiles, x, z, table=TABLE):
    """How much a point (x, z), in tiles, of the ground is soil (0 to 1): presentation.rs::path_weight."""
    half, full, fade, path = table['half'], table['full'], table['fade'], table['path_tile']
    rnd = lambda v: int(math.copysign(math.floor(abs(v) + 0.5), v))      # f32::round: halves away from zero
    cx, cz = rnd(x), rnd(z)
    d = None
    for dz in (-1, 0, 1):
        for dx in (-1, 0, 1):
            x0, z0 = cx + dx, cz + dz
            if 0 <= z0 < len(tiles) and 0 <= x0 < len(tiles[z0]) and tiles[z0][x0] == path:
                ox, oz = max(abs(x - x0) - half, 0.0), max(abs(z - z0) - half, 0.0)
                e = math.hypot(ox, oz)
                d = e if d is None else min(d, e)
    if d is None:
        return 0.0
    t = min(max((d - full) / fade, 0.0), 1.0)
    return 1.0 - t * t * (3.0 - 2.0 * t)


def ground_weight(proto, fm, x, z):
    """lawn-drawn-bare: how much soil FireRed's cell (x, z) asks for, by the colour of its picture: 0 where it is lawn (green far over red), 1 where it is earth,
    sand or paving; None where one does not walk (rock, water, outside) or the table holds no colour."""
    import tile_colour
    if not (0 <= z < len(fm['tiles']) and 0 <= x < len(fm['tiles'][z])) or fm['tiles'][z][x] in 'XW' or not fm.get('cells'):
        return None
    got = tile_colour.metatile_rgb(proto, fm['tilesets'], fm['cells'][z * len(fm['tiles'][z]) + x] & 0x3FF)
    if not got:
        return None
    r, g, b = got
    return 0.0 if g > r * 1.3 else 1.0


def grey_road(proto, fm, x, z):
    """Whether FireRed's cell (x, z) is the grey of a road (the Cycling Road's asphalt, a town's paving): walked, its picture's blue at 0.9 of its green or
    more. Lawn is far under that; the asphalt's lower edge is greenish enough to read as lawn to `ground_weight`."""
    import tile_colour
    if not (0 <= z < len(fm['tiles']) and 0 <= x < len(fm['tiles'][z])) or fm['tiles'][z][x] in 'XW' or not fm.get('cells'):
        return False
    got = tile_colour.metatile_rgb(proto, fm['tilesets'], fm['cells'][z * len(fm['tiles'][z]) + x] & 0x3FF)
    return bool(got) and got[2] >= 0.9 * got[1]


def said_rows(rows, holes, res, weight):
    """The height file's `hole_soil` rows with every hole sample, and every sample already given a weight, on a cell FireRed speaks for ('0' or '9')."""
    if rows is None:      # no model of the map says a soil weight (lavender): every hole sample is FireRed's to say; no word, no rows, as it came
        got = said_rows([''.join('.' for _ in line) for line in holes], holes, res, weight)
        return got if any(ch != '.' for line in got for ch in line) else None
    out = []
    for j, row in enumerate(rows):
        line = []
        for i, ch in enumerate(row):
            said = weight(i // res, j // res) if ch != '.' or holes[j][i] else None
            line.append(ch if said is None else str(round(said * 9)))
        out.append(''.join(line))
    return out
