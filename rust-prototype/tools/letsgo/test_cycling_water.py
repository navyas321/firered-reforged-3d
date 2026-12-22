"""route17-canals (BUG-18d92d0a): FireRed's water under the Cycling Road (MB_CYCLING_ROAD_WATER, 0x1B) is open in the collision data, so it was drawn as lawn and
RED surfed on grass. Made-up map, no game file."""
import json
import os
import tempfile

import wet_rules
import world_fit
from test_wet_rules import fm_of, ground_scene, water_scene


def test_the_cycling_roads_inner_water_is_drawn_as_water_and_its_lawn_cut():
    folder = tempfile.mkdtemp()
    grid = [[0.0] * 4]
    ground, water = ground_scene(folder, [0, 1, 2], grid), water_scene(folder, [3], -0.5)
    fm = dict(fm_of(['...W']), behaviors=[0, 0x1B, 0x1B, 0])
    json.dump(dict(res=1, width=4, height=1, grid=grid, ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
    json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(q)) for q in (ground, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
    wet_rules.apply(folder, 't', fm, log=lambda s: None)
    files = [os.path.join(folder, os.path.basename(e['path'])) for e in json.load(open(os.path.join(folder, 'scenery.json')))['t']['scenes']]
    tris = [(mat, t) for f in files for _, mat, t in world_fit.glb_triangles(f, materials=True)]

    def over(x, word):
        return [t for mat, t in tris if word in mat and min(v[0] for v in t) < x + 0.4 and max(v[0] for v in t) > x - 0.4 and all(v[1] > -0.6 for v in t)]
    for x in (1, 2):
        assert over(x, 'sea'), 'water on cell %d' % x
        assert not [t for t in over(x, 'grass') if all(v[1] > -0.45 for v in t)], 'no lawn over the water of cell %d' % x
    assert over(0, 'grass'), 'the lane keeps its ground'


def test_the_last_pass_marks_no_ground_of_the_games_on_that_water():
    import late_bare
    folder = tempfile.mkdtemp()
    ground = ground_scene(folder, [0], [[0.0] * 3])
    fm = dict(fm_of(['...']), behaviors=[0, 0x1B, 0])
    add, _ = late_bare.plan([ground], fm, [['0'] * 3], 1)
    assert add == [(0, 2)], 'the bare lane cell is marked, the water cell is not'
