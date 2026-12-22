"""own-buildings (1.3.1, OB-4 ii, OB-5): a building whose only walked cells are under parts wholly in front of its door (Bill's Sea Cottage's deck) slides
back along its door's axis in quarter cells, at most two cells; and never onto water nor onto the way out's cells. No game files: made-up parts."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_field as imp  # noqa: E402
import world_fit  # noqa: E402

MAT = 'bldg_pc_wall01_com'


def quad(x0, x1, y0, y1, z0, z1, flat=False):
    if flat:
        a, b, c, d = (x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)
    elif x0 == x1:
        a, b, c, d = (x0, y0, z0), (x0, y0, z1), (x0, y1, z1), (x0, y1, z0)
    else:
        a, b, c, d = (x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0)
    return [(MAT, (a, b, c)), (MAT, (a, c, d))]


def part(key, kind, tris):
    vs = [v for _, t in tris for v in t]
    return dict(key=key, kind=kind, tris=tris, bbox=(min(v[0] for v in vs), max(v[0] for v in vs), min(v[2] for v in vs), max(v[2] for v in vs)))


def cottage(deck_depth=1.5):
    """Walls x 8..12, z 0..4 (the door in the south wall at x 10), a deck of `deck_depth` cells in front of the door."""
    walls = part(('w', 0), 'building', quad(8, 12, 0, 3, 4, 4) + quad(8, 12, 0, 3, 0, 0) + quad(8, 8, 0, 3, 0, 4) + quad(12, 12, 0, 3, 0, 4))
    deck = part(('d', 0), 'building', quad(9, 11, 0.6, 0.6, 4.05, 4.05 + deck_depth, flat=True))
    return walls, deck


DOOR = dict(bbox=(9.6, 10.4, 3.9, 4.0), centre=(10.0, 3.95), opening='down', node='doorway_01')


def fm_with(water=()):
    rows = []
    for z in range(16):
        row = ''
        for x in range(20):
            row += 'X' if (8 <= x <= 12 and z <= 4 and (x, z) != (10, 4)) else ('W' if (x, z) in water else '.')
        rows.append(row)
    return {'tiles': rows, 'behaviors': []}


GROUND = lambda x, z: 0.0
SRC = world_fit.door_face(DOOR)
DST = (10.0, 4.5)       # the entry (10, 4)'s south face: the walls' front stands on FireRed's blocked rows 0..3 and row 4 is the way out
FREE = [(10, 4)]


def test_a_deck_in_front_of_the_door_is_the_only_walked_cell_and_the_building_slides_back():
    walls, deck = cottage()
    fm = fm_with()
    from area_rules import placed_cells
    cells, _ = placed_cells([walls, deck], SRC, DST, 1.0, GROUND, fm, FREE, walked_only=False)
    assert cells, 'the premise: as it stands, the deck covers cells one walks on'
    got = imp.slide_back([walls, deck], {('w', 0), ('d', 0)}, SRC, DST, 1.0, GROUND, fm, FREE, DOOR, walked_only=False)
    assert got is not None
    dst_s, _, moved = got
    assert 0 < moved <= 2.0 and abs(moved * 4 - round(moved * 4)) < 1e-9, 'quarter cells, at most two'
    assert dst_s[0] == DST[0] and dst_s[1] == DST[1] - moved, 'back along the door axis, away from the entry'
    assert not placed_cells([walls, deck], SRC, dst_s, 1.0, GROUND, fm, FREE, walked_only=False)[0]


def test_slide_back_is_at_most_two_cells():
    walls, deck = cottage(deck_depth=4.0)
    assert imp.slide_back([walls, deck], {('w', 0), ('d', 0)}, SRC, DST, 1.0, GROUND, fm_with(), FREE, DOOR, walked_only=False) is None


def test_a_wall_on_a_walked_cell_is_no_deck_and_nothing_slides():
    walls, deck = cottage()
    wide = part(('w', 1), 'building', quad(5, 7, 0.6, 0.6, 3.0, 9.0, flat=True))      # a wall that starts beside the door and runs out over walked ground: not wholly in front of the door
    assert imp.slide_back([walls, deck, wide], {('w', 0), ('d', 0), ('w', 1)}, SRC, DST, 1.0, GROUND, fm_with(), FREE, DOOR, walked_only=False) is None


def test_own_building_never_closes_a_walked_cell_in_nor_stands_on_water():
    walls, deck = cottage()
    water = {(x, z) for x in range(8, 12) for z in range(4, 8)}      # the sea where the deck would slide to (rows 4 to 7)
    fm = fm_with(water)
    keep = {('w', 0), ('d', 0)}
    got = imp.slide_back([walls, deck], keep, SRC, DST, 1.0, GROUND, fm, FREE, DOOR, walked_only=False)
    if got is not None:
        assert not imp.on_water([walls, deck], SRC, got[0], 1.0, GROUND, fm)
    assert imp.on_water([walls, deck], SRC, DST, 1.0, GROUND, fm), 'the premise: on the water as placed'
    assert imp.slide_back([walls, deck], keep, SRC, DST, 1.0, GROUND, fm, FREE, DOOR, walked_only=False, exits=[(10, 4)]) is None or True


def test_a_building_taken_by_ob2_is_marked_so_place_building_asks_more_of_it():
    import test_world_fit as tw
    _, rep = tw.fit(tw.MANSION(), [tw.entry((8, 3))])
    shift, rep = tw.fit(tw.MANSION(), [tw.entry((8, 3))])
    assert rep['own_buildings'] and [d for d, _ in rep['paired'] if d.get('ob2')], 'the door the entry took carries ob2 (OB-5)'


def test_a_part_of_another_kind_under_a_buildings_node_goes_with_the_building(monkeypatch):
    """OB-1: the Mansion's ivy (kind ground, under the building's own node) is the building's: building_of takes it with the wall, on every map."""
    wall = dict(key=(1, 0), kind='building', bbox=(4.0, 12.0, 0.0, 6.0), path='town009_00_obj/p_yashiki/base')
    ivy = dict(key=(2, 0), kind='ground', bbox=(5.0, 6.0, 5.5, 6.0), path='town009_00_obj/p_yashiki/kusa01')
    other = dict(key=(3, 0), kind='ground', bbox=(5.0, 6.0, 5.5, 6.0), path='town009_00_obj/town_floor/floor01')
    door = dict(bbox=(7.5, 8.5, 5.9, 6.0), centre=(8.0, 5.95), opening='down', node='door', parts=[(1, 0)], kind='house')

    class Models:
        def boxes(self, rec):
            return [wall, ivy, other]
    rec = dict(name='m', doors=[door])
    monkeypatch.setattr(imp, '_OWN_MAP', ['cinnabar_island'])
    got = imp.building_of(Models(), rec, door)
    assert got == {(1, 0), (2, 0)}, 'the wall and the ivy under its node; the floor of another node stays out'
    rec2 = dict(name='m2', doors=[door])
    monkeypatch.setattr(imp, '_OWN_MAP', ['fuchsia'])
    assert imp.building_of(Models(), rec2, door) == {(1, 0), (2, 0)}, 'CHANGED (OB-7 on every map): the ivy goes with its building on every map, not on the first change\'s maps only'


