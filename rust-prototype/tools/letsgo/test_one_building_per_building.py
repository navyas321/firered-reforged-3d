"""BUG-487cc81a (Celadon Mansion's back door): one building for each of FireRed's buildings, never one for each of its doors (SF-4c), and no
stand-in's walls over or round a cell one comes out of an entry onto (SF-4d).

FireRed (pokefirered data/maps/CeladonCity/map.json:308-328, data/layouts/CeladonCity/map.bin; the same cells in world.json): the mansion's back
door is three warps into its 1F, (29, 5), (30, 4) and (31, 5). (30, 4) is a south arrow warp in the mansion's own north edge (metatiles
0x318..0x31E on x 27..33, the mansion's own columns), and the mansion's blocked cells (30, 5..10) join it to the front door (30, 11). The 0.20.2
import gave each warp a stand-in of its own: a Bill's house over the path north of the mansion, whose four walls stood round (30, 3), the cell one
steps out onto, with no wall or floor on it (so SF-4a listed nothing), and two rows of houses. Their one box covered the path. Route 23's gate
(pokefirered data/maps/Route23/map.json:150-163) has the same two kinds of warp, each with a door of its own in Let's Go's model: its first
took a stand-in, and its second a second gate beside it.

The FireRed facts read world.json (the game's made data, as test_field_footprints does). The last test reads a made import (FIRERED_LETSGO_ASSETS:
the folder that holds letsgo/scenery.json) and is skipped without it."""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import area_rules  # noqa: E402
import import_letsgo_field as imp  # noqa: E402
import register_areas  # noqa: E402
import world_fit  # noqa: E402
from test_area_rules import made_map  # noqa: E402

_WORLD = []


def world():
    if not _WORLD:
        _WORLD.append(register_areas.world())
    return _WORLD[0]


def entries(mid):
    maps = world()
    return maps[mid], world_fit.entries(maps[mid], maps)


def entry_at(es, at):
    return next(e for e in es if tuple(e['at']) == at)


# --- FireRed: which doors are one building's --------------------------------------------------------------------------------------------

def test_celadon_mansion_s_back_door_is_three_warps_in_its_own_north_edge():
    fm, es = entries('celadon')
    w = len(fm['tiles'][0])
    condo = [e for e in es if e['map'] == 'celadon_condo_1f']
    assert sorted(tuple(e['at']) for e in condo) == [(29.0, 5.0), (30.0, 4.0), (30.0, 11.0), (31.0, 5.0)]
    # the back door: a south arrow warp one walks onto from the path, on a notch of three cells one walks on in the mansion's top row
    assert fm['behaviors'][4 * w + 30] == 0x65 and fm['tiles'][4][27:34] == 'XX...XX'
    assert all(not area_rules.walkable(fm, x, 5) for x in (29, 30, 31))       # (29, 5) and (31, 5): warps on cells no one can stand on
    assert all(fm['tiles'][z][30] == 'X' for z in range(5, 11))              # the mansion's body between the back door and the front
    assert imp.exit_cells(fm, entry_at(es, (30.0, 4.0))) == [(29, 4), (30, 3), (31, 4)]
    assert imp.exit_cells(fm, entry_at(es, (30.0, 11.0))) == [(30, 12)]


def test_the_back_door_s_warps_and_the_front_door_are_one_building():
    fm, es = entries('celadon')
    front = entry_at(es, (30.0, 11.0))
    for at in ((29.0, 5.0), (30.0, 4.0), (31.0, 5.0)):
        assert imp.one_building(fm, front, entry_at(es, at)) and imp.one_building(fm, entry_at(es, at), front), at
    assert imp.one_building(fm, entry_at(es, (29.0, 5.0)), entry_at(es, (31.0, 5.0)))
    # the Department Store's two doors are one building too (BL-3285 draws it once by its own two doors)
    assert imp.one_building(fm, entry_at(es, (11.0, 14.0)), entry_at(es, (15.0, 14.0)))
    # a door of another building is not, however near: the Game Corner and its prize room, the Pokemon Center
    assert not imp.one_building(fm, entry_at(es, (34.0, 21.0)), entry_at(es, (39.0, 20.0)))
    assert not imp.one_building(fm, front, entry_at(es, (48.0, 11.0)))


