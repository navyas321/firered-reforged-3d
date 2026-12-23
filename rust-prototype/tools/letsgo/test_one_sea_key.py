"""one-sea (review of #1699, must-fix 1 to 4): the importer alone says which cells the one sheet lies on (`sea` of the height file). Made-up maps."""
import json
import os
import tempfile

import gf2glb
import one_sea_files
import world_fit

SEA = 'sea_com'


def write(path, cells, y=-0.5):
    """A water sheet of the game's kind over each cell, one quad a cell."""
    g = gf2glb.GLB()
    mi = g.material(SEA, None, False, False, color=(0.5, 0.5, 0.5, 1.0), extras=dict(kind=gf2glb.KIND_WATER))
    pos, idx = [], []
    for x, z in cells:
        n = len(pos)
        pos += [(x - 0.5, y, z - 0.5), (x - 0.5, y, z + 0.5), (x + 0.5, y, z + 0.5), (x + 0.5, y, z - 0.5)]
        idx += [n, n + 1, n + 2, n, n + 2, n + 3]
    prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True)), indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
    g.j['meshes'].append(dict(primitives=[prim]))
    g.j['nodes'].append(dict(name='n', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    g.save(path)


def fm(rows, border, **more):
    cells = [border if ch == 'W' else 2 for r in rows for ch in r]
    return dict(tiles=rows, cells=cells, border=[border] * 4, tilesets=['a', 'b'], connections=[], **more)


SEA_MAP = fm(['WWW'], 1)


def run(m, drawn, heights=None, maps=None, ground=None, edges=None):
    """The step over one map whose water file draws `drawn`; -> (the `sea` key or None, the cells still drawn by the file)."""
    out = tempfile.mkdtemp()
    w, h = len(m['tiles'][0]), len(m['tiles'])
    grid = [[(ground or {}).get((i // 2, j // 2), -1.5) for i in range(w * 2)] for j in range(h * 2)]
    with open(os.path.join(out, 't_height.json'), 'w', encoding='utf-8') as f:
        json.dump(dict(res=2, width=w, height=h, grid=grid, **(heights or {})), f)
    write(os.path.join(out, 't_water.glb'), drawn)
    entry = dict(scenes=[dict(path='letsgo/t_water.glb', sha256='old')], heights='letsgo/t_height.json')
    if edges:
        entry['sea_edges'] = edges
    one_sea_files.apply(out, entry, m, dict(maps or {}, t=m), log=lambda s: None, mid='t')
    with open(os.path.join(out, 't_height.json'), encoding='utf-8') as f:
        key = json.load(f).get('sea')
    left = set()
    for _, _, tri in world_fit.glb_triangles(os.path.join(out, 't_water.glb'), materials=True):
        if max(v[0] for v in tri) > min(v[0] for v in tri):
            left.add((round(sum(v[0] for v in tri) / 3), round(sum(v[2] for v in tri) / 3)))
    return key, left


def cells(key):
    return {tuple(c) for c in key['cells']}


def test_the_dock_an_indoor_harbour_has_its_sea_in_the_key():
    key, left = run(fm(['WW', 'WW'], 1, indoor=True), [(0, 0), (1, 0), (0, 1), (1, 1)], edges=['up', 'down', 'left', 'right'])
    assert key['open'] and key['level'] == -0.5 and cells(key) == {(0, 0), (1, 0), (0, 1), (1, 1)} and not left


def test_a_town_joined_to_the_sea_loses_its_own_sea_and_keeps_its_pond():
    # a pond at the sea's level, and the sea's cells along the south edge; past that edge the town's files draw the sea too
    town = fm(['W..', '...', '.WW'], 2)
    town['connections'] = [dict(direction='down', map='s', offset=0)]
    key, left = run(town, [(0, 0), (1, 2), (2, 2), (1, 9)], maps=dict(s=SEA_MAP), ground={(x, z): 0.5 for x in range(3) for z in range(2)} | {(0, 2): 0.5, (0, 0): -1.5})
    assert key is not None and not key['open']
    assert {(1, 2), (2, 2)} <= cells(key) and (0, 0) not in cells(key)
    assert left == {(0, 0)}, 'the pond keeps its water; the sea on the map and past it goes'


def test_water_on_a_map_no_sea_joins_stays_the_files_own():
    key, left = run(fm(['.W.'], 2), [(1, 0)])
    assert key is None and left == {(1, 0)}


def test_under_roof_water_is_in_the_key_and_low_dry_ground_is_not():
    # (0, 0): under a roof, the files draw the sea on it. (1, 0): land above the sea beside it, the sheet goes on under it. (2, 0): low ground the files
    # draw no water on: left dry
    key, _ = run(fm(['...', 'WWW'], 1), [(0, 0), (0, 1), (1, 1), (2, 1)], ground={(0, 0): -0.5, (1, 0): 1.0, (2, 0): -1.0, (0, 1): -1.5})
    assert {(0, 0), (1, 0), (0, 1), (1, 1), (2, 1)} <= cells(key) and (2, 0) not in cells(key)


def test_a_pond_on_a_sea_map_is_no_sea_and_water_above_the_sea_is_none():
    m = fm(['WWW'], 1)
    key, left = run(m, [(0, 0), (1, 0), (2, 0)], heights=dict(ponds=[dict(level=-0.5, cells=[[0, 0]])]))
    assert cells(key) == {(1, 0), (2, 0)} and left == {(0, 0)}


def test_a_wave_ring_on_a_sea_cell_takes_no_cell_out_of_the_sea():
    """A rock's wave card stands 0.27 over the sea (Route 20's rings): its cell is sea all the same, and the sheet lies under it."""
    key, left = run(SEA_MAP, [(1, 0)], ground=None)
    assert [1, 0] in key['cells'] and not left
    out = tempfile.mkdtemp()
    write(os.path.join(out, 't_water.glb'), [(1, 0)], y=-0.23)
    with open(os.path.join(out, 't_height.json'), 'w', encoding='utf-8') as f:
        json.dump(dict(res=2, width=3, height=1, grid=[[-1.5] * 6] * 2), f)
    entry = dict(scenes=[dict(path='letsgo/t_water.glb', sha256='old')], heights='letsgo/t_height.json')
    one_sea_files.apply(out, entry, SEA_MAP, {'t': SEA_MAP}, log=lambda s: None, mid='t')
    with open(os.path.join(out, 't_height.json'), encoding='utf-8') as f:
        cells = json.load(f)['sea']['cells']
    assert [1, 0] in cells, cells
