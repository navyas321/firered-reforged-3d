"""SF-2: the roots table (letsgo_roots.json) is what register_areas.py finds.

test_the_tool_gives_the_table reads your own Let's Go files (FIRERED_LETSGO_ROMFS) and FireRed's world.json
(data/world.json, or FIRERED_WORLD_JSON) and is skipped without them; it registers every model again and fails
when a root moves more than a quarter cell from the table's, or a band changes. The other tests run anywhere.
usage: python test_register_areas.py   (or pytest)
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import register_areas  # noqa: E402

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')


def skip(why):
    try:
        import pytest
        pytest.skip(why)
    except ImportError:
        print('skipped:', why)
        return True


def table():
    return json.load(open(register_areas.TABLE, encoding='utf-8'))


def test_the_table_has_every_model_placed():
    t = table()
    assert t['scale'] == register_areas.SCALE
    for r in t['models']:
        assert len(r['root']) == 2 and r['how'] and len(r['band']) == 4, r
        assert r['how'] in ('released', 'registration') or r['how'].startswith(('chain from ', 'registration, shared with ')), r
    # Ten areas: Pallet Town to Route 4, Mt. Moon's three floors each a map; Cerulean City (CE-1) the thirteenth map, Route 24 and Route 25 the fourteenth and fifteenth;
    # Diglett's Cave's three floors (V-4 and its south entrance's piece) the sixteenth to eighteenth; Route 5, Vermilion City, Route 6 and Route 11 (V-1) the nineteenth to twenty-second; Route 12 (0.18.0, three models of area08 on one root) the twenty-third.
    assert len({r['map'] for r in t['models']}) == 23


def test_compare_is_within_a_quarter_cell():
    want = [dict(map='a', model='m', root=[1.0, 2.0], band=[0, 1, 0, 1])]
    assert not register_areas.compare(want, [dict(map='a', model='m', root=[1.2, 2.1], band=[0, 1, 0, 1])])
    assert register_areas.compare(want, [dict(map='a', model='m', root=[1.3, 2.0], band=[0, 1, 0, 1])])
    assert register_areas.compare(want, [dict(map='a', model='m', root=[1.0, 2.0], band=[0, 2, 0, 1])])


def test_chain_follows_firered_connections():
    a = dict(id='a', tiles=['..'] * 3, connections=[dict(map='b', direction='up', offset=1)])
    b = dict(id='b', tiles=['....'] * 5, connections=[])
    # b lies north of a, moved 1 cell east: its root is a's moved by b's height north and the offset west.
    assert register_areas.chain(dict(a=a, b=b), (10.0, 20.0), 'a', 'b') == (9.0, 25.0)


def test_pallet_keeps_its_released_root():
    """SF-2a: a frame holding a released area keeps that area's released root as its anchor (Pallet Town's), and the
    maps of its frame chain from it; the tool's own answer is a check written beside it, not used."""
    t = table()
    rows = {r['model']: r for r in t['models']}
    assert t['released'] == {'town001_00': [-8.86, 0.09], 'road001_00': [-8.86, 40.09], 'road004_2_00': [26.0, 0.0]}
    assert rows['town001_00']['root'] == [-8.86, 0.09] and rows['town001_00']['how'] == 'released'
    assert 'released_check' in rows['town001_00']
    r1 = rows['road001_00']
    assert r1['root'] == [-8.86, 40.09] and r1['how'] == 'released' and r1['chain_start'] == [-8.86, 40.09]
    # SF-2b: a chained model settles within three cells of its start.
    for r in t['models']:
        if 'chain_start' in r and r['how'] != 'released':
            assert max(abs(r['root'][0] - r['chain_start'][0]), abs(r['root'][1] - r['chain_start'][1])) <= 3.0, r

def test_cerulean_chains_from_route4_in_the_area04_frame():
    """CE-1: shipped Route 4's east model anchors the area04 frame (released), and Cerulean City is chained from it by FireRed's
    connection (route4's right edge, offset -10) and settled within three cells."""
    t = table()
    rows = {(r['map'], r['model']): r for r in t['models']}
    assert rows[('route4', 'road004_2_00')]['root'] == [26.0, 0.0] and rows[('route4', 'road004_2_00')]['how'] == 'released'
    c = rows[('cerulean', 'town004_00')]
    assert (c['map'], c['area']) == ('cerulean', 'area04') and c['how'].startswith('chain from route4')
    world = os.environ.get('FIRERED_WORLD_JSON') or os.path.join(HERE, '..', '..', 'data', 'world.json')
    if os.path.exists(world):
        maps = register_areas.world()
        start = register_areas.chain(maps, tuple(rows[('route4', 'road004_2_00')]['root']), 'route4', 'cerulean')
        assert c['chain_start'] == [round(start[0], 2), round(start[1], 2)] == [-82.0, 10.0]
        assert max(abs(c['root'][0] - start[0]), abs(c['root'][1] - start[1])) <= 3.0
    order = [r['map'] for r in t['models']]
    assert order.index('cerulean') > max(i for i, m in enumerate(order) if m == 'route4')      # after route4's rows