def test_the_other_back_doors_of_one_house_are_its_own_and_two_cave_mouths_are_two():
    # Cerulean's two houses and Fuchsia's house 2 have their back door as Celadon Mansion has (a south arrow warp in the house's top row)
    for mid, front, back in (('cerulean', (10.0, 11.0), (10.0, 8.0)), ('cerulean', (30.0, 11.0), (31.0, 8.5)), ('fuchsia', (38.0, 31.0), (39.0, 28.5))):
        fm, es = entries(mid)
        assert imp.one_building(fm, entry_at(es, front), entry_at(es, back)), (mid, back)
    # Route 16's gate: one gate, four doors (its two lanes, each side); each lower door is joined to an upper one through the gate's body
    # (x 21..26; the box between the two west doors holds the open road, x 20, so those two are joined only through the east ones)
    fm, es = entries('route16')
    gate = {tuple(e['at']): e for e in es if e['map'] == 'route16_gate_1f'}
    assert sorted(gate) == [(20.0, 6.0), (20.0, 13.0), (27.0, 6.0), (27.0, 13.0)]
    assert imp.one_building(fm, gate[(20.0, 6.0)], gate[(27.0, 6.0)])
    assert imp.one_building(fm, gate[(27.0, 6.0)], gate[(20.0, 13.0)]) and imp.one_building(fm, gate[(20.0, 6.0)], gate[(27.0, 13.0)])
    assert not imp.one_building(fm, gate[(20.0, 6.0)], gate[(20.0, 13.0)])
    # Rock Tunnel's two mouths on Route 10 lead into one cave and are two openings in the rock, far apart: never one building
    fm, es = entries('route10')
    tunnel = [e for e in es if e['map'] == 'rock_tunnel_1f']
    assert len(tunnel) == 2 and not imp.one_building(fm, tunnel[0], tunnel[1])
    # nor are two doors whose cells FireRed's blocked cells do not join
    fm = made_map(['X.X', 'X.X', 'X.X'])
    a, b = dict(map='h', kind='house', cells=[(0, 0)]), dict(map='h', kind='house', cells=[(2, 2)])
    assert not imp.one_building(fm, a, b)
    fm = made_map(['XXX', 'X.X', 'XXX'])
    assert imp.one_building(fm, a, b) and not imp.one_building(fm, a, dict(b, map='other'))


def test_route_23_s_gate_is_one_building_with_two_warps_as_the_mansion_s_back_door():
    # pokefirered data/maps/Route23/map.json:150-163: (8, 153) a south arrow warp in the gate's top row, (9, 154) a blocked cell, both into
    # ROUTE22_NORTH_ENTRANCE; (9, 153), the way out beside the arrow, is the cell the second's own gate stood over
    fm, es = entries('route23')
    a, b = entry_at(es, (8.0, 153.0)), entry_at(es, (9.0, 154.0))
    assert a['arrow'] == 'down' and fm['tiles'][154][9] == 'X' and imp.one_building(fm, a, b)
    assert imp.exit_cells(fm, b) == [(9, 153)] and (9, 153) in imp.exit_cells(fm, a)


# --- SF-4c: which entry draws a building with several doors --------------------------------------------------------------------------------

