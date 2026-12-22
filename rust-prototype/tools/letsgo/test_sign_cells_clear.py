"""R4: a FireRed sign's cell takes no fill and no tree of the model (Viridian (23, 1) and Cerulean (19, 32) had a tree on a sign). Made-up maps; the last
test reads every outdoor map's sign events from the game's data."""
import json
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import area_rules as a  # noqa: E402
import game_data  # noqa: E402
import import_letsgo_field as ilf  # noqa: E402

SIGN = (2, 2)


def made_map(sign=True):
    """A block of cells FireRed blocks with a sign at SIGN, and nothing one walks on."""
    return dict(id='made', tiles=['XXXXX'] * 5, cells=[1] * 25, behaviors=[0] * 25, warps=[], connections=[],
                signs=[dict(at=list(SIGN))] if sign else [])


def part(kind, x, z, half=0.6, y=1.0, key=0):
    """One flat sheet `half` tiles each way about (x, z), `y` above the ground (below head height), on a thin stem from the ground."""
    q = [(x - half, y, z - half), (x + half, y, z - half), (x + half, y, z + half), (x - half, y, z + half)]
    tris = [('leaf', (q[0], q[1], q[2])), ('leaf', (q[0], q[2], q[3])), ('miki', ((x, 0.0, z), (x + 0.05, 0.0, z), (x, y, z)))]
    return dict(kind=kind, key=(key, 0), group=key, first=0, path='obj/leaf', centre=(x, z), bbox=(x - half, x + half, z - half, z + half), tris=tris)


def thing(p):
    return dict(kind=p['kind'], parts=[p], centre=p['centre'], bbox=p['bbox'])


def test_a_fill_beside_a_sign_does_not_stand_on_the_signs_cell():
    for kind in ('tree', 'rock', 'fence'):
        big = thing(part(kind, 0.0, 0.0, half=1.4))
        assert a.reaches(made_map(), big, 1, 2, 1.0) == [SIGN], kind
        assert a.reaches(made_map(sign=False), big, 1, 2, 1.0) == [], kind
    assert a.reaches(made_map(), thing(part('sign', 0.0, 0.0, half=1.4)), *SIGN, 1.0) == [], 'the sign itself stands there'
    rail = thing(part('fence', 0.0, 0.0, half=0.6))
    assert a.reaches(made_map(), rail, 1, 2, 1.0, min_hit=1) == [], "a rail that only passes a sign cell's edge is not on it"


def test_a_model_tree_on_a_signs_cell_is_taken_and_the_sign_stays():
    parts = [part('tree', *SIGN, half=0.45, key=1), part('sign', *SIGN, half=0.3, key=2), part('tree', 0, 0, half=0.45, key=3)]
    taken, _, _ = a.cull(parts, made_map(), lambda x, z: 0.0, log=lambda line: None)
    assert (1, 0) in taken, 'the tree on the sign'
    assert (2, 0) not in taken and (3, 0) not in taken, 'the sign, and a tree on a blocked cell with no sign, stay'


def test_a_model_tree_hanging_over_a_signs_cell_is_cut_there():
    fm = made_map()
    tree = part('tree', 1, 2, half=1.0, key=1)
    md = dict(shift={}, root=(0.0, 0.0))
    trim = set()
    ilf.tree_fits(md, [tree], a.signs_kept(fm), lambda x, z: 0.0, lambda line: None, 'm', lambda t: 0.0, trim)
    assert md['shift'] or trim, 'fitted off the sign or its crown cut over it'
    assert a.signs_kept(made_map(sign=False)) == made_map(sign=False)


def test_no_sign_of_any_outdoor_map_takes_a_fill():
    path = game_data.data_file('world.json', os.path.join(HERE, '..', '..'))
    if not os.path.exists(path):
        pytest.skip('no world.json made here')
    seen, big = 0, thing(part('tree', 0.0, 0.0, half=1.4))
    for m in json.load(open(path, encoding='utf-8'))['maps']:
        if m.get('indoor'):
            continue
        for x, z in a.sign_cells(m):
            seen += 1
            assert (x, z) in a.reaches(m, big, x - 1, z, 1.0), (m['id'], x, z)
            assert a.walkable(a.signs_kept(m), x, z), (m['id'], x, z)
    assert seen > 50, seen


ROW = os.path.join(HERE, '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'a-signs-cell-takes-no-tree-and-no-fill.json')


def test_the_setup_row_names_every_outdoor_map_with_a_sign():
    path = game_data.data_file('world.json', os.path.join(HERE, '..', '..'))
    if not os.path.exists(path):
        pytest.skip('no world.json made here')
    row = json.load(open(ROW, encoding='utf-8'))
    rows = ilf.plan()
    want = sorted(m['id'] for m in json.load(open(path, encoding='utf-8'))['maps'] if not m.get('indoor') and m.get('signs') and m['id'] in rows)
    assert row['areas'] == want


def test_a_released_maps_crown_over_a_signs_cell_is_cut():
    crown = [((1.7, 1.0, 1.7), (2.3, 1.0, 1.7), (2.3, 1.0, 2.3))]      # one tile up, over the sign's cell, in file units = tiles
    assert ilf.released_tree_decide(made_map(), lambda x, z: 0.0, (0.0, 0.0, 1.0))(crown) == [True]
    assert ilf.released_tree_decide(made_map(sign=False), lambda x, z: 0.0, (0.0, 0.0, 1.0))(crown) == [False]
