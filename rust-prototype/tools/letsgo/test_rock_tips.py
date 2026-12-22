"""black-pieces-in-the-sea: a made-up sea with low and tall rocks on open water and on a rock cell; one mesh drawn at several places."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402
import rock_tips  # noqa: E402
import world_fit  # noqa: E402
from test_wet_rules import water_scene  # noqa: E402

TILES = ['WWWXWW']      # the rock cell is x 3


def rocks(path, places):
    """One rock mesh (a pyramid 1.0 high, foot at 0) drawn at each (x, foot y)."""
    g = gf2glb.GLB()
    mi = g.material('searock02_com', None, False, True, color=(0.2, 0.2, 0.2, 1.0), extras=None)
    pos = [(-0.3, 0.0, -0.3), (0.3, 0.0, -0.3), (0.3, 0.0, 0.3), (-0.3, 0.0, 0.3), (0.0, 1.0, 0.0)]
    idx = [0, 1, 4, 1, 2, 4, 2, 3, 4, 3, 0, 4]
    g.j['meshes'].append(dict(primitives=[dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True)), indices=g.acc(idx, 'SCALAR', comp=5125, target=34963),
                                               material=mi, mode=4)]))
    for x, y in places:
        g.j['scenes'][0]['nodes'].append(len(g.j['nodes']))
        g.j['nodes'].append(dict(name='rock', mesh=0, translation=[x, y, 0.0]))
    g.save(path)


def test_a_tip_goes_from_open_water_stands_whole_on_a_rock_cell_and_a_rock_that_shows_stays(tmp_path):
    folder = str(tmp_path)
    level = -0.5
    # at x 0 a tip (0.1 of 1.0 shows), at x 1 a tall one, at x 3 (the rock cell) a tip, at x 9 (past the map) a tip
    rocks(os.path.join(folder, 'r.glb'), [(0.0, level - 0.9), (1.0, level - 0.2), (3.0, level - 0.9), (9.0, level - 0.9)])
    water_scene(folder, [0, 1, 2, 4, 5], level)
    entry = dict(scenes=[dict(path='letsgo/r.glb'), dict(path='letsgo/water.glb')])
    assert rock_tips.apply(folder, 't', dict(tiles=TILES), entry, log=lambda s: None)
    got = {}
    for t in world_fit.glb_triangles(os.path.join(folder, 'r.glb')):
        t = t[-1] if len(t) != 3 or not isinstance(t[0][0], float) else t
        x = round(sum(p[0] for p in t) / 3)
        lo, hi = got.get(x, (9.0, -9.0))
        got[x] = (min(lo, min(p[1] for p in t)), max(hi, max(p[1] for p in t)))
    got = {x: (round(a, 2), round(b, 2)) for x, (a, b) in got.items() if b > a}
    assert got == {1: (-0.7, 0.3), 3: (-0.55, 0.45)}
    assert entry['scenes'][0].get('sha256') and 'sha256' not in entry['scenes'][1]
    assert not rock_tips.apply(folder, 't', dict(tiles=TILES), entry, log=lambda s: None)


def test_a_tip_beside_firereds_own_rock_in_the_water_stands_whole(tmp_path):
    folder = str(tmp_path)
    rocks(os.path.join(folder, 'r.glb'), [(1.0, -1.4)])
    cells = [0x12B | (1 << 10)] * 12
    for n, t in enumerate((0x110, 0x111, 0x118, 0x119)):      # FireRed's rock over cells (0,0)..(1,1)
        cells[(n // 2) * 6 + n % 2] = t | (1 << 10)
    entry = dict(scenes=[dict(path='letsgo/r.glb')])
    assert rock_tips.apply(folder, 't', dict(tiles=['WWWWWW'] * 2, cells=cells), entry, log=lambda s: None)
    ys = [p[1] for t in world_fit.glb_triangles(os.path.join(folder, 'r.glb')) for p in (t[-1] if len(t) != 3 or not isinstance(t[0][0], float) else t)]
    assert round(min(ys), 2) == -0.55
