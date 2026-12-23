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
        assert "    water_clock('neighbour buildings', lambda: under_neighbour_buildings(out, manifest, maps_, mids, log=log), log)" in f.read(), 'the border step runs it'


def test_under_one_islands_house_no_rock_face_is_left_above_the_floor_and_the_cliff_beside_it_stays():
    """The real shape: the house (x 10.5..13.5, its last 0.5 over Treasure Beach's row 0) on a floor at 0. Upright faces of the made cliff inside it
    are cut from the floor up; the same faces two cells on, on Treasure Beach's own blocked cells, stand whole."""
    out = tempfile.mkdtemp()
    shutil.copy(glb(ROOF, quad(10.5, 13.5, 4.5, 6.5, 0.0)), os.path.join(out, 'b_0.glb'))
    wall = lambda z: [((10.0, -0.8, z), (14.0, -0.8, z), (14.0, 2.5, z)), ((10.0, -0.8, z), (14.0, 2.5, z), (10.0, 2.5, z))]
    shutil.copy(glb(ROCK, wall(0.1) + wall(1.6)), os.path.join(out, 'a_ground.glb'))
    flat = ['.' * 16] * 6
    maps = dict(a=dict(tiles=flat, connections=[dict(direction='up', offset=0, map='b')]), b=dict(tiles=flat, connections=[dict(direction='down', offset=0, map='a')]))
    manifest = dict(a=dict(scenes=[dict(path='letsgo/a_ground.glb', sha256='old')]), b=dict(scenes=[dict(path='letsgo/b_0.glb', sha256='old', building=True)]))
    imp.under_neighbour_buildings(out, manifest, maps, None, log=lambda s: None)
    left = tris(os.path.join(out, 'a_ground.glb'))
    mids = [[sum(v[i] for v in t) / 3 for i in range(3)] for t in left]
    assert not [m for m in mids if 10.6 < m[0] < 13.4 and m[2] < 0.5 and m[1] > 0.05], 'a rock face stands in the house'
    beside = [t for t in left if all(v[2] > 1.0 for v in t)]
    assert len(beside) == 2 and max(v[1] for t in beside for v in t) == 2.5, 'the cliff beside the house stays whole'


def test_the_maps_go_to_the_pool_and_nothing_depends_on_the_order_they_end_in(tmp_path, monkeypatch):
    """water step: one map after another in one process. A map writes its own ground alone; the hashes and lines are taken in the maps' own order."""
    import par
    maps = {m: dict(id=m, tiles=['..'], connections=[dict(map=n, direction='right', offset=0)]) for m, n in (('a', 'b'), ('b', 'a'))}
    manifest = {m: dict(scenes=[dict(path='letsgo/%s_ground.glb' % m), dict(path='letsgo/%s_house.glb' % m, building=True)]) for m in maps}
    for m in maps:
        for name in ('ground', 'house'):
            (tmp_path / ('%s_%s.glb' % (m, name))).write_bytes(m.encode())
    seen = []

    def backwards(func, units, **how):
        seen.append(how.get('memory'))
        return [(u[1], 1, 'sha-' + u[1]) for u in units]      # each unit's answer is its own, whichever worker ran first
    monkeypatch.setattr(par, 'run_ordered', backwards)
    said = []
    imp.under_neighbour_buildings(str(tmp_path), manifest, maps, None, log=said.append)
    assert seen == [True], 'the maps go to the pool, each held to its memory figure'
    assert [s.split(':')[0] for s in said] == ['a', 'b']
    assert [manifest[m]['scenes'][0]['sha256'] for m in 'ab'] == ['sha-a', 'sha-b']