def test_door_host_one_building_drawn_once_and_let_s_go_s_own_that_fit_stay():
    fm = made_map(['....', 'X.XX', 'XXXX', 'XX.X'])
    a = dict(at=(1, 1), cells=[(1, 1)], kind='gate', map='g')      # the arrow warp in the top row
    b = dict(at=(2, 3), cells=[(2, 3)], kind='gate', map='g')      # the building's other door, joined to it by the blocked cells
    rec_a, rec_b = dict(name='own_a'), dict(name='own_b')
    door_a, door_b = dict(node='door_a'), dict(node='door_b')
    own_tiles = {(1, 1): (rec_a, door_a), (2, 3): (rec_b, door_b)}
    stand_in = dict(rec=dict(name='stand_in'), door=dict(node='door_s'), cells=[])
    # (b's cell has no warp behaviour: no way in, so no building need stand at it: SF-4f is the next test's)
    assert not imp.usable_door(fm, b)
    # no door of its own: drawn by an entry with one, before that is placed, else by an entry already drawn
    assert imp.door_host(fm, b, None, [a, b], {(1, 1): own_tiles[(1, 1)]}, [])[0] is a
    assert imp.door_host(fm, b, None, [a, b], {}, [(a, 'stand_in', 'door_s', True, set())]) == (a, 'stand_in', 'door_s')
    assert imp.door_host(fm, b, None, [a, b], {}, []) is None
    # a door of its own on another of the building's doors, already drawn by a stand-in (Route 23): no second gate, whether a stand-in
    # or its own at D-617's best pinned fit (a cell one walks on under its walls) was placed for it
    drawn = [(a, 'stand_in', 'door_s', True, set())]
    assert imp.door_host(fm, b, own_tiles[(2, 3)], [a, b], own_tiles, drawn, placed=stand_in) == (a, 'stand_in', 'door_s')
    pinned = dict(rec=rec_b, door=door_b, cells=[(2, 2)])
    assert imp.door_host(fm, b, own_tiles[(2, 3)], [a, b], own_tiles, drawn, placed=pinned) == (a, 'stand_in', 'door_s')
    # its own that fits clean stays; and a building drawn by Let's Go's own keeps another own of the same FireRed building (Route 16's
    # gate is two of Let's Go's), as before
    clean = dict(rec=rec_b, door=door_b, cells=[])
    assert imp.door_host(fm, b, own_tiles[(2, 3)], [a, b], own_tiles, drawn, placed=clean) is None
    assert imp.door_host(fm, b, own_tiles[(2, 3)], [a, b], own_tiles, [(a, 'own_a', 'door_a', False, set())], placed=pinned) is None
    # another building's stand-in, however near, is not its host
    other = dict(a, map='h')
    assert imp.door_host(fm, b, own_tiles[(2, 3)], [other, b], own_tiles, [(other, 'stand_in', 'door_s', True, set())], placed=stand_in) is None


def test_a_door_one_goes_in_by_is_drawn_by_its_host_only_where_the_host_stands_at_it():
    # SF-4f (Route 16's east doors): b is a warp door now; its host draws it only when the host's footprint holds b's face cell (b itself)
    fm = made_map(['....', 'X.XX', 'XXXX', 'XX.X'])
    fm['behaviors'][3 * 4 + 2] = 0x69
    a = dict(at=(1, 1), cells=[(1, 1)], kind='gate', map='g')
    b = dict(at=(2, 3), cells=[(2, 3)], kind='gate', map='g')
    own_tiles = {(1, 1): (dict(name='own_a'), dict(node='door_a'))}
    assert imp.usable_door(fm, b) and imp.face_cells(fm, b) == [(2, 3)]
    short, whole = {(1, 2), (2, 2)}, {(1, 2), (2, 2), (2, 3)}
    assert imp.door_host(fm, b, None, [a, b], own_tiles, [(a, 'own_a', 'door_a', False, whole)]) == (a, 'own_a', 'door_a')
    assert imp.door_host(fm, b, None, [a, b], own_tiles, [(a, 'own_a', 'door_a', False, short)]) is None
    # its host with a door of its own not placed yet: WAIT, and none at the last
    assert imp.door_host(fm, b, None, [a, b], own_tiles, []) == imp.WAIT
    assert imp.door_host(fm, b, None, [a, b], own_tiles, [], final=True) is None
    # a stand-in host stopping short does not draw a door of its own either
    own_b = (dict(name='own_b'), dict(node='door_b'))
    placed = dict(rec=dict(name='x'), door=dict(node='y'), cells=[])
    assert imp.door_host(fm, b, own_b, [a, b], own_tiles, [(a, 'stand_in', 'door_s', True, short)], placed=placed) is None
    assert imp.door_host(fm, b, own_b, [a, b], own_tiles, [(a, 'stand_in', 'door_s', True, whole)], placed=placed) == (a, 'stand_in', 'door_s')


