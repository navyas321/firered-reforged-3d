"""SF-2: the roots table (letsgo_roots.json) is what register_areas.py finds.

test_the_tool_gives_the_table reads your own Let's Go files (FIRERED_LETSGO_ROMFS) and FireRed's world.json
(FR3D_GAME_DATA's world.json, else data/world.json) and is skipped without them; it registers every model again and fails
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
# D-895 (#849): a cave's root is now on the model's own cell grid, a whole cell plus a half (register_areas.search), but the shipped cave
# floors keep the quarter-cell roots they were placed with until cave-floors-shipped-roots-by-arrival-rule registers them again. The tool's
# root for each (the table's is the row's own): named, never skipped silently; any other root that moves still fails.
SHIPPED_CAVE_ROOTS = {('digletts_cave_b1f', 'r011d0101_00'): [-0.5, -0.5], ('victory_road_1f', 'r023d0101_00'): [-0.5, -0.5]}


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
        assert r['how'] in ('released', 'registration') or r['how'].startswith(('chain from ', 'registration, shared with ', 'arrival')), r
    # Ten areas: Pallet Town to Route 4, Mt. Moon's three floors each a map; Cerulean City (CE-1) the thirteenth map, Route 24 and Route 25 the fourteenth and fifteenth;
    # Diglett's Cave's three floors (V-4 and its south entrance's piece) the sixteenth to eighteenth; Route 5, Vermilion City, Route 6 and Route 11 (V-1) the nineteenth to twenty-second;
    # Celadon, Lavender, Fuchsia, Routes 7 to 10 and 12 to 18, Rock Tunnel's two floors and the Safari Zone's four parts (S45; East, North and West on the centre's GO Park model, D-1012) the twenty-third to forty-second.
    # Route 23, the Indigo Plateau and Victory Road's three floors (S8, 0.17.1) the forty-third to forty-seventh.
    # Maps batch 1 (recipe 35): Saffron and its border copy, Routes 19 and 20 the forty-eighth to fifty-first.
    # scenery-kanto-rest: Route 21's two halves, Cinnabar Island, Seafoam's five floors and Cerulean Cave's three the fifty-second to sixty-second.
    import import_letsgo_field as f
    k1 = ('pallet', 'route1', 'viridian', 'route2', 'route22', 'viridian_forest', 'pewter', 'route3', 'mt_moon_1f', 'route4', 'mt_moon_b1f',
          'mt_moon_b2f', 'cerulean', 'route24', 'route25', 'digletts_cave_north_entrance', 'digletts_cave_b1f', 'digletts_cave_south_entrance',
          'route5', 'vermilion', 'route6', 'route11', 'celadon', 'lavender', 'fuchsia', 'route7', 'route8', 'route9', 'route10', 'route12',
          'route13', 'route14', 'route15', 'route16', 'route17', 'route18', 'rock_tunnel_1f', 'rock_tunnel_b1f', 'safari_zone_center',
          'safari_zone_east', 'safari_zone_north', 'safari_zone_west')
    assert {r['map'] for r in t['models']} == set(k1) | set(f.S8_MAPS) | set(f.K1_MAPS) | (set(f.K2_MAPS) - set(__import__('cave_arrival').ROWLESS))      # D-899: two floors have no row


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
    world = register_areas.world_path()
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
    world = register_areas.world_path()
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


def test_the_stretch_4_and_5_rows_are_placed_and_every_map_is_known():
    """S45 (0.18.0): the outdoor maps of Celadon, Lavender, Rock Tunnel's outside, Routes 7 to 10 and 12 to 18, Fuchsia and the Safari Zone are in
    the field importer's MAPS; the rows with a model named from the RomFS folders were placed by register_areas.py beside the shipped rows (so
    `pending` is empty); no map is left in `todo` (the Safari Zone's East, North and West took the GO Park model as the Center did, D-1012)."""
    import import_letsgo_field as f
    t = table()
    placed = {r['map'] for r in t['models']}
    pending = {r['map'] for r in t.get('pending', [])}
    todo = {r['map'] for r in t.get('todo', [])}
    assert pending <= {'route11'} | set(__import__('import_letsgo_field').K1_MAPS)
    assert not todo, todo
    for r in t['models']:
        if r['map'] in f.S45_MAPS:
            assert r['model'].endswith('_00') and (r['area'].startswith('area') or r['area'] in ('r010d01', 'gogo_park')), r
    assert (placed & set(f.S45_MAPS)) | todo == set(f.S45_MAPS)
    assert set(f.S45_MAPS) <= set(f.MAPS) and not set(f.S45_MAPS) & set(f.V1_MAPS)
    models = [(r['map'], r['area'], r['model']) for r in t.get('pending', [])]
    assert len(models) == len(set(models))
    # the older maps' stand-ins never come from a later generation (their files stay what they were)
    assert [f.map_generation(m) for m in ('pallet', 'route11', 'route12')] == [0, 1, 2]


def test_the_stretch_8_rows_are_placed_and_every_map_is_known():
    """S8 (0.17.1): Route 23 (two models: its south and its north), the Indigo Plateau's outside and Victory Road's three floors are in the field
    importer's MAPS and were placed by register_areas.py beside the shipped rows (`pending` is empty). Route 23 and the plateau are one frame
    (area01: the plateau anchors, Route 23 chains from it by FireRed's connection and its two models share one root); each floor of Victory
    Road is a cave on its own registration."""
    import import_letsgo_field as f
    t = table()
    rows = {}
    for r in t['models']:
        rows.setdefault(r['map'], []).append(r)
    assert {r['map'] for r in t.get('pending', [])} <= {'route11'} | set(__import__('import_letsgo_field').K1_MAPS)
    assert set(f.S8_MAPS) == {'route23', 'indigo_plateau', 'victory_road_1f', 'victory_road_2f', 'victory_road_3f'}
    assert set(f.S8_MAPS) <= set(rows) and set(f.S8_MAPS) <= set(f.MAPS) and not set(f.S8_MAPS) & (set(f.V1_MAPS) | set(f.S45_MAPS))
    assert [f.map_generation(m) for m in ('route22', 'route12', 'route23', 'victory_road_2f')] == [0, 2, 3, 3]
    r23 = rows['route23']
    assert [r['model'] for r in r23] == ['road023_00', 'road023_2_00'] and r23[0]['root'] == r23[1]['root']
    assert r23[0]['band'][3] == 160 and r23[1]['band'][2] == 0 and r23[0]['band'][2] <= r23[1]['band'][3], 'the two models meet on the map'
    assert rows['indigo_plateau'][0]['model'] == 'town010_00' and r23[0]['how'].startswith('chain from indigo_plateau')
    for i in (1, 2, 3):
        (r,) = rows['victory_road_%df' % i]
        assert r['area'] == 'r023d01' and r['model'] == 'r023d010%d_00' % i and r['cave'] and (r['how'] == 'registration' if i == 1 else r['how'].startswith('arrival')), r
    for m in f.S8_MAPS:
        assert all(r['model'].endswith('_00') for r in rows[m])
    # a map's building stand-ins come from older maps and its own, never from its sisters or later ones
    assert f.map_generation('victory_road_1f') > f.map_generation('rock_tunnel_1f')


def test_new_rows_chain_from_the_rows_already_placed_and_leave_them_alone():
    """S45: register(..., fixed=table rows) places only the new rows: a frame holding a placed row is anchored on it (route a is placed, route b chains
    from it, settled); a frame with none is anchored on its sharpest new row and the rest chain from that; a new row no chain reaches is anchored
    on its own, the sharpest of such. Nothing is read from a RomFS: the file readers and the scoring are stood in for."""
    import types
    maps = dict(a=dict(id='a', tiles=['..'] * 4, connections=[dict(map='b', direction='right', offset=0)]),
                b=dict(id='b', tiles=['....'] * 4, connections=[dict(map='a', direction='left', offset=0)]),
                c=dict(id='c', tiles=['..'] * 4, connections=[dict(map='d', direction='down', offset=0)]),
                d=dict(id='d', tiles=['..'] * 4, connections=[dict(map='c', direction='up', offset=0)]),
                e=dict(id='e', tiles=['..'] * 4, connections=[]))
    saved = {k: getattr(register_areas, k) for k in ('world', 'load_model', 'is_cave', 'raster', 'search', 'sharpness', 'settle', 'score', 'bands')}
    sharp = {'road_c': 0.1, 'road_d': 0.4, 'road_e': 0.2, 'road_b': 0.9}
    try:
        register_areas.world = lambda: maps
        register_areas.load_model = lambda romfs, area, name: name
        register_areas.is_cave = lambda fm: False
        register_areas.raster = lambda m, cave: m
        register_areas.search = lambda r, fm, cave: (0.5, 7.0, 8.0)
        register_areas.sharpness = lambda r, fm, root, cave: sharp[r]
        register_areas.settle = lambda r, fm, start, cave, reach=3.0: (start[0] + 0.5, start[1])
        register_areas.score = lambda r, fm, root, cave, region=None: 0.5
        register_areas.bands = lambda fm, models: [[0, 1, 0, 1] for _ in models]
        placed = [dict(map='a', area='area01', model='road_a', root=[10.0, 20.0], how='released', band=[0, 2, 0, 4], cave=False, score=0.4, registration=[10.0, 20.0], sharpness=0.1)]
        new = [dict(map=m, area=a, model='road_' + m) for m, a in (('b', 'area01'), ('c', 'area02'), ('d', 'area02'), ('e', 'area03'))]
        out = {r['map']: r for r in register_areas.register(None, new, log=lambda *x: None, fixed=placed)}
    finally:
        for k, v in saved.items():
            setattr(register_areas, k, v)
    assert list(out) == ['b', 'c', 'd', 'e'], 'only the new rows come back'
    assert out['b']['how'] == 'chain from a, settled' and out['b']['chain_start'] == [8.0, 20.0]
    assert out['b']['root'] == [8.5, 20.0]
    # a frame of new rows only: d is the sharpest (0.4 against 0.1), so c chains from d
    assert out['d']['how'] == 'registration' and out['d']['root'] == [7.0, 8.0]
    assert out['c']['how'] == 'chain from d, settled'
    assert out['e']['how'] == 'registration'


def test_the_tool_gives_the_table():
    world = register_areas.world_path()
    if not ROMFS or not os.path.isdir(ROMFS) or not os.path.exists(world):
        if skip("FIRERED_LETSGO_ROMFS is not set or no data/world.json: needs your own Let's Go files and FireRed data"):
            return
    import import_letsgo_field as f
    t = table()
    row = lambda r: dict(map=r['map'], area=r['area'], model=r['model'])
    # Each batch was placed by main() beside every row before it (`pending`, fixed=those rows), which stay where they are: the shipped rows,
    # then S45's, S8's, maps batch 1's (K1_MAPS, #588) and scenery-kanto-rest's (K2_MAPS, #773). Registered again the same way, batch by batch.
    # (Maps batch 1's and kanto-rest's rows registered with the shipped rows as one batch take other frames: Route 20 and Cinnabar move.)
    later = set(f.S45_MAPS) | set(f.S8_MAPS) | set(f.K1_MAPS) | set(f.K2_MAPS)
    batches = [[r for r in t['models'] if r['map'] not in later]] + [[r for r in t['models'] if r['map'] in maps]
                                                                     for maps in (f.S45_MAPS, f.S8_MAPS, f.K1_MAPS, f.K2_MAPS)]
    assert sum(len(b) for b in batches) == len(t['models'])
    fixed, bad = [], []
    for rows in batches:
        have = register_areas.register(ROMFS, [row(r) for r in rows], log=lambda *a: None, released=t.get('released'), fixed=list(fixed) or None)
        got = {(h['map'], h['model']): h for h in have}
        want = {(r['map'], r['model']): r for r in rows}
        for b in register_areas.compare(rows, have):
            # D-895: the tool's root of a shipped cave floor kept by the table is the one named for it, to the hundredth, and its band is the table's.
            if b[3] is not None and SHIPPED_CAVE_ROOTS.get(b[:2]) == [round(float(v), 2) for v in b[3]] and got[b[:2]]['band'] == want[b[:2]]['band']:
                print('known (D-895): %s %s keeps %s; the tool gives %s' % (b[0], b[1], b[2], SHIPPED_CAVE_ROOTS[b[:2]]))
                continue
            bad.append(b)
        fixed += rows
    assert not bad, bad


def test_the_kanto_batch_1_rows_are_named_for_the_importer_until_they_are_placed():
    """Maps batch 1: every map of K1_MAPS has a row, placed or `pending`, and the importer's MAPS knows it."""
    import import_letsgo_field as f
    t = table()
    rows = {(r['map'], r['model']) for r in t['models'] + t['pending']}
    for m in f.K1_MAPS:
        assert m in f.MAPS, m
        assert any(r[0] == m for r in rows), 'no row for ' + m
    assert {r['map'] for r in t['pending']} <= set(f.MAPS)
    assert {m for m in f.MAPS if f.map_generation(m) == 4} == set(f.K1_MAPS)


def test_the_kanto_rest_rows_are_named_for_the_importer_and_take_the_strict_rules():
    """scenery-kanto-rest: Route 21, Cinnabar, the Seafoam floors and Cerulean Cave each have their one placed row (area, model, cave, how) and a
    MAPS entry, in generation 5, which keeps batch 1's strict rules. Seafoam's B3F and B4F take Let's Go's `_1` floors, where the currents run."""
    import import_letsgo_field as f
    t = table()
    rows = {}
    for r in t['models']:
        rows.setdefault(r['map'], []).append((r['area'], r['model'], r['cave'], r['how']))
    want = {
        'route21_north': ('area02', 'road021_00', False, 'chain from pallet, settled'),
        'route21_south': ('area02', 'road021_00', False, 'chain from route21_north, same model carried'),
        'cinnabar_island': ('area02', 'town009_00', False, 'chain from route20, settled'),
        'seafoam_islands_1f': ('r020d01', 'r020d0101_00', True, 'arrival'),
        'seafoam_islands_b1f': ('r020d01', 'r020d0102_00', True, 'arrival'),
        'seafoam_islands_b2f': ('r020d01', 'r020d0103_00', True, 'arrival'),
        'seafoam_islands_b3f': ('r020d01', 'r020d0104_1_00', True, 'arrival'),
        'cerulean_cave_1f': ('t004d01', 't004d0101_00', True, 'arrival'),
        'cerulean_cave_2f': ('t004d01', 't004d0102_00', True, 'arrival'),
    }
    import cave_arrival
    # D-899: Let's Go redrew Seafoam B4F and Cerulean Cave B1F; they have no row (cave_arrival.ROWLESS) and draw as a floor with no model
    assert set(f.K2_MAPS) == set(want) | set(cave_arrival.ROWLESS)
    assert not any(m in rows for m in cave_arrival.ROWLESS)
    for m, row in want.items():
        (got,) = rows.get(m)
        assert got[:3] == row[:3] and got[3].startswith(row[3]), (m, got)
        assert m in f.MAPS and f.map_generation(m) == 5, m
        # Route 21's two halves and Cinnabar take V-1's rules (`north`); the eight cave floors are terraced (MC-10: their floor is bent, never taken away).
        assert f.MAPS[m] == (dict(north=True) if m in ('route21_north', 'route21_south', 'cinnabar_island') else dict(terraced=True)), (m, f.MAPS[m])
    assert {m for m in f.MAPS if f.map_generation(m) == 5} == set(f.K2_MAPS)
    assert not t.get('pending'), 'every pending row is placed'


def test_a_rows_cave_is_firereds_underground_map():
    """SF-10 (scenery-kanto-rest): register_areas.is_cave reads FireRed's own map header, MAP_TYPE_UNDERGROUND, and every row of the table
    agrees with it on the real world.json (FR3D_GAME_DATA's world.json, else data/world.json; skipped without it)."""
    try:
        maps = register_areas.world()
    except FileNotFoundError as e:
        if skip('no FireRed world.json: %s' % e):
            return
    for r in table()['models']:
        assert r['cave'] == register_areas.is_cave(maps[r['map']]), (r['map'], r['cave'], maps[r['map']]['map_type'])
    assert register_areas.is_cave(dict(map_type='MAP_TYPE_UNDERGROUND'))
    assert not register_areas.is_cave(dict(map_type='MAP_TYPE_ROUTE'))


def test_a_caves_shadow_table_is_its_floor_and_outdoors_a_trees_shade():
    """kanto-rest-cave-floors-and-ladders: Seafoam's floor material (shadowtable02_t over its ground picture) is ground in a cave: the heightmap,
    the floor-face rule and the registration's floor read it; outdoors the same material stays the tree kind's shade."""
    import scenery_kinds
    assert scenery_kinds.kind('shadowtable02_t', cave=True) == 'ground'
    assert scenery_kinds.is_ground('shadowtable02_t', cave=True) and scenery_kinds.is_floor_face('shadowtable02_t', 1.0, cave=True)
    assert scenery_kinds.kind('shadowtable02_t') == 'tree' and not scenery_kinds.is_ground('shadowtable02_t')
    # Every other material keeps its kind in a cave.
    for name in ('cliff001_01_r020d01_grd002_01', 'grass08_3_com', 'greenblend01_com', 'ladder001_r023d01', 'sea_com'):
        assert scenery_kinds.kind(name, cave=True) == scenery_kinds.kind(name), name


def test_a_ladders_place_is_a_firered_ladder_cell():
    """MC-3 (kanto-rest-cave-floors-and-ladders): on the real world.json, Seafoam's floors' ladder places are exactly their warps on MB_LADDER cells:
    1F's three (10,6), (28,19), (31,4), not its holes (21,8), (30,8) (MB_FALL_WARP) nor its two ways out to Route 20; B3F's currents' warps
    (23,9), (24,9) and B4F's (8,17), (9,17) are none. Skipped without the world."""
    import import_letsgo_field as f
    try:
        maps = register_areas.world()
    except FileNotFoundError as e:
        if skip('no FireRed world.json: %s' % e):
            return
    places = lambda mid: sorted(c for c, _ in f.ladder_places(maps[mid]))
    assert places('seafoam_islands_1f') == [(10, 6), (28, 19), (31, 4)]
    assert places('seafoam_islands_b3f') == [(8, 14), (12, 9), (29, 5), (31, 4), (31, 16)]
    assert places('seafoam_islands_b4f') == [(15, 9), (32, 5)]
    assert places('cerulean_cave_b1f') == [(5, 7)]
    for mid in ('seafoam_islands_1f', 'seafoam_islands_b1f', 'seafoam_islands_b2f', 'seafoam_islands_b3f', 'seafoam_islands_b4f'):
        fm = maps[mid]
        w = len(fm['tiles'][0])
        assert all(fm['behaviors'][c[1] * w + c[0]] == 0x61 for c in places(mid)), mid

def test_a_write_that_fails_midway_leaves_the_table_byte_identical():
    import tempfile
    with tempfile.TemporaryDirectory() as d:
        path = os.path.join(d, "letsgo_roots.json")
        good = {"models": [{"map": "a", "root": [1, 2]}], "pending": []}
        register_areas.write_table(good, path)
        before = open(path, "rb").read()
        assert json.loads(before) == good
        # the second write fails after json.dump has begun: a set is not JSON
        bad = {"models": [{"map": "b"}], "pending": [], "oops": {1, 2}}
        try:
            register_areas.write_table(bad, path)
        except TypeError:
            pass
        else:
            raise AssertionError("the write of a value that is not JSON must raise")
        assert open(path, "rb").read() == before, "the table is as it was"
        assert os.listdir(d) == ["letsgo_roots.json"], "no half-written file is left beside it"
        # a good second write replaces the table whole
        register_areas.write_table({"models": [], "pending": []}, path)
        assert json.load(open(path, encoding="utf-8")) == {"models": [], "pending": []}

if __name__ == '__main__':
    test_the_table_has_every_model_placed()
    test_compare_is_within_a_quarter_cell()
    test_chain_follows_firered_connections()
    test_pallet_keeps_its_released_root()
    test_cerulean_chains_from_route4_in_the_area04_frame()
    test_route24_and_route25_chain_from_cerulean_in_the_same_frame()
    test_vermilion_and_its_routes_are_placed_in_their_own_frames()
    test_the_stretch_4_and_5_rows_are_placed_and_every_map_is_known()
    test_the_stretch_8_rows_are_placed_and_every_map_is_known()
    test_new_rows_chain_from_the_rows_already_placed_and_leave_them_alone()
    test_the_kanto_batch_1_rows_are_named_for_the_importer_until_they_are_placed()
    test_the_kanto_rest_rows_are_named_for_the_importer_and_take_the_strict_rules()
    test_a_rows_cave_is_firereds_underground_map()
    test_a_caves_shadow_table_is_its_floor_and_outdoors_a_trees_shade()
    test_a_ladders_place_is_a_firered_ladder_cell()
    test_the_tool_gives_the_table()
    test_a_write_that_fails_midway_leaves_the_table_byte_identical()
    print('ok')
