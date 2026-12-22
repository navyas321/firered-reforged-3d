"""safari-center-tan-sheet (BUG-bab8a30e): the Safari Zone's gate house stood north of its way out, over five rows FireRed walks, and RED could not be
seen for its roof. FireRed draws that house past the warp: a building that walls in walked cells on the walker's side of a way out walked into stands
on the other side of it, its door facing him. Made-up map: warps (south arrows) in row 8, open floor north, FireRed's blocked roof cells south."""
import os

import area_rules
import scene_ground
from test_cut_over_cells import made_building


def fm(arrow=0x65, north='.'):
    tiles = [north * 12 for _ in range(8)] + [north * 12] + ['XXXXXXXXXXXX'] * 8
    behaviours = [0] * (12 * 17)
    behaviours[8 * 12 + 5] = behaviours[8 * 12 + 6] = arrow
    return dict(tiles=tiles, behaviors=behaviours)


def box(key, x0, x1, z0, z1, top=1.0):
    q = [(x0, top, z0), (x1, top, z0), (x1, top, z1), (x0, top, z1)]
    tris = [('house_wall', (q[0], q[2], q[1])), ('house_wall', (q[0], q[3], q[2]))]
    for a, b in ((0, 1), (1, 2), (2, 3), (3, 0)):
        lo_a, lo_b = (q[a][0], 0.0, q[a][2]), (q[b][0], 0.0, q[b][2])
        tris += [('house_wall', (lo_a, lo_b, q[b])), ('house_wall', (lo_a, q[b], q[a]))]
    return dict(key=key, tris=tris, centre=((x0 + x1) / 2, (z0 + z1) / 2))


def house():      # as Let's Go's gate house: walls with a door gap in the front (one can flood in at walking height) and a roof over head height
    roof = [(2.5, 3.0, 3.5), (8.5, 3.0, 3.5), (8.5, 3.0, 8.5), (2.5, 3.0, 8.5)]
    return [box('n', 2.5, 8.5, 3.5, 3.9), box('s1', 2.5, 4.5, 8.1, 8.5), box('s2', 6.5, 8.5, 8.1, 8.5), box('w', 2.5, 2.9, 3.9, 8.1), box('e', 8.1, 8.5, 3.9, 8.1),
            dict(key='roof', tris=[('house_roof', (roof[0], roof[2], roof[1])), ('house_roof', (roof[0], roof[3], roof[2]))], centre=(5.5, 6.0))]


def turn(m, opening='down'):
    at = (5.5, 8.0)
    return area_rules.past_the_warp(house(), (5.5, 8.5), (5.5, 8.5), 1.0, lambda x, z: 0.0, m, [(5, 8), (6, 8)], at, opening)


def test_a_house_round_walked_cells_before_a_way_out_stands_past_it():
    got = turn(fm())
    assert got and got['axis'] == 2 and got['plane'] == 8.5 and got['dst'] == (5.5, 8.5) and got['kxz'] == (1.0, -1.0), got
    moved = [area_rules._world(v, (5.5, 8.5), got['dst'], 1.0, 0.0, *got['kxz']) for p in house() for _, t in p['tris'] for v in t]
    assert min(v[2] for v in moved) >= 8.5 - 1e-9, 'all of it past the warp'


def test_only_a_way_out_walked_into_and_only_when_walked_cells_are_walled_in():
    assert turn(fm(arrow=0)) is None, 'a door, not a way walked into'
    assert turn(fm(), opening='up') is None, 'it already stands past the warp'
    assert turn(fm(north='X')) is None, 'it walls in nothing one walks on'


def test_the_importer_turns_such_a_building_and_the_turn_is_a_reflection_with_its_faces_outward():
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8') as f:
        src = f.read()
    assert 'area_rules.past_the_warp(' in src and "scene_ground.mirror_glb(dst, turn['axis'], turn['plane'])" in src
    path = made_building([[(0, 0, 5), (4, 0, 5), (4, 3, 5)], [(0, 0, 5), (4, 3, 5), (0, 3, 5)], [(-0.5, 3, 4), (4.5, 3, 4), (4.5, 3, 6)]], at=(1.0, 2.0))
    was = scene_ground.world_tris(path)
    scene_ground.mirror_glb(path, 2, 8.5)
    now = scene_ground.world_tris(path)
    assert len(now) == len(was) == 3
    for a, b in zip(was, now):
        want = [(v[0], v[1], 17.0 - v[2]) for v in (a[0], a[2], a[1])]      # the winding turns, so the face still looks outward
        assert all(abs(p - q) < 1e-4 for v, w in zip(want, b) for p, q in zip(v, w)), (want, b)
