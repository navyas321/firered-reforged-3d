"""CE-1 to CE-6: the rules Cerulean City's outdoors needed (a bridge's deck as ground, rock stairs as a rise, water under a bridge,
the dry water, the kinds of Cerulean's materials). Hand-made maps and parts, pure Python: no game file is read.
usage: python test_cerulean_rules.py   (or pytest)
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import area_rules  # noqa: E402
import import_letsgo_field as f  # noqa: E402
import scenery_kinds as sk  # noqa: E402
import scenery_proof as sp  # noqa: E402

RES = 4


def fm_of(rows, stairs=(), **kw):
    w = len(rows[0])
    behaviors = [0] * (w * len(rows))
    for x, z in stairs:
        behaviors[z * w + x] = f.STAIRS
    return dict(id='t', tiles=rows, connections=[], behaviors=behaviors, **kw)


def grid_of(w, h, height):
    return [[height((i + 0.5) / RES - 0.5, (j + 0.5) / RES - 0.5) for i in range(w * RES)] for j in range(h * RES)]


def quad(name, x0, x1, z0, z1, y, y1=None):
    """Two triangles of a rectangle; y1: the height at the z1 side (a ramp), else flat."""
    y1 = y if y1 is None else y1
    a, b, c, d = (x0, y, z0), (x1, y, z0), (x1, y1, z1), (x0, y1, z1)
    return [(name, (a, b, c)), (name, (a, c, d))]


def part(tris, kind='bridge'):
    xs = [v[0] for _, t in tris for v in t]
    zs = [v[2] for _, t in tris for v in t]
    return dict(kind=kind, tris=tris, bbox=(min(xs), max(xs), min(zs), max(zs)), path='n', key=(0, 0))


# --- the kinds (CE-2) ---

def test_cerulean_materials_have_their_kinds():
    k = sk.kind
    assert k('streetlamp01_01_area05') == 'prop' and k('streetlamp01_02_area04_2') == 'prop'
    assert k('area02_tree01_tree_miki') == 'tree' and k('shadowtable01_t') == 'tree'
    for n in ('bridge01_area04_01', 'bridge01_area04_02', 'bridge02_area04'):
        assert k(n) == 'bridge' and sk.is_bridge(n), n
    assert sk.is_bridge_deck('bridge02_area04') and sk.is_bridge_deck('bridge01_area04_02') and not sk.is_bridge_deck('bridge01_area04_01')
    assert not sk.is_ground('bridge02_area04') and not sk.is_standing('bridge01_area04_01')
    assert k('bike01_t004r04') == 'building' and k('signboard01_03_area04') == 'building' and sk.is_building_sign('signboard01_03_area04')
    assert k('bm_signboard01_00') == 'sign' and not sk.is_building_sign('bm_signboard01_00') and k('signboard01_01_area02') == 'sign'
    assert k('fountain01_01_area04') == 'prop' and sk.is_fountain('fountain01_01_area04') and not sk.is_fountain('lamp01')
    assert k('stairs01_03_area04') == 'paving' and sk.is_ground('stairs01_03_area04')
    assert sk.door_kind('route25_sea_cottage') == 'house'
    for n in ('masaki_house01_area04', 'masaki_roof01_area04'):          # BILL's cottage outside (P2): a building of its own
        assert k(n) == 'building', n
    assert sk.door_kind('doorway_01_pc') == 'pc' and sk.door_kind('cerulean_gym') == 'gym'


def test_a_bridge_part_is_a_bridge_and_a_buildings_own_sign_is_a_building():
    deck = part(quad('bridge02_area04', 22, 25, 0, 4, 0.98), 'x')
    deck['kind'] = area_rules.part_kind(deck, False)
    assert deck['kind'] == 'bridge'
    # in a cave a sign's node makes its parts a sign (MC-4; outdoors as released, MC-8), but the Bike Shop's big sign is its building's
    sign = dict(path='root/signboard01', tris=quad('bldg_glass01', 0, 1, 0, 1, 0))
    assert area_rules.part_kind(sign, True) == 'sign'
    big_cave = dict(path='root/signboard01_03_area04', tris=quad('signboard01_03_area04', 0, 1, 0, 1, 0))
    assert area_rules.part_kind(big_cave, True) == 'building'
    big = dict(path='root/signboard01_03_area04', tris=quad('signboard01_03_area04', 0, 1, 0, 1, 0))
    assert area_rules.part_kind(big, False) == 'building'
    # a bridge is never a thing that stands: SF-5 never takes it away
    assert not area_rules.things([dict(deck, centre=(23.5, 2), low=0.98)])
    import world_fit
    assert world_fit.is_sign(dict(mats=['signboard01_03_area04'], path='x', verts=[])) is False
    assert world_fit.is_sign(dict(mats=['bm_signboard01_00'], path='x', verts=[])) is True


# --- rock stairs are a rise (CE-4) ---

ROWS = ['.' * 5] * 9          # a column of stairs at (1..3, 4): deck north (rows 0-3), town south (rows 5-8)
STAIRS = [(1, 4), (2, 4), (3, 4)]


def test_stairs_cells_and_their_neighbours_are_a_ledge_to_the_levelling():
    fm = fm_of(ROWS, STAIRS)
    assert f.stairs_cells(fm) == set(STAIRS) and f.stairs_cells(dict(tiles=ROWS)) == set()
    touch = f.ledge_touch(fm['tiles'], f.stairs_cells(fm))
    assert {(2, 3), (2, 5), (0, 4), (4, 4)} <= touch and (2, 2) not in touch and (2, 6) not in touch
    assert f.ledge_touch(fm['tiles']) == set()


def test_a_three_cell_rise_across_rock_stairs_is_kept():
    fm = fm_of(ROWS, STAIRS)
    g = grid_of(5, 9, lambda x, z: 0.98 if z < 3.5 else 0.0)          # the deck, then the town: a rise of 0.98 over the stairs row
    assert f.riser_pairs(fm, g, RES) == []                          # not a riser: the stairs are the rise
    before = [r[:] for r in g]
    f.level_walkable(fm, g, RES, log=lambda *_: None)
    assert g == before                                              # and nothing levels it away
    plain = fm_of(ROWS)
    g2 = grid_of(5, 9, lambda x, z: 0.98 if z < 3.5 else 0.0)
    assert f.riser_pairs(plain, g2, RES)                            # the same rise with no stairs is a riser
    f.level_walkable(plain, g2, RES, log=lambda *_: None)
    assert g2 != before


def test_stairs_with_no_rise_of_their_own_get_a_straight_slope():
    fm = fm_of(ROWS, STAIRS)
    g = grid_of(5, 9, lambda x, z: 0.8 if z < 3.5 else 0.0)           # FireRed's flat ground: no ramp across the stairs row
    assert f.stairs_slope(fm, g, RES, log=lambda *_: None) == 3
    s = lambda z: f.terrain.sample(RES, g, 2, z)
    assert s(3.4) > s(4.0) > s(4.6) > 0 and abs(s(4.0) - 0.4) < 0.05
    assert all(abs(g[j][i] - g[j][RES * 2 + 1]) < 1e-9 for j in range(4 * RES, 5 * RES) for i in range(RES * 2, RES * 3))   # same along the row


def test_stairs_the_model_already_steps_across_are_left_as_they_are():
    fm = fm_of(ROWS, STAIRS)
    g = grid_of(5, 9, lambda x, z: min(0.8, max(0.0, 0.8 * (4.9 - z) / 1.4)))      # Let's Go's own stairs
    before = [r[:] for r in g]
    assert f.stairs_slope(fm, g, RES, log=lambda *_: None) == 0
    assert g == before


def test_indigo_seam_stairs_whose_ground_is_a_landing_and_one_step_get_the_straight_slope():
    # indigo-seam (Indigo Plateau (10..12, 18), 1.3.0): the model's ground over the stairs cell is flat, then falls 0.37 at the cell's far edge; its middle lies within
    # STAIRS_FLAT of the straight slope, so it was read as "already rises" and left: a lip over the cell below. It rises across the stairs only where no step along it is over the
    # limit; a landing and a step is not a rise.
    fm = fm_of(ROWS, STAIRS)
    g = grid_of(5, 9, lambda x, z: 0.5 if z < 4.5 else 0.0)
    assert f.stairs_slope(fm, g, RES, log=lambda *_: None) == 3
    col = [f.terrain.sample(RES, g, 2, 3.0 + k / RES) for k in range(0, 4 * RES)]
    assert max(abs(a - b) for a, b in zip(col, col[1:])) <= f.CENTRE_STEP


def test_a_map_without_stairs_is_not_touched():
    fm = fm_of(ROWS)
    g = grid_of(5, 9, lambda x, z: 0.5)
    assert f.stairs_slope(fm, g, RES, log=lambda *_: None) == 0


# --- the bridge (CE-3) ---

def corridor():
    # rows 0-3: a deck at x 2-4 with rails (X) at x 1 and x 5, water W either side; row 4: the stairs; rows 5-7 the town
    rows = ['WXrrrXW'.replace('r', '.')] * 4 + ['.' * 7] + ['.' * 7] * 3
    return fm_of(rows, [(2, 4), (3, 4), (4, 4)])


def test_the_decks_highest_up_facing_triangle_is_the_walking_surface():
    fm = corridor()
    deck = part(quad('bridge02_area04', 1.5, 5.5, -0.5, 3.5, 0.98))
    under = part(quad('bridge02_area04', 1.5, 5.5, -0.5, 3.5, 0.9))           # a thick deck's underside
    rails = part(quad('bridge01_area04_01', 0.5, 1.5, -0.5, 3.5, 1.5))        # rails are not deck
    top = f.deck_surface([deck, under, rails], fm, RES)
    assert top and set(top.values()) == {0.98}
    cells = {(i // RES, j // RES) for j, i in top}
    assert cells == {(x, z) for x in (2, 3, 4) for z in range(4)}              # only the walkable cells; never a rail (X) cell
    other = part(quad('wall01', 0, 1, 0, 1, 3.0), 'building')
    assert f.deck_surface([other], fm, RES) == {}


def test_a_model_that_draws_two_maps_takes_the_root_of_the_map_made():
    # CE-8: town004_00 draws Cerulean and Route 24: one model in one place, so its root on Route 24 is its root on Cerulean moved by
    # FireRed's own offset between the maps (register_areas.carry), never a second settle
    import register_areas as ra
    maps = {'cerulean': dict(tiles=['.' * 48] * 40, connections=[dict(map='route24', direction='up', offset=2)]),
            'route24': dict(tiles=['.' * 24] * 36, connections=[dict(map='cerulean', direction='down', offset=-2)])}
    placed = {'cerulean': dict(model='town004_00', map='cerulean', root=(-83.75, 7.25))}
    other = dict(model='town004_00', map='route24')
    assert ra.carry(other, placed, maps)
    assert other['root'] == (-83.75 - 2, 7.25 + 36) == other['chain']
    assert ra.chain(maps, other['root'], 'route24', 'cerulean') == (-83.75, 7.25)      # and back: the same place
    assert not ra.carry(dict(model='road024_00', map='route24'), placed, maps)        # another model: its own root (chain, then settle)
    # the committed table agrees: every model that draws two maps has one place, in whichever map it is read
    table = ra.json.load(open(ra.TABLE, encoding='utf-8'))['models']
    world = ra.world_path()
    if os.path.exists(world):
        real = ra.world()
        by = {}
        for r in table:
            by.setdefault(r['model'], []).append(r)
        for name, rows in by.items():
            for r in rows[1:]:
                back = ra.chain(real, r['root'], r['map'], rows[0]['map'])
                if back is not None:
                    assert abs(back[0] - rows[0]['root'][0]) <= 0.01 and abs(back[1] - rows[0]['root'][1]) <= 0.01, (name, rows[0]['map'], r['map'])


def test_a_ramped_end_piece_gives_its_slope_and_a_wall_gives_nothing():
    fm = corridor()
    ramp = part(quad('bridge01_area04_02', 1.5, 5.5, 3.5, 4.5, 0.98, 0.2))
    top = f.deck_surface([ramp], fm, RES)
    assert top and max(top.values()) <= 0.98 and min(top.values()) < 0.98
    wall = part([('bridge02_area04', ((2, 0, 1), (2, 2, 1), (3, 2, 1)))])        # standing on edge: normal not up
    assert f.deck_surface([wall], fm, RES) == {}


def test_the_deck_beyond_a_seam_is_not_this_models():
    fm = corridor()
    deck = part(quad('bridge02_area04', 1.5, 5.5, -0.5, 3.5, 0.98))
    top = f.deck_surface([deck], fm, RES, skip=lambda x, z: z > 1.5)
    assert {j // RES for j, _ in top} <= {0, 1}


def test_a_bridge_footprint_and_its_rails_cover_their_cells():
    fm = corridor()
    rail = part(quad('bridge01_area04_01', 0.9, 1.1, -0.5, 3.5, 2.2))
    rail['tris'] += [('bridge01_area04_01', ((0.9, 0.9, -0.5), (1.1, 2.2, -0.5), (1.1, 2.2, 3.5)))]
    assert {(1, z) for z in range(4)} <= f.bridge_cover(fm, [t for _, t in rail['tris']], lambda x, z: 0.98)
    # a rail that stands no higher than the ground under it covers nothing
    assert f.bridge_cover(fm, [t for _, t in rail['tris']], lambda x, z: 2.2) == set()
    deck = part(quad('bridge02_area04', 1.5, 5.5, -0.5, 3.5, 0.98))
    fp = f.bridge_footprint([deck, part(quad('wall', 0, 9, 0, 9, 0), 'building')])
    assert {(x, z) for x in (2, 3, 4) for z in range(4)} <= fp and (0, 5) not in fp and (6, 7) not in fp


def test_the_deck_stands_as_far_above_the_ground_as_in_lets_go_on_firered_ground():
    fm = corridor()
    model = grid_of(7, 8, lambda x, z: 0.0)
    firered = grid_of(7, 8, lambda x, z: 2.0)                                # FireRed's own ground stands 2 tiles higher here
    assert abs(f.deck_shift(fm, model, RES, firered, RES) - 2.0) < 1e-6
    assert f.deck_shift(fm_of(['.' * 3] * 3), model, RES, firered, RES) == 0.0


# --- water (CE-3, CE-5) ---

def test_water_is_judged_by_a_triangles_middle_and_by_what_it_covers():
    wet = {(5, 5)}
    assert f.water_on_tiles([(4.5, 4.5), (5.5, 4.5), (5.0, 5.4)], wet)                 # its middle on a wet cell
    assert f.water_on_tiles([(0, 0), (20, 0), (0, 20)], wet)                           # a big one over it, its middle off it
    assert not f.water_on_tiles([(10, 10), (11, 10), (10, 11)], wet)


def test_ponds_of_the_cells_left_dry_only():
    fm = fm_of(['....W..', '..WW...', '.......'])
    g = lambda x, z: 1.0
    assert sum(len(p['set']) for p in area_rules.ponds(fm, g)) == 3
    only = area_rules.ponds(fm, g, {(4, 0)})
    assert [p['set'] for p in only] == [{(4, 0)}] and only[0]['level'] == 0.88


def test_the_proof_finds_wading_and_dry_water():
    fm = fm_of(['....', '.WW.', '....'])
    res = 2
    grid = [[0.0] * (4 * res) for _ in range(3 * res)]
    hj = dict(res=res, grid=grid, ponds=[])
    water = [[None] * (4 * res) for _ in range(3 * res)]
    ground = [[None] * (4 * res) for _ in range(3 * res)]
    assert sp.dry_water(fm, hj, water) == [(1, 1), (2, 1)]
    hj['ponds'] = [dict(level=-0.1, cells=[[1, 1], [2, 1]])]
    assert sp.dry_water(fm, hj, water) == []
    # water at the player's height over a walkable cell, no ground: wading
    water[1 * res + 1][0 * res + 1] = -0.1
    assert sp.water_under_player(fm, hj, water, ground) == [(0, 1)]
    ground[1 * res + 1][0 * res + 1] = 0.0                                              # a deck or ground at the player's feet: none
    assert sp.water_under_player(fm, hj, water, ground) == []
    water[1 * res + 1][0 * res + 1] = -2.0                                              # a river far below: none
    ground[1 * res + 1][0 * res + 1] = None
    assert sp.water_under_player(fm, hj, water, ground) == []


if __name__ == '__main__':
    for n, fn in sorted(globals().items()):
        if n.startswith('test_'):
            fn()
            print('ok', n)


def test_ce9_a_building_of_a_carried_model_is_drawn_by_exactly_one_map():
    import area_rules
    parts = [dict(key=(0, 1), kind='building', centre=(5.0, 5.0)), dict(key=(1, 1), kind='building', centre=(30.0, 5.0)),
             dict(key=(2, 1), kind='prop', centre=(30.0, 6.0)), dict(key=(3, 1), kind='ground', centre=(30.0, 7.0)),
             dict(key=(4, 1), kind='bridge', centre=(5.0, 7.0))]
    west = lambda c: -0.5 <= c[0] <= 23.5          # two maps of one frame: the model is drawn on both
    east = lambda c: 23.5 < c[0] <= 47.5
    drawn = lambda inside: {p['key'] for p in parts if p['kind'] == 'building' or p['kind'] == 'prop'} - area_rules.parts_beyond(parts, inside)
    assert drawn(west) == {(0, 1)} and drawn(east) == {(1, 1), (2, 1)}
    assert not (drawn(west) & drawn(east))
    assert area_rules.parts_beyond(parts, west) == {(1, 1), (2, 1)}          # ground and bridge pieces keep their own rules


def test_ce9_a_tree_of_a_carried_model_goes_or_stays_whole_by_where_its_trunk_stands():
    """town004_00 mesh 66 (0.20.2 Setup candidate): a tree on the edge between Cerulean and Route 24, its trunk's middle on Route 24's side and
    some crown cards' middles on Cerulean's. Judged part by part, Cerulean took the trunk and kept those cards (TreeCrownOwner). Now each map
    takes or keeps the whole tree by its trunk; a tree no part of which is a trunk (cards alone) by any of its parts; a part that knows no tree
    is judged alone, as before."""
    import area_rules
    tri = ((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 0.0, 1.0))
    trunk = [('area02_tree2_tree_miki', tri)]      # a part's triangles: (material, corners), as model_parts lists them
    crown = [('tree005_sha', tri)]
    parts = [dict(key=(66, 2799), kind='tree', centre=(24.0, 5.0), tree=(66, 2799), tris=trunk),
             dict(key=(66, 0), kind='tree', centre=(23.0, 5.0), tree=(66, 2799), tris=crown),
             dict(key=(66, 40), kind='tree', centre=(25.0, 5.0), tree=(66, 2799), tris=crown),
             dict(key=(66, 900), kind='tree', centre=(30.0, 5.0), tree=(66, 900), tris=crown),
             dict(key=(66, 950), kind='tree', centre=(23.0, 6.0), tree=(66, 900), tris=crown),
             dict(key=(5, 1), kind='prop', centre=(24.0, 7.0), tris=[('bench', tri)])]
    west = lambda c: -0.5 <= c[0] <= 23.5
    east = lambda c: 23.5 < c[0] <= 47.5
    gone_west, gone_east = area_rules.parts_beyond(parts, west), area_rules.parts_beyond(parts, east)
    # the trunk stands east: the whole tree is east's, none of it west's
    assert {(66, 2799), (66, 0), (66, 40)} <= gone_west and not {(66, 2799), (66, 0), (66, 40)} & gone_east
    # cards with no trunk: drawn by every map one of its cards stands on (never cut)
    assert not {(66, 900), (66, 950)} & gone_west and not {(66, 900), (66, 950)} & gone_east
    # a part with no tree: alone, by its own middle
    assert (5, 1) in gone_west and (5, 1) not in gone_east
    # every tree is whole on each side
    for gone in (gone_west, gone_east):
        for t in {p['tree'] for p in parts if p.get('tree')}:
            keys = {p['key'] for p in parts if p.get('tree') == t}
            assert keys <= gone or not keys & gone, (t, keys & gone)


def test_ce10_a_bridge_piece_is_never_cut_at_a_seam_between_two_models():
    import area_rules
    assert area_rules.seam_cuts('tree', True) and not area_rules.seam_cuts('tree', False)
    assert not area_rules.seam_cuts('bridge', True)          # the deck and its rails run on past the seam to the other model's pieces


def test_no_stone_stands_under_the_gate_in_the_doors_own_row():
    # BUG-39d0632d (Three Isle Port): the gate drawn at the way in is four cells wide, and a stone on each blocked cell beside the door stood out of it
    import world_fit
    wall = lambda x0, x1, z0, z1: [('n', 'bldg_wall01', ((x0, 0.0, z0), (x1, 1.0, z0), (x1, 0.0, z1))),
                                   ('n', 'bldg_wall01', ((x0, 0.0, z0), (x0, 1.0, z1), (x1, 0.0, z1)))]
    mouth = dict(path='letsgo/m_1.glb', building=True, mouth=True)
    house = dict(path='letsgo/m_0.glb', building=True)
    fm = dict(fm_of(['XXXXXXXXXX', 'XXXXXXXXXX', 'XXX.XXXXXX']), warps=[dict(at=[3, 2])])
    got = world_fit.mouth_door_cells(fm, [(mouth, wall(1.0, 5.0, 0.6, 2.5)), (house, wall(6.0, 9.0, 0.6, 2.5))])
    assert got == {(1, 2), (2, 2), (3, 2), (4, 2), (5, 2)}          # the door's row only, and only the gate's: the rock of row 1 stays for the fills


def test_cm1_a_cave_mouth_leaves_the_rock_round_its_door_to_the_fills():
    # receipts 12-06 #6 (Cerulean Cave): FireRed draws the mouth at (1,12) in rock; the stand-in's box takes no blocked cell out of the fills
    import world_fit
    wall = lambda x0, x1, z0, z1: [('n', 'bldg_wall01', ((x0, 0.0, z0), (x1, 1.0, z0), (x1, 0.0, z1))),
                                   ('n', 'bldg_wall01', ((x0, 0.0, z0), (x0, 1.0, z1), (x1, 0.0, z1)))]
    house, mouth = dict(path='letsgo/m_0.glb', building=True), dict(path='letsgo/m_1.glb', building=True, mouth=True)
    scenes = [(house, wall(5.6, 7.4, 0.6, 2.4)), (mouth, wall(-0.4, 2.4, 0.6, 2.4))]
    fm = fm_of(['XXXXXXXX', 'XXXXXXXX', 'XXXXXXXX'])
    assert world_fit.body_boxes(scenes) == [(5.6, 7.4, 0.6, 2.4, 1.0)]          # the box's fifth number is its roof height (D-862): the walls' top
    cells = world_fit.building_cells(fm, world_fit.body_boxes(scenes))
    assert cells == {(6, 1), (6, 2), (7, 1), (7, 2)}          # the house's cells only: none of the mouth's


def test_a_cell_the_way_ins_gate_stands_on_is_not_listed_as_an_invisible_wall(monkeypatch):
    # BUG-39d0632d, again (Three Isle Port): the fills no longer stood a stone under the gate, but <map>_walls.json still listed the two cells
    # beside the door as blocked sides nothing shows, and the game stood its own stone on each.
    import wall_faces
    import world_fit
    face = lambda ax, az, bx, bz: ('n', 'bldg_wall01', ((ax, 0.0, az), (ax, 1.0, az), (bx, 1.0, bz)))
    # a gate four cells wide whose end walls and back stand beside the two cells, nothing of it lying over them
    wall = [face(1.0, 1.5, 1.0, 2.5), face(5.0, 1.5, 5.0, 2.5), face(1.0, 1.5, 5.0, 1.5)]
    monkeypatch.setattr(world_fit, 'glb_triangles', lambda path, **k: list(wall))
    fm = dict(fm_of(['XXXXXXX', 'XXXXXXX', 'XXX.XXX', '.......']), warps=[dict(at=[3, 2])], cells=[0] * 28)
    entry = dict(scenes=[dict(path='letsgo/m_1.glb', building=True, mouth=True)])
    samples = wall_faces.map_samples('.', entry, fm, lambda x, z: 0.0, lambda *a, **k: [])
    assert not {(2, 2), (4, 2)} & set(wall_faces.bare_cells(fm, samples))
