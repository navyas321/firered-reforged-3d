"""BUG-0493bfb0 (Treasure Beach's black line under the sand): on a made island the floor under the shore is the land the face wears (design-banks-1222 rule e:
never a cliff under a beach)."""
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import shore  # noqa: E402
from test_shore_map import flat, mesh_file  # noqa: E402


def test_a_made_sand_floor_at_the_line_gives_the_face_the_sand_picture():
    folder = tempfile.mkdtemp()
    ground = mesh_file(os.path.join(folder, 'ground.glb'), [('sevii_floor_sand', [flat(-0.5, 1.5, -0.5, 0.5, 0.0)]),
                                                           ('sevii_cliff_1', [flat(-0.5, 1.5, -3.5, -2.5, 0.0)])])
    fm = dict(id='t', tiles=['..W'], behaviors=[0, 0, 0])
    heights = dict(res=4, width=3, height=1, grid=[[0.0] * 12 for _ in range(4)], holes=['0' * 12] * 4)
    got = shore.plan(fm, [ground], heights, {(2, 0): -0.5}, {}, island=True)
    made = [r for r in got['runs'] if r['source'] == 'made']
    assert made and {e['class'] for r in made for e in r['edges']} == {'sand'}, [(e['ground'], e['class']) for r in made for e in r['edges']]
    assert [r['material'][1] for r in made] == ['sevii_floor_sand']


def test_a_made_lawn_floor_at_the_line_never_puts_a_grass_picture_on_the_face():
    folder = tempfile.mkdtemp()
    ground = mesh_file(os.path.join(folder, 'ground.glb'), [('sevii_floor_grass', [flat(-0.5, 1.5, -0.5, 0.5, 0.0)]),
                                                           ('sevii_cliff_1', [flat(-0.5, 1.5, -3.5, -2.5, 0.0)])])
    fm = dict(id='t', tiles=['..W'], behaviors=[0, 0, 0])
    heights = dict(res=4, width=3, height=1, grid=[[0.0] * 12 for _ in range(4)], holes=['0' * 12] * 4)
    got = shore.plan(fm, [ground], heights, {(2, 0): -0.5}, {}, island=True)
    worn = [r['material'] and r['material'][1] for r in got['runs'] if r['source'] == 'made']
    assert worn and 'sevii_floor_grass' not in worn, worn