def test_route24_and_route25_chain_from_cerulean_in_the_same_frame():
    """CE-8: Route 24 is drawn by two models of area04 (Route 24's own, and Cerulean's for the south end of NUGGET BRIDGE), both on the
    chain start from Cerulean; Route 25 chains from Route 24. Both rows come after Cerulean's."""
    t = table()
    order = [(r['map'], r['model']) for r in t['models']]
    assert order.index(('cerulean', 'town004_00')) < order.index(('route24', 'road024_00')) < order.index(('route25', 'road025_00'))
    rows = {(r['map'], r['model']): r for r in t['models']}
    a, b, c = rows[('route24', 'road024_00')], rows[('route24', 'town004_00')], rows[('route25', 'road025_00')]
    assert a['chain_start'] == b['chain_start'] and a['how'].startswith('chain from cerulean') and c['how'].startswith('chain from route24')
    # the bands of Route 24's two models meet or overlap (SF-3) and the town model holds the south end
    assert a['band'][2] == 0 and b['band'][3] == 40 and b['band'][2] <= a['band'][3] and b['band'][2] >= 28
    world = os.environ.get('FIRERED_WORLD_JSON') or os.path.join(HERE, '..', '..', 'data', 'world.json')
    if os.path.exists(world):
        maps = register_areas.world()
        s24 = register_areas.chain(maps, tuple(rows[('cerulean', 'town004_00')]['root']), 'cerulean', 'route24')
        assert [round(s24[0], 2), round(s24[1], 2)] == a['chain_start']
        s25 = register_areas.chain(maps, tuple(a['root']), 'route24', 'route25')
        assert [round(s25[0], 2), round(s25[1], 2)] == c['chain_start']
        for r in (a, b, c):
            assert max(abs(r['root'][0] - r['chain_start'][0]), abs(r['root'][1] - r['chain_start'][1])) <= 3.0, r


def test_vermilion_and_its_routes_are_placed_in_their_own_frames():
    """V-1: Route 5 (area04) chains from Cerulean City in Cerulean's frame; Vermilion City and Route 6 and the west of Route 11 are area09, one frame
    anchored on Route 6 (the sharpest registration), Vermilion chained from it, Route 11's west model from Vermilion; Route 11's east end is area08, a frame
    of its own. The harbour's pier is no row: it lies past Vermilion's south edge and is made as a scene of its own (import_letsgo_field.SHIPS)."""
    t = table()
    rows = {(r['map'], r['model']): r for r in t['models']}
    order = [(r['map'], r['model']) for r in t['models']]
    assert order.index(('route25', 'road025_00')) < order.index(('route5', 'road005_00')) < order.index(('vermilion', 'town006_00')) < order.index(('route6', 'road006_00')) < order.index(('route11', 'road011_1_00'))
    assert rows[('route5', 'road005_00')]['how'].startswith('chain from cerulean')
    assert rows[('vermilion', 'town006_00')]['how'].startswith('chain from route6')
    assert rows[('route6', 'road006_00')]['how'] == 'registration'
    assert rows[('route11', 'road011_1_00')]['how'].startswith('chain from vermilion')
    assert ('route11', 'road011_2_00') not in rows  # weak east model left out: its sharpness 0.024 put a grey slab over the walk
    assert not any(r['model'] == 't006r0301_00' for r in t['models'])


def test_the_tool_gives_the_table():
    world = os.environ.get('FIRERED_WORLD_JSON') or os.path.join(HERE, '..', '..', 'data', 'world.json')
    if not ROMFS or not os.path.isdir(ROMFS) or not os.path.exists(world):
        if skip("FIRERED_LETSGO_ROMFS is not set or no data/world.json: needs your own Let's Go files and FireRed data"):
            return
    t = table()
    rows = [dict(map=r['map'], area=r['area'], model=r['model']) for r in t['models']]
    have = register_areas.register(ROMFS, rows, log=lambda *a: None, released=t.get('released'))
    bad = register_areas.compare(t['models'], have)
    assert not bad, bad


if __name__ == '__main__':
    test_the_table_has_every_model_placed()
    test_compare_is_within_a_quarter_cell()
    test_chain_follows_firered_connections()
    test_pallet_keeps_its_released_root()
    test_cerulean_chains_from_route4_in_the_area04_frame()
    test_route24_and_route25_chain_from_cerulean_in_the_same_frame()
    test_vermilion_and_its_routes_are_placed_in_their_own_frames()
    test_the_tool_gives_the_table()
    print('ok')
