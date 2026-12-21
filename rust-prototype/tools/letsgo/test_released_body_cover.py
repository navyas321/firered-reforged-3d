"""pallet-cube-cells (D-1273, G3; coordinator's pick): a blocked stone cell inside the FireRed body of a building Let's Go draws is that building's cell: no
cube, nothing drawn, still blocked. Pallet's lab is 5 cells wide in Let's Go and 7 in FireRed: its east two columns, (18..19,10..13), stood a cube each.
Pallet is a released map (its height file is the released importer's), so the step is a post step on <map>_height.json, as add_roof_heights."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import door_rule  # noqa: E402
import import_letsgo_field as f  # noqa: E402
import test_walk_ground as tw  # noqa: E402

LAB_EAST = {(x, z) for x in (18, 19) for z in range(10, 14)}


def world_or_none():
    import register_areas
    try:
        return register_areas.world()
    except FileNotFoundError as e:
        print('skipped:', e)
        return None


def pallet_fm(ms):
    fm = ms['pallet']
    return fm, len(fm['tiles'][0])


def test_the_bodies_of_pallets_buildings_hold_the_labs_east_columns():
    ms = world_or_none()
    if ms is None:
        return
    fm, w = pallet_fm(ms)
    body = door_rule.drawn_body_cells(fm, ms)
    assert LAB_EAST <= body
    stone = set(fm['stone_metatiles'])
    assert all((fm['cells'][z * w + x] & 0x3ff) in stone for x, z in LAB_EAST)


def test_the_step_covers_exactly_those_cells_of_pallet_and_leaves_route_1_and_the_rest_as_they_are(tmp_path=None):
    import tempfile
    ms = world_or_none()
    if ms is None:
        return
    fm, w = pallet_fm(ms)
    out = tempfile.mkdtemp()
    cover = [[0.0] * w for _ in fm['tiles']]
    for z, row in enumerate(fm['tiles']):                      # what the released importer wrote: building cells covered, the lab's east columns bare
        for x, ch in enumerate(row):
            if ch == 'X' and (x, z) not in LAB_EAST and (fm['cells'][z * w + x] & 0x3ff) in set(fm['stone_metatiles']):
                cover[z][x] = 1.0
    for mid in ('pallet', 'route1'):
        c = cover if mid == 'pallet' else [[0.25] * len(ms[mid]['tiles'][0]) for _ in ms[mid]['tiles']]
        json.dump(dict(res=4, cover=c), open(os.path.join(out, mid + '_height.json'), 'w'))
    f.released_body_cover(out, ms, log=lambda *_: None)
    got = json.load(open(os.path.join(out, 'pallet_height.json')))['cover']
    assert {(x, z) for z, row in enumerate(got) for x, v in enumerate(row) if v != cover[z][x]} == LAB_EAST
    assert all(got[z][x] == 1.0 for x, z in LAB_EAST)
    assert json.load(open(os.path.join(out, 'route1_height.json')))['cover'] == [[0.25] * len(ms['route1']['tiles'][0]) for _ in ms['route1']['tiles']]


def test_a_cell_outside_every_body_keeps_its_cube():
    ms = world_or_none()
    if ms is None:
        return
    fm, w = pallet_fm(ms)
    assert (0, 0) not in door_rule.drawn_body_cells(fm, ms)


def test_the_row_names_pallet():
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery')
    row = json.load(open(os.path.join(root, 'a-building-body-firered-has-more-of-gets-no-cube.json'), encoding='utf-8'))
    assert row['at'] == '1.2.2' and row['areas'] == ['pallet']


# ---- cobble-all-maps (D-703; the coordinator's pick B for the 59 building-body cells, 12-21) ----
FOREST_NORTH = {(2, 5), (9, 6), (9, 7), (10, 6), (10, 7), (10, 8), (10, 9)}
FOREST_SOUTH = {(26, 67), (26, 68), (27, 68), (28, 68), (29, 68), (30, 68), (31, 68), (32, 67), (32, 68)}


def _bare(fm, value=0.0):
    return [[value] * len(fm['tiles'][0]) for _ in fm['tiles']]


def test_a_building_body_cell_on_a_map_outside_the_released_two_gets_cover_and_nothing_is_drawn():
    ms = world_or_none()
    if ms is None:
        return
    fm = ms['viridian_forest']
    cover = _bare(fm)
    got = f.cover_bare_bodies(fm, ms, cover, log=lambda *_: None)
    assert (FOREST_NORTH | FOREST_SOUTH) <= set(got), 'the two gate houses of Viridian Forest'
    assert all(cover[z][x] == 1.0 for x, z in got)
    assert not (set(got) - set(door_rule.drawn_body_cells(fm, ms))), 'only cells of a building body'


def test_a_cell_a_model_wall_covers_is_left_alone_and_so_is_a_cell_already_over_half():
    ms = world_or_none()
    if ms is None:
        return
    fm = ms['viridian_forest']
    cover = _bare(fm)
    for x, z in FOREST_NORTH:
        cover[z][x] = 0.5
    got = set(door_rule.bare_body_cells(fm, ms, cover))
    assert not (got & FOREST_NORTH) and FOREST_SOUTH <= got


def test_a_door_cell_and_a_rock_tile_outside_a_body_keep_what_they_have():
    ms = world_or_none()
    if ms is None:
        return
    for mid in ('viridian_forest', 'safari_zone_center', 'vermilion', 'kindle_road', 'route2'):
        fm = ms[mid]
        got = set(door_rule.bare_body_cells(fm, ms, _bare(fm)))
        assert not ({tuple(w['at']) for w in fm['warps']} & got), mid + ': a warp (door) cell is walked, no cover is given to it'
        assert all(fm['tiles'][z][x] == 'X' for x, z in got), mid
    kindle = ms['kindle_road']
    assert not ({(11, 5), (12, 5)} & set(door_rule.bare_body_cells(kindle, ms, _bare(kindle)))), 'Kindle Road: rock stairs (MB_ROCK_STAIRS), no building: its block stays'


def test_rooms_and_caves_are_not_touched():
    ms = world_or_none()
    if ms is None:
        return
    indoor = next(m for m in ms.values() if m.get('indoor') and m['warps'])
    assert door_rule.bare_body_cells(indoor, ms, _bare(indoor)) == []


def test_the_row_names_exactly_the_maps_the_rule_changes_on_the_1_2_1_world():
    """The maps the rule changes = the maps whose building bodies hold a blocked stone cell that 1.2.1's files left a cube on (the census of the shipped
    height files, fixer notes cobble-count: viridian_forest 16, route2 44 (the gate house #1355 draws may cover most), safari_zone_center 40, vermilion 3;
    celadon's 21 are covered by a model's wall and Pallet is the other row). Every one of them has body cells to cover on the world data; maps with none
    may not be in the row."""
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery')
    row = json.load(open(os.path.join(root, 'a-building-body-firered-has-more-of-gets-no-cube-on-any-map.json'), encoding='utf-8'))
    assert row['at'] == '1.2.2' and row['areas'] == ['route2', 'safari_zone_center', 'vermilion', 'viridian_forest']
    ms = world_or_none()
    if ms is None:
        return
    for mid in row['areas']:
        fm = ms[mid]
        assert door_rule.bare_body_cells(fm, ms, _bare(fm)), mid + ' has no building-body stone cell the rule could cover'


# ---- the importer hook and the walls file (cobble-all-maps, second part: found 12-21 reading models.rs: the game zeroes the cover of every cell of <map>_walls.json) ----
def _tri_on(cell, material='cliff01'):
    x, z = cell
    return ('node.glb', material, ((x - 0.4, 0.0, z - 0.4), (x + 0.4, 0.0, z - 0.4), (x, 0.0, z + 0.4)))


def test_the_importers_hook_covers_the_model_walls_cell_first_then_the_bodies_and_records_the_bodies_in_no_cube():
    ms = world_or_none()
    if ms is None:
        return
    fm = ms['viridian_forest']
    walled = (2, 5)                                    # one of the north gate house's cells: a model's cliff piece lies on it
    heights = {'cover': _bare(fm)}
    got = f.cover_model_walls_and_bodies('viridian_forest', fm, ms, heights, [_tri_on(walled)], False, log=lambda *_: None)
    assert walled not in got and heights['cover'][walled[1]][walled[0]] == 1.0, "the model's wall covers it: no cube, and it is not the rule's cell"
    assert (FOREST_NORTH - {walled}) | FOREST_SOUTH <= set(got)
    assert {tuple(c) for c in heights['no_cube']} == set(got), 'the cells the rule covered are recorded for the walls file'
    again = f.cover_model_walls_and_bodies('viridian_forest', fm, ms, heights, [], False, log=lambda *_: None)
    assert again == [] and {tuple(c) for c in heights['no_cube']} == set(got), 'a second pass finds nothing bare and keeps the record'


def test_a_cell_the_rule_gave_no_cube_is_left_out_of_the_walls_file_and_every_other_cell_stays():
    import tempfile
    out = tempfile.mkdtemp()
    cells = [(10, 8), (10, 9), (1, 7)]                 # forest: (10,8) (10,9) are body cells with a side on a walked cell, (1,7) is not a body cell
    json.dump({'cells': [list(c) for c in cells]}, open(os.path.join(out, 'viridian_forest_walls.json'), 'w'))
    left = f.walls_without_no_cube(out, 'viridian_forest', cells, {'no_cube': [[10, 8], [10, 9]]})
    assert left == [(1, 7)]
    assert json.load(open(os.path.join(out, 'viridian_forest_walls.json'))) == {'cells': [[1, 7]]}
    assert f.walls_without_no_cube(out, 'viridian_forest', [(1, 7)], {}) == [(1, 7)], 'a map with no record keeps its file as it is'


def test_the_released_step_records_pallets_cells_for_the_walls_file_too():
    import tempfile
    ms = world_or_none()
    if ms is None:
        return
    fm, w = pallet_fm(ms)
    out = tempfile.mkdtemp()
    json.dump(dict(res=4, cover=[[1.0 if (x, z) not in LAB_EAST else 0.0 for x in range(w)] for z in range(len(fm['tiles']))]),
              open(os.path.join(out, 'pallet_height.json'), 'w'))
    json.dump(dict(res=4, cover=[[0.25] * len(ms['route1']['tiles'][0]) for _ in ms['route1']['tiles']]), open(os.path.join(out, 'route1_height.json'), 'w'))
    f.released_body_cover(out, ms, log=lambda *_: None)
    assert {tuple(c) for c in json.load(open(os.path.join(out, 'pallet_height.json')))['no_cube']} == LAB_EAST


def test_a_cell_with_a_drawn_stone_is_left_out_of_the_walls_file_so_the_game_stands_no_cube_under_it():
    """stone-row-blocks: the game zeroes the cover of every cell of <map>_walls.json and stands its kit cube on a stone cell it has no cover for; a cell a
    Let's Go rock (a mound) is drawn on has its stone, so no cube under it. A drawn piece of another kind, an undrawn fill and a cell with no fill stay."""
    import tempfile
    out = tempfile.mkdtemp()
    cells = [(5, 19), (6, 19), (7, 19), (8, 19), (9, 19)]
    json.dump({'cells': [list(c) for c in cells]}, open(os.path.join(out, 'route22_walls.json'), 'w'))
    hj = {'fill': [dict(cell=[5, 19], kind='rock', drawn=True, mound=True), dict(cell=[6, 19], kind='rock', drawn=True),
                   dict(cell=[7, 19], kind='rock', dropped=True), dict(cell=[8, 19], kind='fence', drawn=True)]}
    left = f.walls_without_no_cube(out, 'route22', cells, hj)
    assert left == [(7, 19), (8, 19), (9, 19)]
    assert json.load(open(os.path.join(out, 'route22_walls.json'))) == {'cells': [[7, 19], [8, 19], [9, 19]]}


