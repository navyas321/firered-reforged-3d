"""FireRed ends a way out with a row of door tiles one walks onto and draws its sand on past them, on BLOCKED cells (the walls letter `g`):
the made ground laid lawn there and the maker stood blocks of its own on it (BUG-5e1a7bc4, reports/forest-sand-design-1228.md)."""
import os

import numpy as np

import made_ground
import make_zone
import unseen
import made_land


def wood():      # a way out between trees, as the forests have it
    return dict(zone='z', kind='route', tileset='berry_forest',
                cells=['.....', '#...#', '#####', '#####', '#####'],
                walls=['     ', 't   t', 'tgggt', 'tgggt', 'tgggt'],
                floor=['ggggg', ' ppp ', '     ', '     ', '     '], floor_kinds={'g': 'grass', 'p': 'path'},
                doors=[dict(id='z:door:0', cells=[[1, 1], [2, 1], [3, 1]], dir='south', to='w')])


def lane():      # a way out between fences, as the Safari has it: the sand two wide
    return dict(zone='z', kind='route',
                cells=['......', '##...#', '######', '######'],
                walls=['      ', 'bb   b', 'bfggfb', 'bfggfb'],
                floor=['gggggg', '  ggg ', '      ', '      '], floor_kinds={'g': 'grass'},
                doors=[dict(id='z:door:0', cells=[[2, 1], [3, 1], [4, 1]], dir='south', to='w')])


def roles(zone):
    return {c: r for c, (h, r) in made_ground.surface(made_ground.laid(zone), {}).items()}


def test_the_sand_firered_blocks_past_a_way_out_is_named():
    assert made_ground.shut_sand(wood()) == {(x, z) for x in (1, 2, 3) for z in (2, 3, 4)}
    assert made_ground.shut_sand(lane()) == {(2, 2), (3, 2), (2, 3), (3, 3)}
    assert made_ground.shut_sand(dict(wood(), kind='cave')) == set()
    assert made_ground.shut_sand({k: v for k, v in wood().items() if k != 'walls'}) == set()
    walked = wood()
    walked['cells'][2] = '#...#'
    assert not {(1, 2), (2, 2), (3, 2)} & made_ground.shut_sand(walked)


def test_the_ground_of_a_way_out_s_sand_is_path_to_the_edge():
    for zone in (wood(), make_zone.way_open(wood())):
        got = roles(zone)
        assert {got[i, k] for i in range(2, 8) for k in range(4, 10)} == {'path'}
        assert {got[i, k] for i in (0, 1, 8, 9) for k in range(2, 10)} == {'grass'}
    got = roles(lane())
    assert {got[i, k] for i in range(4, 8) for k in range(4, 8)} == {'path'}
    assert {got[i, k] for i in (0, 1, 2, 3, 8, 9, 10, 11) for k in range(4, 8)} == {'grass'}


def test_no_wall_stands_on_the_sand_past_a_way_out():
    assert make_zone.kept_open(lane(), [(2, 2), (3, 2), (1, 2)]) == [(1, 2)]
    assert make_zone.kept_open(wood(), [(2, 3), (0, 3)]) == [(0, 3)]


def test_no_plant_stands_on_the_sand_past_a_way_out():
    dress = dict(floor=dict(grass='g'), wall='tree', wall_scale=0.3, wall_lift=0.0, wall_big=dict(scale=0.7, lift=0.0),
                 edges=dict(b=dict(model='hedge', length=1, top=0.0)), cover=dict(period=1, cells={(0, 0): [('bush', 0.0, 0.5, 0.5, 0.6)]}))
    for zone in (lane(), wood()):
        sand = made_ground.shut_sand(zone)
        out = make_zone.dressed(zone, dress, ground=False)
        assert not [p for p in out if (int(p['at'][0]), int(p['at'][2])) in sand and p['model'] != 'g']


def test_the_sand_past_a_way_out_is_no_wall_nobody_sees(tmp_path):
    os.makedirs(tmp_path / 'layers')
    (tmp_path / 'layers' / 'z.json').write_text('{}', encoding='utf-8')
    zone = lane()
    drawn = [dict(model='floor', at=[x, 0, z]) for z in range(4) for x in range(6)]
    flat = np.array([[[0, 0, 0], [1, 0, 0], [0, 0, 1]], [[1, 0, 0], [1, 0, 1], [0, 0, 1]]], float)
    real, unseen.parts = unseen.parts, lambda path: [('grass', flat)]
    try:
        named = set(unseen.cells(str(tmp_path), 'z', zone, drawn, [], own=False))
    finally:
        unseen.parts = real
    assert not named & made_ground.shut_sand(zone), named
    assert named, 'a fence cell floored as the walk beside it is still named'


def test_the_sand_takes_the_path_s_side_strips_and_none_between_it_and_the_door_row():
    """FireRed draws the outer columns as edge tiles with a rim: the walked path's strips, on the sides that meet grass."""
    dress = dict(floor=dict(grass='g', path='p0'), wall='tree', wall_scale=0.3, wall_lift=0.0, wall_big=dict(scale=0.7, lift=0.0),
                 path_sides={m: 'p%d' % m for m in range(1, 16)})
    zone = lane()
    zone['floor'][:2], zone['floor_kinds'] = ['ggpppg', '  ppp '], {'g': 'grass', 'p': 'path'}
    bit = lambda dx, dz: 1 << made_land.PATH_SIDES.index((dx, dz))
    got = {(int(p['at'][0]), int(p['at'][2])): p['model'] for p in make_zone.dressed(zone, dress, ground=False)}
    for z in (2, 3):
        assert got[2, z] == 'p%d' % bit(-1, 0) and got[3, z] == 'p%d' % bit(1, 0), got
    assert got[2, 1] == 'p%d' % bit(-1, 0), 'no strip between the door row and the sand past it'
    assert (3, 1) not in got


def test_the_sand_runs_on_past_a_way_out_and_no_bush_stands_across_it():
    """Safari Center (26, 7) and West (30, 7), (36, 7): FireRed's border bushes stood across the lane one step past the north edge."""
    zone = dict(lane(), width=6, height=4, border=['b'] * 4)
    zone['cells'], zone['walls'] = zone['cells'][::-1], zone['walls'][::-1]      # the way out northward
    zone['floor'], zone['doors'] = zone['floor'][::-1], []
    assert made_ground.shut_sand(zone) == {(2, 0), (3, 0), (2, 1), (3, 1)}
    dress = dict(floor=dict(grass='g', path='p'), wall='tree', wall_scale=0.3, wall_lift=0.0, edges=dict(b=dict(model='hedge', length=1, top=0.0)))
    pieces, _ = make_zone.bordered(zone, 'under', {}, dress)
    past = lambda x0, x1: [p['model'] for p in pieces if x0 <= p['at'][0] < x1 and -5 < p['at'][2] < 0]
    assert set(past(2, 4)) == {'p'}, sorted(set(past(2, 4)))
    assert set(past(0, 2)) - {'p', 'under'}, 'the bushes beside the lane stay'


def test_the_sand_past_a_way_out_has_the_rim_too():
    rim = made_ground.path_rim(made_ground.surface(made_ground.laid(wood()), {}))
    assert all((x, z / 2) in rim for x in (1.0, 4.0) for z in range(4, 11))
    zone = wood()
    zone['walls'] = ['     ', 'r   r', 'rgggr', 'rgggr', 'rgggr']
    raised = made_ground.path_rim(made_ground.surface(made_ground.laid(zone), {'r': 1.0}))
    assert not any((x, z / 2) in raised for x in (1.0, 4.0) for z in range(5, 11))
