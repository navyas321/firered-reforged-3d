"""BUG-0493bfb0 (Route 21's island): the water pass leaves no dry sample beside the water that neither the model nor the game draws."""
import json
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import wet_rules  # noqa: E402
from test_ground_and_shore import LAWN, ROWS, SHEET, hr_shift  # noqa: E402
from test_ground_one_height import firered  # noqa: E402
from test_shore_map import flat, mesh_file  # noqa: E402
from test_wet_rules import water_scene  # noqa: E402


def test_a_dry_sample_the_water_pass_leaves_bare_beside_the_water_is_the_games_ground():
    folder = tempfile.mkdtemp()
    # the model's ground stops half a cell short of the water on the west: nothing lies over x 1.0 .. 1.5 of cell (1, 1)
    ground = mesh_file(os.path.join(folder, 'ground.glb'), [(LAWN, [flat(-0.5, 5.5, -0.5, 0.5, 0.0), flat(-0.5, 5.5, 1.5, 2.5, 0.0),
                                                                      flat(-0.5, 1.0, 0.5, 1.5, 0.0), flat(3.5, 5.5, 0.5, 1.5, 0.0)])])
    water = water_scene(folder, [2, 3], SHEET)
    hr_shift(water, 1.0)
    res, width, height = 4, 6, 3
    json.dump(dict(res=res, width=width, height=height, grid=[[0.0] * (width * res) for _ in range(height * res)], ponds=[], buildings=[],
                   holes=['0' * (width * res)] * (height * res)), open(os.path.join(folder, 't_height.json'), 'w'))
    json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in (ground, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
    lines = []
    assert wet_rules.apply(folder, 't', firered(ROWS), log=lines.append), lines
    holes = json.load(open(os.path.join(folder, 't_height.json')))['holes']
    at = lambda x, z: holes[int((z + 0.5) * res)][int((x + 0.5) * res)]
    assert [at(1.125, z) for z in (0.625, 0.875, 1.125, 1.375)] == ['1'] * 4, lines       # the bare half: the game draws it
    assert at(0.625, 0.875) == '0'       # the model's own ground stays the model's
    assert at(2.125, 0.875) == '0'       # a water cell is never a hole
