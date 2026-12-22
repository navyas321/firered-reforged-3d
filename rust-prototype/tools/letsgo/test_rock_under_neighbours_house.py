"""one-island-rock-house: a house of one map that stands out over its neighbour (One Island's harbour house over Treasure Beach's row 0) is not run through by
the neighbour's made rock: the rock under its plan is cut away, as under the map's own buildings (test_box_cut.py). Made-up faces, no game file."""
import os
import shutil
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as imp
from test_box_cut import ROCK, ROOF, quad, tris
from test_over_neighbour import glb


def test_the_neighbours_made_rock_under_a_house_over_the_border_is_cut_away():
    out = tempfile.mkdtemp()
    # the house's map `b` is 6 x 6; its roof reaches from its last row one cell over the edge
    shutil.copy(glb(ROOF, quad(1.5, 3.5, 4.5, 6.5, 2.0)), os.path.join(out, 'b_0.glb'))
    shutil.copy(glb(ROCK, quad(-0.5, 5.5, -0.5, 1.5, 3.0)), os.path.join(out, 'a_ground.glb'))
    flat = ['.' * 6] * 6
    maps = dict(a=dict(tiles=flat, connections=[dict(direction='up', offset=0, map='b')]), b=dict(tiles=flat, connections=[dict(direction='down', offset=0, map='a')]))
    manifest = dict(a=dict(scenes=[dict(path='letsgo/a_ground.glb', sha256='old')]), b=dict(scenes=[dict(path='letsgo/b_0.glb', sha256='old', building=True)]))
    imp.under_neighbour_buildings(out, manifest, maps, None, log=lambda s: None)
    left = tris(os.path.join(out, 'a_ground.glb'))
    mids = [(sum(v[0] for v in t) / 3, sum(v[2] for v in t) / 3) for t in left]
    assert left and not [m for m in mids if 1.6 < m[0] < 3.4 and m[1] < 0.4], 'rock left inside the house'
    assert [m for m in mids if m[0] > 4.0 and m[1] < 0.4] and [m for m in mids if 1.6 < m[0] < 3.4 and m[1] > 0.6], 'the rock beside the house stays'
    assert manifest['a']['scenes'][0]['sha256'] != 'old'
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8') as f:
        assert '    under_neighbour_buildings(out, manifest, maps_, mids, log=log)' in f.read(), 'the border step runs it'
