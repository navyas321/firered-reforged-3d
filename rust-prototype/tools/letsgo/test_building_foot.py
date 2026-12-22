"""BUG-d6780992: the Pewter Museum's wing ended a tile over the street and one saw under it. A made building file, the pass run to its end."""
import json

import building_foot
import gf2glb
import import_letsgo_field as field
import world_fit

FM = dict(tiles=['XXXXXX', '......'], map_type='MAP_TYPE_TOWN')


def building(tmp_path, walls):
    g = gf2glb.GLB()
    mi = g.material('wall02_01_area03', None, False, False, color=(0.5, 0.5, 0.5, 1.0))
    pos, idx = [], []
    for x0, x1, z, y0, y1 in walls:
        n = len(pos)
        pos += [(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)]
        idx += [n, n + 1, n + 2, n, n + 2, n + 3]
    prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 0.0, 1.0)] * len(pos), 'VEC3'), TEXCOORD_0=g.acc([(p[0], p[1]) for p in pos], 'VEC2')),
                indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
    g.j['meshes'].append(dict(primitives=[prim]))
    g.j['nodes'].append(dict(name='house', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    g.save(str(tmp_path / 't_0.glb'))
    (tmp_path / 't_height.json').write_text(json.dumps(dict(res=1, grid=[[0.0] * 6, [0.0] * 6])))
    return dict(scenes=[dict(path='letsgo/t_0.glb', sha256='old', building=True)])


def lowest_at(tmp_path, x):
    return min(v[1] for _, t in world_fit.glb_triangles(str(tmp_path / 't_0.glb')) for v in t if abs(sum(c[0] for c in t) / 3 - x) < 0.6)


def test_a_wall_that_ends_over_blocked_ground_goes_down_to_it(tmp_path):
    entry = building(tmp_path, [(0.0, 1.0, 0.0, 1.0, 3.0)])
    assert building_foot.apply(str(tmp_path), 't', FM, entry, log=lambda s: None)
    assert lowest_at(tmp_path, 0.5) <= 0.0 and entry['scenes'][0]['sha256'] != 'old'
    assert not building_foot.apply(str(tmp_path), 't', FM, entry, log=lambda s: None), 'a second run finds the wall on the ground'


def test_a_wall_over_a_walked_cell_one_on_a_base_and_an_upper_floor_are_left(tmp_path):
    entry = building(tmp_path, [(0.0, 1.0, 1.0, 1.0, 3.0), (2.0, 3.0, 0.0, 1.0, 3.0), (2.0, 3.0, 0.1, 0.0, 1.0), (4.0, 5.0, 0.0, 2.0, 3.0)])
    assert not building_foot.apply(str(tmp_path), 't', FM, entry, log=lambda s: None) and entry['scenes'][0]['sha256'] == 'old'


def test_the_wet_unit_runs_it_before_the_lips(tmp_path, monkeypatch):
    seen = []
    for module in ('wet_rules', 'rock_tips', 'hung_layers', 'low_over_walked', 'ledge_paving', 'riser_skirt', 'cave_mouth', 'entrance_slab', 'decal_late',
                   'hill_mound', 'one_sea_files', 'building_foot', 'lip_close'):
        monkeypatch.setattr(getattr(field, module), 'apply', lambda *a, _m=module, **k: seen.append(_m) or False)
    monkeypatch.setattr(field.wet_rules, 'record_tops', lambda *a, **k: None)
    monkeypatch.setattr(field, 'pool_maps', lambda: {'a': {}})
    monkeypatch.setattr(field, 'wet_map', lambda mid, fm: {})
    field.wet_unit_made((str(tmp_path), 'a', {'scenes': []}))
    assert seen[-2:] == ['building_foot', 'lip_close']