def test_firered_s_ways_in_their_faces_and_the_side_one_comes_out_on():
    fm, es = entries('celadon')
    back, left, right, front = (entry_at(es, at) for at in ((30.0, 4.0), (29.0, 5.0), (31.0, 5.0), (30.0, 11.0)))
    # pokefirered src/field_control_avatar.c:856-920: a warp fires only on a warp's behaviour; (29, 5) and (31, 5) are blocked cells of none
    assert imp.usable_door(fm, back) and imp.usable_door(fm, front) and not imp.usable_door(fm, left) and not imp.usable_door(fm, right)
    assert imp.face_cells(fm, back) == [(30, 5)] and imp.way_out_side(fm, back) == 'up'
    assert imp.face_cells(fm, front) == [(30, 11)]
    fm, es = entries('route16')
    west, east = entry_at(es, (20.0, 13.0)), entry_at(es, (27.0, 13.0))
    assert imp.way_out_side(fm, west) == 'left' and imp.face_cells(fm, west) == [(21, 13)]
    assert imp.way_out_side(fm, east) == 'right' and imp.face_cells(fm, east) == [(26, 13)]
    # the Safari Zone's way out to its entrance: (25, 30) and (26, 30) south arrows, (27, 30) a cell of no behaviour: one comes out north
    fm, es = entries('safari_zone_center')
    out = entry_at(es, (26.0, 30.0))
    assert imp.way_out_side(fm, out) == 'up' and imp.usable_door(fm, out)
    fm, es = entries('route23')
    assert not imp.usable_door(fm, entry_at(es, (9.0, 154.0))) and imp.way_out_side(fm, entry_at(es, (9.0, 154.0))) == 'up'
    # no arrow and the cells one walks on beside it on two sides as many: no side is asked
    fm = made_map(['...', 'X..', 'XXX'])
    assert imp.way_out_side(fm, dict(cells=[(1, 1)], at=(1, 1))) is None


# --- SF-4d: a stand-in never closes round the way out -----------------------------------------------------------------------------------

def walls(x0, x1, z0, z1, y1=1.0):
    """Four walls (vertical quads, no floor, no roof below head height) round a box, in cells: a house as SF-4a reads it."""
    quads = [((x0, z0), (x1, z0)), ((x1, z0), (x1, z1)), ((x1, z1), (x0, z1)), ((x0, z1), (x0, z0))]
    tris = []
    for (ax, az), (bx, bz) in quads:
        tris += [((ax, 0.0, az), (bx, 0.0, bz), (bx, y1, bz)), ((ax, 0.0, az), (bx, y1, bz), (ax, y1, az))]
    return [('bm_comwall01', t) for t in tris]


def house(name, opening):
    """A house of four walls x 1.6..4.4, z 0.6..3.5 with its door in its south wall (opening 'down') or its north wall ('up')."""
    tris = walls(1.6, 4.4, 0.6, 3.5)
    part = dict(key=(1, 0), kind='building', tris=tris, bbox=(1.6, 4.4, 0.6, 3.5))
    bbox = (2.6, 3.4, 3.3, 3.5) if opening == 'down' else (2.6, 3.4, 0.6, 0.8)
    door = dict(opening=opening, bbox=bbox, centre=((bbox[0] + bbox[1]) / 2, (bbox[2] + bbox[3]) / 2), node='door_' + name, parts=[(1, 0)], kind='house')
    return dict(doors=[door], name=name, aparts=[part]), door


class Models:
    def aparts(self, rec, trees=True):
        return rec['aparts']
    boxes = aparts

    def lighten(self, rec):
        pass


def back_door_map():
    """A path (rows 0..2) north of a building FireRed blocks (rows 3..7) with a south arrow warp at (3, 3) in its top row, as the mansion's."""
    fm = made_map(['........', '........', '........', 'XXX.XXXX', 'XXXXXXXX', 'XXXXXXXX', 'XXXXXXXX', 'XXXXXXXX'])
    fm['behaviors'][3 * 8 + 3] = 0x65
    return fm, dict(at=(3, 3), cells=[(3, 3)], kind='house', map='m', arrow='down')


