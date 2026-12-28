"""A made-up dressed place keeps its raised cliff cells under its floor (BUG-5e1a7bf0): Brilliant Diamond's dress
draws its floor on the ground the first dress's walls were cut to."""
import json

import made_ground
import made_water
import make_zone
import sinnoh_dress
from test_sinnoh_dress import MESHES, piece
from test_thin_rims import RIM


def levels(quads):
    """{(x, z): the heights of the level quads whose least corner lies in that cell}."""
    out = {}
    for q in quads:
        if len({p[1] for p in q}) == 1:
            out.setdefault((int(min(p[0] for p in q) + 1e-6), int(min(p[2] for p in q) + 1e-6)), set()).add(round(q[0][1], 3))
    return out


def test_the_dress_floor_lies_on_the_raised_cliff_cells_the_walls_were_cut_to():
    zone = dict(RIM, zone='z')
    with open(make_zone.DRESS, encoding='utf-8') as f:
        row = json.load(f)['kinds'].get(make_zone.dress_kind(zone)) or {}
    first = made_ground.faces(made_ground.laid(made_water.under_rocks(dict(zone))), made_ground.tops_of(row))
    faces = [q for role, qs in first.items() if role not in ('wall', 'lid', 'shore', 'nose', 'pit', 'waterfall') for q in qs]
    drawn = sinnoh_dress.tiled(dict(zone), [piece('P_D_004_Floor_01_1F_02', 1)], MESHES.__getitem__, first=faces)
    quads = [positions[i:i + 4] for _, positions, _, _, _ in drawn for i in range(0, len(positions), 4)]
    want = levels(q for role, qs in first.items() if role not in ('wall', 'lid', 'shore', 'nose', 'pit', 'waterfall') for q in qs)
    assert want[1, 0] == {0.81} and levels(quads) == want
