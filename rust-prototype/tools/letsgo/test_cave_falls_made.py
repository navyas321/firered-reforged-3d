import json
import struct

import cave_plan
import glb_merge
import wet_rules


def cave():
    """A fall 3 wide and 4 high between two walls, water above and below it."""
    tiles = ['XXXXXXX', 'X.....X', 'XXWWWXX', 'XX...XX', 'XX...XX', 'XX...XX', 'XX...XX', 'XXWWWXX', 'X.....X', 'XXXXXXX']
    behaviors = [0x13 if 3 <= z <= 6 and 2 <= x <= 4 else 0 for z in range(10) for x in range(7)]
    return dict(id='made', tiles=tiles, behaviors=behaviors)


def test_a_fall_3_wide_and_4_high_parts_two_levels_with_terraces_beside_it():
    """BUG-323b9b2b: Icefall Cave's entrance drew a flat channel where FireRed has a waterfall."""
    fm = cave()
    plans = cave_plan.falls(fm)
    assert len(plans) == 1 and len(plans[0]['cells']) == 12 and plans[0]['head'] == 4 * cave_plan.FALL_ROW and (1, 1) in plans[0]['upper']
    assert (1, 8) not in plans[0]['upper']
    top = {c: (0.0, 0.0) for c in [(1, 1), (1, 8)]}
    lifted = cave_plan.raised(dict(top=top), plans)['top']
    assert lifted[(1, 1)] == (2.0, 2.0) and lifted[(1, 8)] == (0.0, 0.0) and top[(1, 1)] == (0.0, 0.0)
    grid = cave_plan.fall_heights(fm, [[0.0] * 28 for _ in range(40)], plans, res=4)
    sheet = [grid[j][3 * 4] for j in range(3 * 4, 7 * 4)]
    assert sheet == sorted(sheet, reverse=True) and sheet[0] > 1.8 and sheet[-1] < 0.2, sheet
    assert [grid[z * 4][0] for z in (3, 4, 5, 6)] == [2.0, 1.5, 1.0, 0.5], 'one terrace a row'


def test_a_fall_one_walks_round_raises_nothing():
    fm = cave()
    fm['tiles'] = ['.' * 7] * 10
    assert cave_plan.falls(fm) == []


def test_every_fall_has_lets_gos_foam_at_its_foot_and_a_bright_edge_at_its_crest(tmp_path):
    """FireRed draws a white band at a fall's foot and a bright edge at its crest (Icefall Cave)."""
    o = glb_merge.Out()
    o.j['materials'] += [{'name': 'sea_com|x'}, {'name': 'wave_com|y'}]
    src = str(tmp_path / 'src.glb')
    o.save(src)
    path = str(tmp_path / 'f.glb')
    plan = dict(cells={(2, 3), (3, 3), (4, 3), (2, 6)}, north=2.5, south=6.5, head=2.0, foot=0.0)
    info = wet_rules.write_fall(path, [plan], {'sea_com|x': ((1.0, 0.0, 0.0, 1.0), src)}, 'sea_com|x')
    raw = open(path, 'rb').read()
    j = json.loads(raw[20:20 + struct.unpack_from('<I', raw, 12)[0]])
    assert info['meshes'] == 2 and [n['name'] for n in j['nodes']] == ['wet_fall', 'wet_fall_foam']
    foam = [t for _, m, t in wet_rules.world_fit.glb_triangles(path, materials=True) if m.startswith('wave')]
    pts = [v for t in foam for v in t]
    assert len(foam) == 8 and {round(min(v[0] for v in pts), 2), round(max(v[0] for v in pts), 2)} == {1.5, 4.5}
    assert max(v[2] for v in pts) > 6.5 and min(v[2] for v in pts) < 2.5 and max(v[1] for v in pts) > 2.0 and min(v[1] for v in pts) < 0.1


def test_an_outdoor_fall_one_walks_round_is_a_sheet_of_water_not_lawn(tmp_path):
    """Two Island, Cape Brink: FireRed's waterfall is surfed up, nothing is raised, and grass was drawn where the water falls."""
    fm = cave()
    fm['tiles'] = ['.' * 7] * 10
    plans = cave_plan.open_falls(fm, lambda x, z: 0.5)
    assert len(plans) == 1 and len(plans[0]['cells']) == 12 and plans[0]['head'] == plans[0]['foot'] == 0.5
    assert (plans[0]['north'], plans[0]['south']) == (2.5, 6.5)
    assert cave_plan.open_falls(cave(), lambda x, z: 0.0) == [], 'a fall that parts two waters is the raised one'
    o = glb_merge.Out()
    o.j['materials'] += [{'name': 'sea_com|x'}]
    src = str(tmp_path / 'src.glb')
    o.save(src)
    path = str(tmp_path / 'f.glb')
    wet_rules.write_fall(path, plans, {'sea_com|x': ((0.25, 0.0, 0.0, 0.25), src)}, 'sea_com|x')
    sheet = [v for _, m, t in wet_rules.world_fit.glb_triangles(path, materials=True) if m.startswith('sea') for v in t]
    assert sheet and all(v[1] > 0.5 for v in sheet) and (min(v[0] for v in sheet), max(v[0] for v in sheet)) == (1.5, 4.5)


def test_falling_water_on_a_rock_face_is_drawn_on_it(tmp_path):
    """Ember Spa: two streams fall from the rock into the spa; FireRed's cells there are blocked, and bare rock was drawn."""
    fm = dict(tiles=['XXXX', 'XXXX', 'XXXX', 'X..X'], behaviors=[0x13 if (x in (1, 2) and z in (1, 2, 3)) else 0 for z in range(4) for x in range(4)])
    plans = cave_plan.wall_falls(fm, lambda x, z: 1.0, 2.0)
    assert [sorted(p['cells']) for p in plans] == [[(1, 1), (1, 2)], [(2, 1), (2, 2)]]
    assert all((p['foot'], p['head']) == (1.0, 3.0) and 2.5 < p['north'] < p['south'] < 2.7 for p in plans), plans
    assert cave_plan.wall_falls(cave(), lambda x, z: 0.0, 2.0) == [], 'a fall of water cells is the sheet over the water'
    o = glb_merge.Out()
    o.j['materials'] += [{'name': 'sea_com|x'}]
    src = str(tmp_path / 'src.glb')
    o.save(src)
    path = str(tmp_path / 'f.glb')
    wet_rules.write_fall(path, plans, {'sea_com|x': ((0.25, 0.0, 0.0, 0.25), src)}, 'sea_com|x')
    sheet = [v for _, m, t in wet_rules.world_fit.glb_triangles(path, materials=True) if m.startswith('sea') for v in t]
    assert max(v[1] for v in sheet) > 2.9 and min(v[1] for v in sheet) < 1.2 and all(2.5 < v[2] < 2.7 for v in sheet)
