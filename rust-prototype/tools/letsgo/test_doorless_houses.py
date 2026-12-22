"""doorless-houses: a house FireRed draws without a door takes a house, never a mound. Made-up town, the step run to its end. No game files."""
import os
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import doorless_houses  # noqa: E402

ROOF, WALL, FRONT, ROCK = (1, 2, 2, 3), (4, 5, 6, 7), (8, 9, 10, 11), 20


def town(houses, extra=(), w=20, h=10):
    """`houses`: (x, z, rows) of a 4 wide house drawn of the town's stamps with its top left cell at (x, z); `extra`: blocked cells of rock."""
    tiles = [['.'] * w for _ in range(h)]
    cells = [0] * (w * h)
    for x, z, rows in houses:
        for k, row in enumerate((ROOF, WALL, FRONT)[:rows] if rows < 4 else (ROOF, WALL, WALL, FRONT)):
            for i in range(4):
                tiles[z + k][x + i] = 'X'
                cells[(z + k) * w + x + i] = row[i]
    for x, z in extra:
        tiles[z][x] = 'X'
        cells[z * w + x] = ROCK
    return dict(tiles=[''.join(r) for r in tiles], cells=cells, map_type='MAP_TYPE_CITY', stone_metatiles=[ROCK, ROOF[0]])


DOOR = dict(kind='house', cells=[(2, 4)], at=(2.0, 4.0), map='m', arrow=None)      # the door house at x 1..4, z 1..4


def step(fm, taken=()):
    placed = []
    cells = doorless_houses.build('t', fm, [DOOR], taken, lambda e: placed.append(e) or True, log=lambda s: None)
    return placed, cells


def test_a_doorless_block_of_4_by_3_is_one_house_and_no_mound():
    fm = town([(1, 1, 4), (8, 5, 3)], extra=[(15, 2), (16, 2)])
    placed, cells = step(fm)
    assert [e['doorless'] for e in placed] == [(8, 11, 5, 7)], placed
    assert placed[0]['cells'] == [(9, 7)] and cells == {(x, z) for x in range(8, 12) for z in range(5, 8)}
    assert (15, 2) not in cells      # rocks stay rocks, and the roof FireRed lists as stone is still a roof


def test_a_block_a_placed_building_covers_stays():
    fm = town([(1, 1, 4), (8, 5, 3)])
    assert step(fm, taken={(x, z) for x in range(8, 12) for z in range(5, 8)}) == ([], set())


def test_houses_side_by_side_are_a_house_each():
    fm = town([(1, 1, 4), (8, 5, 3), (12, 5, 3)])
    assert [e['doorless'] for e in step(fm)[0]] == [(8, 11, 5, 7), (12, 15, 5, 7)]


def test_the_copy_is_the_row_house_else_the_nearest_own_house():
    entry = doorless_houses.entry_of((8, 11, 5, 7))
    own = {(2.0, 4.0): 'own'}
    assert doorless_houses.source(entry, [DOOR], own, lambda *a: 'row') == 'row'
    assert doorless_houses.source(entry, [DOOR], own, lambda *a: None) == 'own'
    assert doorless_houses.source(entry, [DOOR], {}, lambda *a: None) is None


def test_a_block_no_house_fits_keeps_its_fill():
    said = []
    assert doorless_houses.build('t', town([(1, 1, 4), (8, 5, 3)]), [DOOR], (), lambda e: False, log=said.append) == set()
    assert 'NO HOUSE FITS' in said[0]


def test_no_block_outside_a_town_is_taken():
    fm = town([(1, 1, 4), (8, 5, 3)])
    for kind in ('MAP_TYPE_ROUTE', 'MAP_TYPE_UNDERGROUND', 'MAP_TYPE_INDOOR'):
        assert step(dict(fm, map_type=kind)) == ([], set())


def test_a_hut_door_teaches_no_stamp():
    assert doorless_houses.blocks(town([(1, 1, 4), (8, 5, 3)]), [dict(DOOR, kind='hut')]) == []


def test_saffron_as_firered_draws_it_has_21_houses_each_on_blocked_cells_apart_front_to_the_street():
    # FireRed's own map data, no made map (skipped without it)
    import register_areas
    import world_fit
    try:
        maps = register_areas.world()
    except FileNotFoundError as e:
        pytest.skip(str(e))
    fm = maps['saffron']
    entries = world_fit.entries(fm, maps)
    boxes = doorless_houses.blocks(fm, entries)
    assert len(boxes) == 21 and (38, 42, 9, 11) not in boxes, boxes      # (that one is the Dojo, over its door)
    ways = {tuple(c) for e in entries for c in e['cells']}
    seen = set()
    for x0, x1, z0, z1 in boxes:
        cells = {(x, z) for x in range(x0, x1 + 1) for z in range(z0, z1 + 1)}
        assert all(fm['tiles'][z][x] == 'X' for x, z in cells), (x0, z0, 'a walked cell')
        assert not cells & seen and not cells & ways, (x0, z0, 'over another building')
        seen |= cells
        e = doorless_houses.entry_of((x0, x1, z0, z1))
        assert e['cells'][0][1] == z1 and x0 <= e['cells'][0][0] <= x1      # the door is in the south row
    # front to the street: south of each box is a walked cell or the hedge or fence along the street, never another house
    street = {30, 31, 238, 239, 781, 797, 798}      # Saffron's hedges and rails along its streets (and the town's edge)
    for x0, x1, z0, z1 in boxes:
        for x in range(x0, x1 + 1):
            assert (x, z1 + 1) not in seen and (fm['tiles'][z1 + 1][x] != 'X' or doorless_houses._meta(fm, x, z1 + 1) in street), (x, z1 + 1, doorless_houses._meta(fm, x, z1 + 1))


