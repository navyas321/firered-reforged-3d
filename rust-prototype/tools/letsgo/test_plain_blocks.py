"""plain-blocks (1.3.1): outdoors on Let's Go ground, a blocked rock or fence cell the import would draw nothing on (its fill dropped because it lay over a cell one walks
on, no donor fitting it, or a cell of the plain body of a building the game draws no slab for) takes a LOW thing of the map's own: a whole rock, fence or bush, at most
0.5 high at the scale it stands at, inside its own cell. Made-up parts; the Safari Zone's body is read from FireRed's world.json when it is there (skipped without)."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import door_rule  # noqa: E402
import game_data  # noqa: E402
import import_letsgo_field as F  # noqa: E402
from test_area_rules import made_map, rock_slab, stone_map  # noqa: E402

FLAT = lambda x, z: 0.0


def thing_of(p):
    return dict(kind=p['kind'], parts=[p], centre=p['centre'])


def tall_rock():
    return rock_slab((5, 5), 1.0, 1.8, 1.0, key=(0, 1))      # a boulder 1.8 high: no low thing


def low_rock(key=(0, 2), at=(9, 5)):
    return rock_slab(at, 0.9, 0.37, 0.9, key=key)      # Safari Center's rock with grass: 0.37 high


def test_a_dropped_cell_takes_a_low_thing_inside_its_own_cell():
    # a stone cell beside a walked cell: the one tall rock of the map is no low thing; the low rock is, and it stands on no walked cell
    fm = stone_map(['X.'], [105, 0])
    lows = area_rules.LowFills(fm, [], [('own', [tall_rock(), low_rock()])], FLAT)
    got = lows.pick(0, 0, 'rock')
    assert got is not None and got['low'] is True and got['cell'] == [0, 0]
    assert got['source']['parts'] == [[0, 2]], 'the low rock, never the tall one'
    t = thing_of(low_rock())
    assert area_rules._thing_high(t, got['scale']) <= area_rules.LOW_HIGH
    assert not area_rules.blocks_walk(fm, t, 0, 0, got['scale'], FLAT, {}, area_rules.ways_in(fm), 1.0, 1), 'inside its own cell: nothing over the walked cell'


def test_a_cell_no_donor_fits_takes_a_low_thing_and_the_fill_pass_left_it_with_none():
    # the map's only things are a fence panel 0.3 high: no rock for a rock cell (the fill pass gives it no source), and a low whole fence is the map's own thing
    fm = stone_map(['XX'], [105, 105])
    panel = piece_fence()
    out = area_rules.fill(fm, [[0.0, 0.0]], [('own', [thing_of(panel)])], [], ground=FLAT)
    assert [o['source'] for o in out] == [None, None], 'no rock in the models: the fill pass leaves both cells with no donor'
    got = area_rules.LowFills(fm, [('own', [thing_of(panel)])], [], FLAT).pick(1, 0, 'rock')
    assert got is not None and got['source']['parts'] == [[0, 7]] and got['low'] is True


def piece_fence():
    x0, x1, z0, z1, y0, y1 = 0.0, 1.2, 0.0, 0.1, 0.0, 0.3
    a, b, c, d = (x0, y0, z0), (x1, y0, z0), (x1, y1, z1), (x0, y1, z1)
    return dict(kind='fence', key=(0, 7), centre=(0.6, 0.05), bbox=(x0, x1, z0, z1), low=y0, path='', tris=[('roadfence01_com', (a, b, c)), ('roadfence01_com', (a, c, d))])


def test_a_walked_cell_never_takes_one_and_a_thing_that_would_lie_over_one_is_refused():
    fm = stone_map(['X.'], [105, 0])
    off = rock_slab((5, 5), 0.9, 0.3, 0.9, key=(0, 3))
    for i, (_, tri) in enumerate(off['tris']):      # its geometry lies a cell and a bit east of its own middle: over the walked cell once placed
        off['tris'][i] = (off['tris'][i][0], tuple((v[0] + 1.2, v[1], v[2]) for v in tri))
    lows = area_rules.LowFills(fm, [], [('own', [off])], FLAT)
    assert lows.pick(0, 0, 'rock') is None, 'it would lie over (1,0), a cell one walks on'
    took = F.give_low_things([dict(cell=[0, 0], kind='rock', source=None)], area_rules.LowFills(fm, [], [('own', [low_rock()])], FLAT), lambda f: True)
    assert took == {(0, 0)}, 'the same map with a rock that stays in its cell: served'


def test_a_tall_stretched_or_dropped_fill_is_replaced_by_the_low_thing_and_keeps_no_drop_flag():
    fm = stone_map(['XX'], [105, 105])
    fills = [dict(cell=[0, 0], kind='rock', scale=1.0, shrunk=False, intrudes=0, source=None, dropped=True),
             dict(cell=[1, 0], kind='rock', scale=1.0, stretch=2.5, mound=True, source=dict(model='own', parts=[[0, 1]], at=[5, 5], low=0.0, group=0, first=1))]
    took = F.give_low_things(fills, area_rules.LowFills(fm, [], [('own', [low_rock()])], FLAT), lambda f: True)
    assert took == {(0, 0), (1, 0)}
    for f in fills:
        assert f['low'] is True and 'dropped' not in f and 'stretch' not in f and 'mound' not in f and f['source']['parts'] == [[0, 2]]


def test_a_sign_or_tree_cell_is_not_touched():
    fills = [dict(cell=[0, 0], kind='sign', source=None), dict(cell=[1, 0], kind='tree', source=None, dropped=True)]
    fm = stone_map(['XX'], [105, 105])
    assert F.give_low_things(fills, area_rules.LowFills(fm, [], [('own', [low_rock()])], FLAT), lambda f: True) == set()


def test_no_low_thing_in_the_models_leaves_the_cell_as_it_was():
    fm = stone_map(['XX'], [105, 105])
    fills = [dict(cell=[0, 0], kind='rock', source=None, dropped=True)]
    assert F.give_low_things(fills, area_rules.LowFills(fm, [], [('own', [tall_rock()])], FLAT), lambda f: True) == set()
    assert fills[0].get('dropped') is True and fills[0]['source'] is None and 'low' not in fills[0]


def test_the_area_s_models_are_asked_when_the_map_has_none():
    fm = stone_map(['XX'], [105, 105])
    lows = area_rules.LowFills(fm, [], [('own', [tall_rock()])], FLAT, more=lambda: ([], [('area', [low_rock(key=(0, 9))])]))
    assert lows.pick(0, 0, 'rock')['source']['model'] == 'area'


def test_neighbouring_cells_do_not_stand_the_same_rock_when_there_is_another():
    fm = stone_map(['XX'], [105, 105])
    lows = area_rules.LowFills(fm, [], [('own', [low_rock(key=(0, 2)), low_rock(key=(0, 3), at=(12, 5))])], FLAT)
    a, b = lows.pick(0, 0, 'rock'), lows.pick(1, 0, 'rock')
    assert a['source']['parts'] != b['source']['parts']


def world():
    path = game_data.data_file('world.json', os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..'))
    if not os.path.exists(path):
        return None
    return {m['id']: m for m in json.load(open(path, encoding='utf-8'))['maps']}


def test_the_safari_zone_s_plain_body_takes_low_things_but_not_the_cells_behind_its_doorway():
    ms = world()
    if ms is None:
        print('skipped: no world.json')
        return
    fm = ms['safari_zone_center']
    body = door_rule.kit_body_cells(fm, ms, [[26.0, 30.0]])
    lets_go = [[27.128, 30.872, 22.188, 25.5]]      # the one building Let's Go draws on this map, in the north
    plain = door_rule.plain_body_cells(fm, ms, [[26.0, 30.0]], lets_go)
    assert len(body) == 80 and body - plain == {(24, 31), (25, 31), (26, 31), (27, 31)}, 'the door\'s own plain back stays; every other body cell takes a low thing'
    assert {(19, 30), (32, 30), (22, 33), (29, 31)} <= plain


def test_a_body_beside_a_building_let_s_go_drew_is_left_as_it_is():
    ms = world()
    if ms is None:
        print('skipped: no world.json')
        return
    fm = ms['safari_zone_center']
    beside = [[19.0, 21.0, 33.0, 34.0]]
    assert door_rule.plain_body_cells(fm, ms, [[26.0, 30.0]], beside) == set(), 'a real building\'s wall (a gate house, the Celadon Mansion\'s back): no low things'


def long_hedge(key=(0, 5)):
    return dict(rock_slab((5, 5), 3.1, 0.7, 1.1, key=key), kind='tree')      # Vermilion's hedge: 3.1 x 0.7 x 1.1, a bush of the map's own


def fills_of(cells):
    return [dict(cell=[x, z], kind='rock', source=None) for x, z in cells]


def test_a_run_of_three_blocked_cells_takes_the_hedge_once_at_its_own_size():
    # vermilion-quay-wedge (R15, D-1313): the gangway's foot took one hedge shrunk to a third PER CELL, three loose green cubes; the run takes it once, whole
    fm = stone_map(['XXX'], [105, 105, 105])
    fills = fills_of([(0, 0), (1, 0), (2, 0)])
    lows = area_rules.LowFills(fm, [('own', [thing_of(long_hedge())])], [], FLAT)
    took = F.give_low_things(fills, lows, lambda f: True)
    assert took == {(0, 0), (1, 0), (2, 0)}
    by = {tuple(f['cell']): f for f in fills}
    assert by[(1, 0)]['scale'] == 1.0 and by[(1, 0)]['low'] and by[(1, 0)]['source']['parts'] == [[0, 5]], 'the hedge at its own size on the run\'s middle cell'
    assert by[(0, 0)]['source'] is None and by[(2, 0)]['source'] is None, 'the other cells of the run draw nothing of their own: the hedge covers them'


def test_a_single_blocked_cell_whose_bush_would_be_a_toy_takes_the_made_hedge():
    # R15 (D-1313): a cell no run covers is not left bare and not a toy cube either: the made-by-rule hedge, a block of the cell's size
    fm = stone_map(['X.'], [105, 0])
    got = area_rules.LowFills(fm, [('own', [thing_of(long_hedge())])], [], FLAT).pick(0, 0, 'rock')
    assert got is not None and got['scale'] == 1.0 and got['low'] is True
    assert got['source']['model'] == area_rules.MADE_HEDGE and got['source']['made'] == 'hedge'
    small = dict(rock_slab((9, 5), 0.9, 0.4, 0.9, key=(0, 6)), kind='tree')
    got = area_rules.LowFills(fm, [('own', [thing_of(small)])], [], FLAT).pick(0, 0, 'rock')
    assert got['source']['parts'] == [[0, 6]] and got['scale'] == 1.0 and 'made' not in got['source'], 'a bush that fits at half its size or more is the map\'s own'


def test_the_made_hedge_is_a_block_the_cells_size_in_the_hedge_green():
    import tempfile
    import import_letsgo_rooms as rooms
    path = os.path.join(tempfile.mkdtemp(), 'hedge.glb')
    rooms.hedge_piece(path, 1.0, 1.0)
    lo, hi = rooms.glb_box(path)
    assert [round(v, 2) for v in lo] == [-0.5, 0.0, -0.5] and [round(v, 2) for v in hi] == [0.5, 0.45, 0.5], (lo, hi)
    assert len(rooms.gf2glb.GLB.__mro__) and rooms.HEDGE_GREEN[1] > rooms.HEDGE_GREEN[0]


def test_a_run_of_two_is_two_cells_and_a_thing_that_does_not_fit_the_run_goes_cell_by_cell():
    fm = stone_map(['XX'], [105, 105])
    fills = fills_of([(0, 0), (1, 0)])
    assert F.give_low_things(fills, area_rules.LowFills(fm, [('own', [thing_of(long_hedge())])], [], FLAT), lambda f: True) == {(0, 0), (1, 0)}
    assert all(f['source'] is not None and f['source'].get('made') == 'hedge' for f in fills), 'two cells: the cell by cell rule, each a made hedge where the bush would be a toy'
    fm = stone_map(['XXX'], [105, 105, 105])
    fills = fills_of([(0, 0), (1, 0), (2, 0)])
    wide = dict(rock_slab((5, 5), 5.0, 0.7, 1.0, key=(0, 8)), kind='tree')
    F.give_low_things(fills, area_rules.LowFills(fm, [('own', [thing_of(wide)])], [], FLAT), lambda f: True)
    assert all(f['source'] is not None and f['source'].get('made') != 'hedge' or f['scale'] == 1.0 for f in fills) and not any(f['source'] is None for f in fills), 'a thing longer than the run is not laid across it: cell by cell'