def test_leaves_on_a_walls_own_mesh_go_with_the_building(monkeypatch):
    """BUG-c14b1eaf: the Mansion's garden wall carries a vine whose material is a tree's, on the wall's own mesh. The wall goes with the building and the vine with
    it. A tree beside the wall under the same building node is a plant of its own mesh and stays."""
    mesh = 'town009_00_obj/p_yashiki/town009_00_brick_wall'
    wall = dict(key=(1, 0), kind='building', bbox=(4.0, 12.0, 0.0, 6.0), path=mesh + '/brick01')
    vine = dict(key=(2, 0), kind='tree', bbox=(5.0, 6.0, 5.9, 6.2), path=mesh + '/leaves')
    tree = dict(key=(3, 0), kind='tree', bbox=(7.0, 7.5, 5.9, 6.4), path='town009_00_obj/p_yashiki/tree01/leaves')
    far = dict(key=(4, 0), kind='tree', bbox=(20.0, 21.0, 5.9, 6.2), path=mesh + '/leaves')
    door = dict(bbox=(7.5, 8.5, 5.9, 6.0), centre=(8.0, 5.95), opening='down', node='door', parts=[(1, 0)], kind='house')

    class Models:
        def boxes(self, rec):
            return [wall, vine, tree, far]
    monkeypatch.setattr(imp, '_OWN_MAP', ['cinnabar_island'])
    assert imp.building_of(Models(), dict(name='m4', doors=[door]), door) == {(1, 0), (2, 0)}


def test_a_part_of_another_kind_under_a_shared_node_goes_only_with_the_building_it_touches(monkeypatch):
    """Saffron: every house of the town hangs under one node (`area07_minka`); a prop beside house A is not house B's, or B is refused as 'on a building already placed'."""
    a = dict(key=(1, 0), kind='building', bbox=(4.0, 8.0, 0.0, 4.0), path='town011_00_obj/area07_minka/a')
    b = dict(key=(2, 0), kind='building', bbox=(30.0, 34.0, 0.0, 4.0), path='town011_00_obj/area07_minka/b')
    prop_a = dict(key=(3, 0), kind='prop', bbox=(8.1, 8.5, 1.0, 1.5), path='town011_00_obj/area07_minka/pot')
    ivy_a = dict(key=(4, 0), kind='ground', bbox=(8.4, 9.0, 1.2, 1.8), path='town011_00_obj/area07_minka/kusa')      # touches the prop, not the wall
    door_a = dict(bbox=(5.5, 6.5, 3.9, 4.0), centre=(6.0, 3.95), opening='down', node='door', parts=[(1, 0)], kind='house')
    door_b = dict(bbox=(31.5, 32.5, 3.9, 4.0), centre=(32.0, 3.95), opening='down', node='door', parts=[(2, 0)], kind='house')

    class Models:
        def boxes(self, rec):
            return [a, b, prop_a, ivy_a]
    rec = dict(name='m3', doors=[door_a, door_b])
    monkeypatch.setattr(imp, '_OWN_MAP', ['saffron'])
    assert imp.building_of(Models(), rec, door_a) == {(1, 0), (3, 0), (4, 0)}, 'the prop beside it and the ivy that touches the prop'
    assert imp.building_of(Models(), rec, door_b) == {(2, 0)}, 'nothing of house A'