def test_a_copy_over_a_walked_cell_or_another_building_is_not_placed(monkeypatch):
    import import_letsgo_field as importer
    rec, door = {}, {}
    cands = [(rec, door, 'own')]
    pl = dict(rec=rec, door=door, cells=[], keep=set(), src=(0, 0), dst=(0, 0), scale=1.0)
    monkeypatch.setattr(importer, 'building_parts', lambda *a: [])
    monkeypatch.setattr(importer, 'reaches', lambda *a: True)
    monkeypatch.setattr(importer.area_rules, 'covered_cells', lambda *a, **k: [(9, 6)])
    entry = doorless_houses.entry_of((8, 11, 5, 7))
    for placed, taken, stands in ((pl, (), True), (dict(pl, cells=[(9, 8)]), (), False), (pl, [(9, 6)], False)):
        monkeypatch.setattr(importer, 'place_building', lambda *a, p=placed, **k: p)
        assert (importer.second_copy(None, cands, entry, {}, None, taken) is not None) == stands


def test_the_import_runs_the_step_and_puts_nothing_on_its_cells():
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8') as f:
        src = f.read()
    assert 'doorless = doorless_houses.build(mid, fm, all_entries, occupied, place_doorless, log=log)' in src
    assert 'mound_cells -= doorless' in src and "heights['cover'][z][x] = 1.0      # doorless-houses" in src
    assert 'second = row_copy = doorless_copy(models, src, e, fm, ground_final)' in src      # (doorless-fit: its own test reads the game's files)


def test_a_house_that_leads_nowhere_is_no_landmark_and_asks_no_room_its_name():
    """The made door leads into no room (map None): the first import of 1.3.2 stopped Celadon and Saffron on a question about that room's name."""
    import import_letsgo_field as field
    assert not field.landmark(doorless_houses.entry_of((8, 11, 5, 7)))
    assert field.landmark(dict(kind='house', map='pallet_town_lab')) and not field.landmark(DOOR)


def test_the_made_entry_goes_through_the_importers_own_placement():
    # second_copy and place_building as the import runs them, nothing stubbed: the made entry leads nowhere (no map), which landmark() reads
    import import_letsgo_field as importer
    from test_area_rules import made_map
    from test_gate_slide import solid
    door = dict(opening='down', bbox=(1.0, 2.0, 2.875, 3.0), centre=(1.5, 2.9375), node='door', parts=[(1, 0)], kind='house')
    rec = dict(doors=[door], name='town')
    parts = [solid((1, 0), 0.0, 4.0, 0.0, 3.0, 2.0)]

    class Models:
        def aparts(self, r, trees=True):
            return parts
        boxes = aparts

        def lighten(self, r):
            pass
    box = (3, 6, 1, 3)
    rows = [''.join('X' if 3 <= x <= 6 and 1 <= z <= 3 else '.' for x in range(10)) for z in range(6)]
    entry = doorless_houses.entry_of(box)
    assert entry['map'] is None and importer.landmark(entry) is False
    got = importer.second_copy(Models(), [(rec, door, 'own')], entry, made_map(rows), lambda x, z: 0.0)
    assert got is not None and got['cells'] == []


def test_a_wide_house_learned_from_two_wide_door_houses_is_found_without_a_door():
    # Cerulean, north of (40,12): FireRed's wide house (six cells, its door the third) stood with no door and wore rock mounds; the ends were read only from
    # four-wide houses with the door second.
    w, h = 30, 10
    tiles, cells = [['.'] * w for _ in range(h)], [0] * (w * h)
    rows = ((30, 31, 31, 31, 31, 32), (33, 34, 34, 34, 34, 35), (36, 37, 38, 39, 40, 41))

    def put(x, z):
        for k, row in enumerate(rows):
            for i, m in enumerate(row):
                tiles[z + k][x + i], cells[(z + k) * w + x + i] = 'X', m
    put(1, 1)
    put(9, 1)
    put(20, 5)
    fm = dict(tiles=[''.join(r) for r in tiles], cells=cells, map_type='MAP_TYPE_CITY')
    doors = [dict(kind='house', cells=[(x, 3)], at=(float(x), 3.0), map='m', arrow=None) for x in (3, 11)]
    assert doorless_houses.blocks(fm, doors) == [(20, 25, 5, 7)]
    # Fuchsia (24,5): a way in two rows under the block, through a blocked row, makes it that building's upper rows
    under = dict(fm, tiles=fm['tiles'][:8] + [fm['tiles'][8][:20] + 'XXXXXX' + fm['tiles'][8][26:]] + fm['tiles'][9:])
    assert (20, 25, 5, 7) not in doorless_houses.blocks(under, doors + [dict(kind='gate', cells=[(23, 9)], at=(23.0, 9.0), map='g', arrow=None)])
    assert (20, 25, 5, 7) not in doorless_houses.blocks(fm, doors[:1]), 'one house is no stamp'
