"""saffron-strips: a scene file's shadow decals are laid on the ground the passes left (decal_late). A vertex under the ground or hanging over it takes the nearest ground layer within
REACH, 2 cm over it; a vertex on its place, over no ground, over another floor far above or below, and any other material, stays; a file already right keeps its bytes. Made-up files."""
import hashlib
import json
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import decal_late  # noqa: E402
import wet_rules  # noqa: E402
import world_fit  # noqa: E402
from test_decal_ground import make  # noqa: E402

SQUARE = [(0, 0, 0), (4, 0, 0), (4, 0, 4), (0, 0, 4)]
GROUND = [(0, 3.0, 0), (4, 3.0, 0), (4, 3.0, 4), (0, 3.0, 4)]


def heights(path):
    return sorted({round(v[1], 3) for _, vs in world_fit.glb_triangles(path) for v in vs})


def folder(d, decal_y):
    make(os.path.join(d, 'm_0.glb'), [('tile', GROUND)], [(0, [0, 0, 0])])
    make(os.path.join(d, 'm_1.glb'), [('decal', [(x, decal_y, z) for x, _, z in SQUARE])], [(0, [0, 0, 0])])
    entry = dict(scenes=[dict(path='letsgo/m_0.glb', sha256='x'), dict(path='letsgo/m_1.glb', sha256='x')])
    json.dump({'m': entry}, open(os.path.join(d, 'scenery.json'), 'w'))


def test_a_decal_under_or_over_the_final_ground_is_laid_on_it_and_its_sha_follows():
    for y in (2.85, 3.2):      # 15 cm under it, 20 cm over it
        with tempfile.TemporaryDirectory() as d:
            folder(d, y)
            assert decal_late.apply(d, 'm') == 4
            p = os.path.join(d, 'm_1.glb')
            assert heights(p) == [3.02]
            entry = json.load(open(os.path.join(d, 'scenery.json')))['m']['scenes']
            assert entry[1]['sha256'] == hashlib.sha256(open(p, 'rb').read()).hexdigest() and entry[0]['sha256'] == 'x'


def test_a_decal_already_on_the_ground_keeps_its_file_and_one_far_from_any_floor_stays():
    with tempfile.TemporaryDirectory() as d:
        folder(d, 3.02)
        before = open(os.path.join(d, 'm_1.glb'), 'rb').read()
        assert decal_late.apply(d, 'm') == 0
        assert open(os.path.join(d, 'm_1.glb'), 'rb').read() == before
    with tempfile.TemporaryDirectory() as d:
        folder(d, 5.5)      # on a roof: no ground within REACH
        assert decal_late.apply(d, 'm') == 0 and heights(os.path.join(d, 'm_1.glb')) == [5.5]


def test_a_decal_over_no_ground_stays_and_the_nearest_of_two_floors_is_the_one():
    g = wet_rules.GroundAt.__new__(wet_rules.GroundAt)
    g.cells = {}
    ground = decal_late.near_ground(lambda x, z: [] if x > 10 else [1.0, 3.0])
    assert ground(20, 0, 2.9) is None
    assert ground(0, 0, 2.9) == 3.0 and ground(0, 0, 1.2) == 1.0
    assert ground(0, 0, 3.02) is None      # already on it