def test_walls_close_round_the_cells_inside_them_and_an_opening_lets_the_walk_in():
    samples = {}
    for _, t in walls(1.6, 4.4, 0.6, 3.5):
        for s in world_fit.low_samples(t, 0.0):
            samples.setdefault((s[0] // world_fit.SUB, s[1] // world_fit.SUB), set()).add(s)
    inside = area_rules.walled_in(samples)
    assert {(2, 1), (3, 1), (3, 2), (2, 2)} <= inside and (0, 0) not in inside and (6, 2) not in inside
    assert area_rules.walled_in(samples, [(3, 2), (6, 6)]) == {(3, 2)}
    # SF-4a alone: a wall's foot is a line, under half of any cell: the house stands round (3, 2) and on no cell
    assert not any(len(ss) >= world_fit.SUB ** 2 / 2 for ss in samples.values())
    # an arch in the south wall at the ground (x 2.6..3.4 open): the walk goes in
    arch = [(n, t) for n, t in walls(1.6, 4.4, 0.6, 3.5) if not (min(v[2] for v in t) == max(v[2] for v in t) == 3.5)]
    arch += walls(1.6, 2.6, 3.5, 3.5) + walls(3.4, 4.4, 3.5, 3.5)
    open_samples = {}
    for _, t in arch:
        for s in world_fit.low_samples(t, 0.0):
            open_samples.setdefault((s[0] // world_fit.SUB, s[1] // world_fit.SUB), set()).add(s)
    assert area_rules.walled_in(open_samples, [(3, 2)]) == set()


def test_placed_cells_count_the_way_out_a_building_closes_round_only_when_asked():
    fm, entry = back_door_map()
    rec, door = house('a', 'down')
    src, dst = world_fit.door_face(door), world_fit.entry_face(entry, 'down')
    assert (src, dst) == ((3.0, 3.5), (3, 3.5))
    parts = rec['aparts']
    assert area_rules.placed_cells(parts, src, dst, 1.0, lambda x, z: 0.0, fm, entry['cells'])[0] == []
    cells, _ = area_rules.placed_cells(parts, src, dst, 1.0, lambda x, z: 0.0, fm, entry['cells'], closed=imp.exit_cells(fm, entry))
    assert cells == [(3, 2)]


def place(cands, pinned, base=False):
    fm, entry = back_door_map()
    strict = area_rules.STRICT_PLACED
    area_rules.STRICT_PLACED = False
    imp.reset_map_state()
    lines = []
    try:
        return imp.place_building(Models(), cands, entry, fm, lambda x, z: 0.0, log=lines.append, pinned=pinned, base=base), lines
    finally:
        area_rules.STRICT_PLACED = strict
        imp.reset_map_state()


def test_a_stand_in_whose_walls_close_round_the_way_out_is_never_placed():
    for pinned in (False, True):
        # the house that stands north of its door, on the path: SF-4a found no cell under its walls; it is no fit, and never kept at its best
        chosen, lines = place([house('a', 'down')], pinned)
        assert chosen is None, (pinned, chosen and chosen['rec']['name'], lines)
        # the same house with its door to the path stands on the blocked cells behind it and is placed
        chosen, _ = place([house('a', 'down'), house('b', 'up')], pinned)
        assert chosen is not None and chosen['rec']['name'] == 'b' and chosen['cells'] == [], pinned


def flat(x0, x1, z0, z1, y):
    """A flat roof, deck or canopy over x0..x1, z0..z1 at height y (model cells)."""
    return [('bm_comroof01', ((x0, y, z0), (x1, y, z0), (x1, y, z1))), ('bm_comroof01', ((x0, y, z0), (x1, y, z1), (x0, y, z1)))]


def test_a_stand_in_puts_nothing_over_a_cell_one_walks_on_at_any_height_but_over_its_own_way_out():
    # SF-4e (the Safari Zone's gatehouse stand-in: only roof and deck, 1.5 to 4.7 up, over six rows one walks on): a canopy 2 up over three
    # cells of the path north of the way in, (3, 0) to (3, 2), is no wall between a quarter tile and head height, but it is over cells
    # one walks on; above head height it may overhang the stand-in's own way out, (3, 2), and the cells in front of its door (round 4)
    fm, entry = back_door_map()
    rec, door = house('c', 'up')
    rec['aparts'][0]['tris'] = rec['aparts'][0]['tris'] + flat(2.3, 3.7, -3.4, 0.6, 2.0)
    src, dst = world_fit.door_face(door), world_fit.entry_face(entry, 'up')
    parts, g = rec['aparts'], (lambda x, z: 0.0)
    assert area_rules.placed_cells(parts, src, dst, 1.0, g, fm, entry['cells'])[0] == []
    assert area_rules.placed_cells(parts, src, dst, 1.0, g, fm, entry['cells'], tall=True)[0] == [(3, 0), (3, 1), (3, 2)]
    assert area_rules.placed_cells(parts, src, dst, 1.0, g, fm, entry['cells'], tall=True, apron={(3, 2)})[0] == [(3, 0), (3, 1)]
    assert imp.door_front_cells(door, src, dst, 1.0) == {(3, 3)} and imp.exit_cells(fm, entry) == [(3, 2)]
    for pinned in (False, True):
        # never placed, and never D-617's building kept at its best: no candidate fits, no stand-in
        chosen, lines = place([(rec, door)], pinned)
        assert chosen is None, (pinned, lines)
        chosen, _ = place([(rec, door), house('b', 'up')], pinned)
        assert chosen is not None and chosen['rec']['name'] == 'b'
    # the canopy over the way out alone: placed
    eave, edoor = house('e', 'up')
    eave['aparts'][0]['tris'] = eave['aparts'][0]['tris'] + flat(2.6, 3.4, -1.4, 0.6, 2.0)
    for pinned in (False, True):
        chosen, lines = place([(eave, edoor)], pinned)
        assert chosen is not None and chosen['rec']['name'] == 'e' and chosen['cells'] == [], (pinned, lines)
    # another building's cells count as cells one walks on: a roofed house over (3, 5) where a building already stands
    roofed, rdoor = house('r', 'up')
    roofed['aparts'][0]['tris'] = roofed['aparts'][0]['tris'] + flat(1.6, 4.4, 0.6, 3.5, 1.2)
    assert (3, 5) in area_rules.covered_cells(roofed['aparts'], world_fit.door_face(rdoor), dst, 1.0, g, tall=True)
    assert area_rules.placed_cells(roofed['aparts'], world_fit.door_face(rdoor), dst, 1.0, g, fm, entry['cells'], tall=True)[0] == []
    assert (3, 5) in area_rules.placed_cells(roofed['aparts'], world_fit.door_face(rdoor), dst, 1.0, g, fm, entry['cells'], tall=True,
                                             taken={(3, 5)})[0]


def test_a_stand_in_s_door_opens_to_the_way_out():
    # SF-4e: the mansion's back door is a south arrow: one comes out north, so a stand-in's door opens north ('up'), and one opening
    # south would stand over the way out; a candidate that does is not tried
    chosen, lines = place([house('a', 'down')], False)
    assert chosen is None and any('opening away from its way out (up)' in ln for ln in lines), lines


def test_the_bound_s_rule_is_next_0_17_0_s():
    # round 4 of #1093: where SF-4e places nothing, the way in keeps what next/0.17.0 gave it: `base` judges as next/0.17.0 did, the house
    # that stands round the way out placed (BUG-487cc81a's own case), which SF-4d and SF-4e place nowhere; import_map never restores such
    # a stand-in (SF-4d beats the bound: placed_cells with the way out `closed` finds it, as here)
    for pinned in (False, True):
        chosen, _ = place([house('a', 'down')], pinned, base=True)
        assert chosen is not None and chosen['rec']['name'] == 'a', pinned
        assert place([house('a', 'down')], pinned)[0] is None
        fm, entry = back_door_map()
        parts, src, dst = chosen['rec']['aparts'], chosen['src'], chosen['dst']
        assert area_rules.placed_cells(parts, src, dst, chosen['scale'], lambda x, z: 0.0, fm, entry['cells'], closed=imp.exit_cells(fm, entry))[0] == [(3, 2)]


def test_the_bound_measures_by_r_15_s_lift_when_asked_and_by_r_15a_s_otherwise():
    # R-15a (BUG-85342e11): only the ground under the cells one walks on lifts a building. `place_building` r15 measures as next/0.17.0 did
    # (R-15: the ground under every foundation vertex), for the bound (`bound_building`).
    fm, entry = back_door_map()
    rises = lambda x, z: 0.5 if z > 4.0 else 0.0      # the ground rises under the house's back, over the cells FireRed blocks (rows 4..7)
    strict = area_rules.STRICT_PLACED
    area_rules.STRICT_PLACED = False
    try:
        got = {}
        for base, r15 in ((False, False), (True, False), (True, True)):
            imp.reset_map_state()
            got[base, r15] = imp.place_building(Models(), [house('b', 'up')], entry, fm, rises, log=lambda *a: None, base=base, r15=r15)
    finally:
        area_rules.STRICT_PLACED = strict
        imp.reset_map_state()
    parts, src, dst = got[True, True]['rec']['aparts'], got[True, True]['src'], got[True, True]['dst']
    assert got[True, True]['dy'] == area_rules.sill_dy(parts, src, dst, 1.0, rises, 0.0) == 0.5, 'r15: every foundation vertex lifts it'
    r15a = area_rules.sill_dy(parts, src, dst, 1.0, rises, 0.0, area_rules.walked(fm))
    assert got[False, False]['dy'] == got[True, False]['dy'] == r15a == 0.0, 'otherwise R-15a'


def test_the_bound_s_building_takes_r_15a_s_lift_only_where_the_same_building_still_fits():
    # Cerulean Cave 1F (33, 22), Seafoam Islands 1F (6, 22) and (32, 22): judged at R-15a's lower lift their cave mouths stood on cells one walks
    # on, the bound's measure kept none, and they were not drawn. The bound keeps next/0.17.0's building at R-15's lift there, and lowers it
    # only where the same building fits (Victory Road 1F's mouth).
    a, door_a = house('a', 'up')
    b, door_b = house('b', 'up')
    real = imp.place_building
    def outcome(r15a):
        def place(models, cands, entry, fm, ground, log=print, pinned=False, taken=(), base=False, r15=False):
            assert base
            if r15:
                return dict(rec=a, door=door_a, keep={(1, 0)}, scale=1.0, dy=0.5)
            return r15a and dict(r15a, keep={(1, 0)}, scale=1.0, dy=0.0)
        imp.place_building = place
        try:
            return imp.bound_building(Models(), [(a, door_a)], {}, {}, lambda x, z: 0.0)
        finally:
            imp.place_building = real
    same = outcome(dict(rec=a, door=door_a))
    assert same['dy'] == 0.0 and not same.get('r15'), 'the same building fits at R-15a: lowered'
    for other in (None, dict(rec=b, door=door_b)):
        kept = outcome(other)
        assert kept['rec'] is a and kept['dy'] == 0.5 and kept['r15'], 'none or another at R-15a: next/0.17.0\'s building at R-15\'s lift'


def test_the_entry_s_own_building_at_its_best_fit_keeps_no_wall_on_its_way_out():
    # round 4 of #1093 (Route 6's and Route 23's gates): the entry's own building, kept at its best fit only because nothing fits clean, is
    # not kept when that fit has walls on a cell of its way out; by next/0.17.0's rule it is
    fm, entry = back_door_map()
    over = walls(1.6, 4.4, -0.4, 2.5) + flat(1.6, 4.4, -0.4, 2.5, 1.0)      # a low block over the way out (3, 2) and the path, its door the warp's face
    part = dict(key=(1, 0), kind='building', tris=over, bbox=(1.6, 4.4, -0.4, 2.5))
    door = dict(opening='down', bbox=(2.6, 3.4, 2.3, 2.5), centre=(3.0, 2.4), node='door_o', parts=[(1, 0)], kind='house')
    rec = dict(doors=[door], name='o', aparts=[part])
    for base, kept in ((False, False), (True, True)):
        chosen, lines = place([(rec, door, 'own')], True, base=base)
        assert (chosen is not None) == kept, (base, chosen and chosen['cells'], lines)
        assert not kept or (3, 2) in chosen['cells']


def test_the_entry_s_own_building_is_judged_as_before():
    # SF-4d is a stand-in's rule: the entry's own building, paired with it by its door, keeps its own measure (S-23, D-617)
    rec, d = house('a', 'down')
    chosen, _ = place([(rec, d, 'own')], False)
    assert chosen is not None and chosen['rec']['name'] == 'a'


# --- a made import ----------------------------------------------------------------------------------------------------------------------

def test_a_made_celadon_has_one_building_for_the_mansion_and_nothing_round_its_back_door():
    assets = os.environ.get('FIRERED_LETSGO_ASSETS')
    if not assets:
        try:
            import pytest
            pytest.skip('FIRERED_LETSGO_ASSETS is not set')
        except ImportError:
            return
    folder = os.path.join(assets, 'letsgo')
    fit = json.load(open(os.path.join(folder, 'scenery.json'), encoding='utf-8'))['celadon']['fit']
    by_tile = {tuple(b['tile']): b for b in fit['buildings']}
    for at in ((29.0, 5.0), (31.0, 5.0)):
        b = by_tile[at]
        assert b.get('shared') and b.get('host') == [30.0, 11.0] and (b['model'], b['door']) == (by_tile[(30.0, 11.0)]['model'], by_tile[(30.0, 11.0)]['door']), b
    # SF-4f: the back door one goes in by, (30, 4), is not drawn by the mansion, whose back stops short of (30, 5); no stand-in opening north
    # fits behind it (SF-4e), and next/0.17.0's there, Bill's house, stands round the cell one steps out onto (SF-4d beats the bound), so none
    # stands there
    # BUILDING-BACKS-1221: it stays undrawn by a building of its own, and now has a BACK (the mansion's own parts carried to its face): not the kit's panel
    assert (30.0, 4.0) not in by_tile and [30.0, 4.0] not in fit.get('no_building', []) and [30.0, 4.0] in [b_['tile'] for b_ in fit.get('backs', [])]
    assert not [b for b in fit['standins'] if tuple(b['tile']) in ((29.0, 5.0), (30.0, 4.0), (31.0, 5.0))]
    # the boxes the camera reads: none holds a cell of the path behind the mansion (x 27..41, rows 2 and 3)
    boxes = json.load(open(os.path.join(folder, 'celadon_height.json'), encoding='utf-8'))['buildings']
    held = [(x, z) for x in range(27, 42) for z in (2, 3) for x0, x1, z0, z1, _ in boxes if x0 <= x <= x1 and z0 <= z <= z1]
    assert held == [], held


# --- BUG-2071c0c1: the back ways into a building that SF-4c leaves to its front door's building have an opening to draw ---------------------

def test_the_opening_of_a_back_way_in_is_the_wall_face_its_arrow_walks_into():
    want = {'cerulean': [((10.0, 8.0), (10, 8), 'down', (10, 8.5)), ((31.0, 8.5), (31, 8), 'down', (31, 8.5))],
            'celadon': [((30.0, 4.0), (30, 4), 'down', (30, 4.5))],
            'fuchsia': [((39.0, 28.5), (39, 28), 'down', (39, 28.5))],
            'route10': [((2.0, 37.0), (2, 37), 'right', (2.5, 37))]}
    for mid, rows in want.items():
        fm, es = entries(mid)
        got = [(o['at'], o['cell'], o['side'], o['face']) for o in (imp.back_opening(fm, e) for e in es) if o]
        for row in rows:
            assert row in got, (mid, row, got)
    # a front door (a door cell, no arrow) has no such opening: it has its own doorway
    fm, es = entries('cerulean')
    assert imp.back_opening(fm, entry_at(es, (30.0, 11.0))) is None


def test_a_made_import_draws_an_opening_at_every_back_way_in_of_a_building():
    """BUG-2071c0c1: Cerulean's burgled house had an intact back wall where its back exit is. The made import lists an opening (a doorway frame, the host's
    wall cut, a dark inside) at each back way in, the cell the arrow points to; the host's glb holds the dark inside."""
    assets = os.environ.get('FIRERED_LETSGO_ASSETS')
    if not assets:
        try:
            import pytest
            pytest.skip('FIRERED_LETSGO_ASSETS is not set')
        except ImportError:
            return
    folder = os.path.join(assets, 'letsgo')
    scenery = json.load(open(os.path.join(folder, 'scenery.json'), encoding='utf-8'))
    want = {'cerulean': [(10.0, 8.0), (31.0, 8.5)], 'celadon': [(30.0, 4.0)], 'fuchsia': [(39.0, 28.5)], 'route10': [(2.0, 37.0)]}
    for mid, ats in want.items():
        if mid not in scenery:
            continue      # (a folder that holds only some of the maps)
        got = {tuple(b['tile']): b for b in scenery[mid]['fit'].get('back_openings', [])}
        for at in ats:
            assert at in got, (mid, at, sorted(got))
            host = [b for b in scenery[mid]['fit']['buildings'] if tuple(b['tile']) == tuple(got[at]['host'])]
            assert host, (mid, at)