def test_a_stone_cell_whose_stone_fell_back_to_a_piece_has_no_cube_under_it_either():
    """vermilion-cubes: a stone cell no rock fits (a rim cell beside the walked dock) keeps today's piece, marked `mound_fallback`, whatever its kind: the piece is
    drawn on the cell, so the game stands no cube under it (two plain tan cubes beside Vermilion's row of stones). A drawn fence that is no stone cell stays."""
    import tempfile
    out = tempfile.mkdtemp()
    cells = [(22, 36), (23, 36), (24, 36), (25, 36)]
    json.dump({'cells': [list(c) for c in cells]}, open(os.path.join(out, 'vermilion_walls.json'), 'w'))
    hj = {'fill': [dict(cell=[22, 36], kind='fence', drawn=True, mound_fallback=True), dict(cell=[23, 36], kind='rock', drawn=True, mound=True),
                   dict(cell=[24, 36], kind='fence', drawn=True, mound_fallback=True), dict(cell=[25, 36], kind='fence', drawn=True)]}
    left = f.walls_without_no_cube(out, 'vermilion', cells, hj)
    assert left == [(25, 36)]


def test_a_cell_the_models_own_fence_is_is_left_out_of_the_walls_file_so_the_game_stands_no_pickets_there():
    """route4-slanted-rails (decided 12-21: one fence there, Let's Go's own): the cells of FireRed's fence row that Let's Go's fence runs along (`model_fence` of the height file) are that fence's:
    the game's own filler (white pickets, stood from the walls file) is a second fence on them (Route 4 (97..107, 5); Route 2 (16..21, 26))."""
    import tempfile
    out = tempfile.mkdtemp()
    cells = [(97, 5), (98, 5), (1, 7)]
    json.dump({'cells': [list(c) for c in cells]}, open(os.path.join(out, 'route4_walls.json'), 'w'))
    left = f.walls_without_no_cube(out, 'route4', cells, {'model_fence': [[97, 5], [98, 5]]})
    assert left == [(1, 7)]
    assert json.load(open(os.path.join(out, 'route4_walls.json'))) == {'cells': [[1, 7]]}


def test_the_importer_records_the_models_own_fence_cells_and_does_not_lower_them():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert "heights['model_fence'] = sorted(list(c) for c in model_fence)" in src
    assert "not in {tuple(c) for c in heights.get('model_fence', [])}" in src
