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
