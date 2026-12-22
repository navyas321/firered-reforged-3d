"""over-walked-clearance (BUG-2601b098, BUG-f7011e49): outdoors a piece hung over a walked cell counted only up to HEAD 1.5; RED is 1.65, so a canopy at
1.48 to 1.89 and a crown from 1.55 stood in her cap. Made-up scene, the steps over the written files run to their end in wet_map's order. No game files."""
import json
import os
import tempfile

import area_rules
import hung_layers
import low_over_walked
import world_fit
from test_low_over_walked import TILES, FENCE, PROP, WALL, write

CANOPY, CROWN = WALL, 'tree001_leaf'


def test_after_the_steps_nothing_lies_under_the_clearance_over_a_walked_cell():
    out = tempfile.mkdtemp()
    path = os.path.join(out, 't_0.glb')
    write(path, [(CANOPY, [(-0.4, 0.4, 1.48, 1.89, -0.4, 0.4)]), (CROWN, [(0.6, 1.4, 1.55, 3.0, -0.4, 0.4)]),
                 (FENCE, [(1.6, 2.4, 0.3, 0.4, 0.6, 1.4)]), (PROP, [(4.6, 5.4, 0.0, 0.8, -0.4, 0.4)])])
    with open(os.path.join(out, 't_height.json'), 'w') as f:
        json.dump(dict(res=1, grid=[[0.0] * 6 for _ in range(3)]), f)
    fm = dict(tiles=TILES, map_type='MAP_TYPE_TOWN')
    entry = dict(scenes=[dict(path='letsgo/t_0.glb', sha256='old')])
    hung_layers.apply(out, 't', fm, entry, log=lambda s: None)
    low_over_walked.apply(out, 't', fm, entry, log=lambda s: None)
    over = {}
    for _, mat, tri in world_fit.glb_triangles(path, materials=True):
        for sx, sz in world_fit.low_samples(tri, 0.0, world_fit.CLEARANCE):
            c = (sx // world_fit.SUB, sz // world_fit.SUB)
            if area_rules.walkable(fm, *c):
                over.setdefault(mat, set()).add(c)
    assert over == {}


def test_every_measure_of_a_walked_cell_reads_the_one_top():
    tri = ((-0.4, 1.7, -0.4), (0.4, 1.7, -0.4), (0.4, 1.7, 0.4))
    assert world_fit.WALK_TOP == world_fit.CLEARANCE and world_fit.low_samples(tri, 0.0)
    assert area_rules.standing_samples(dict(tris=[('x', tri)]), lambda x, z: 0.0)
