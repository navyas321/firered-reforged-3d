"""BUG-18d92d0a step 5 (Route 22), then rule P (vp-pond-level): a lake that is not the sea never stands above the lowest sample of a walkable cell beside it. Route 22's lake
was lifted with its model to 2.97 over shore cells at 2.56 to 2.79; the land is not raised (that builds a dyke round low ground), the lake comes down."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402
import import_letsgo_field as field  # noqa: E402

RES = 2


def grid_of(heights):
    """A height grid of RES x RES samples a cell from {(x, z): height}; every other cell is 9.0."""
    w = 1 + max(x for x, _ in heights)
    h = 1 + max(z for _, z in heights)
    g = [[9.0] * (w * RES) for _ in range(h * RES)]
    for (x, z), v in heights.items():
        for j in range(z * RES, z * RES + RES):
            for i in range(x * RES, x * RES + RES):
                g[j][i] = v if isinstance(v, float) else v[(j - z * RES) * RES + (i - x * RES)]
    return g


def test_a_lakes_cap_is_just_under_the_lowest_sample_of_a_walkable_cell_beside_it():
    # lake at (1, 1); shore cells (0, 1) all 2.80, (2, 1) with one sample at 2.70, (1, 0) at 3.0; (3, 3) is far from it
    g = grid_of({(0, 1): 2.80, (1, 1): 0.0, (2, 1): [2.9, 2.70, 2.9, 2.9], (1, 0): 3.0, (3, 3): 1.0, (1, 2): 3.1, (3, 1): 3.0, (0, 0): 3.0, (0, 2): 3.0, (2, 0): 3.0, (2, 2): 3.0})
    walk = {(0, 1), (2, 1), (1, 0), (1, 2), (3, 3), (0, 0), (2, 0), (0, 2), (2, 2)}
    cap = field.lake_cap(g, RES, 0.0, {(1, 1)}, walk)
    assert abs(cap - (2.70 - field.LAKE_UNDER)) < 1e-9, cap


def test_a_lake_with_no_walkable_shore_has_no_cap():
    g = grid_of({(0, 0): 0.0, (1, 0): 5.0})
    assert field.lake_cap(g, RES, 0.0, {(0, 0)}, set()) is None


def test_the_cap_reads_the_map_level_added_to_the_samples():
    g = grid_of({(0, 1): 2.0, (1, 1): 0.0})
    assert abs(field.lake_cap(g, RES, 0.5, {(1, 1)}, {(0, 1)}) - (2.5 - field.LAKE_UNDER)) < 1e-9


# ---- rule P (vp-pond-level, owner D-1287 'every pond just under its shore'): a lake stands BANK (0.12) under its lowest walked shore sample, up and down

def test_the_body_goes_to_its_level_both_ways():
    levels = [250.0, 262.0]                      # model units: Viridian's sheet at 2.50 and its waves
    assert gf2glb.levelled_shift(levels, [0.0, 0.0], 338.0) == 88.0, "Viridian's pond: shore 3.50, level 3.38, up by 0.88"
    levels = [297.0, 298.0, 311.0]               # Route 22's sheet at 2.97 and its waves above
    assert abs(gf2glb.levelled_shift(levels, [0.0, 0.0], 338.0) - 41.0) < 1e-9, "after rule W the shore is 3.50: the lake rises to 3.38, not down to 2.718"
    assert gf2glb.levelled_shift([300.0, 410.0], [0.0], 200.0) == -100.0, 'a pond over its shore comes down'
    assert gf2glb.levelled_shift(levels, [5.0, 0.0], 338.0) == 36.0, "the highest part's move counts: the body is one"
    assert gf2glb.levelled_shift(levels, [5.0], None) == 0.0, 'no walked shore: nowhere in particular'


def test_a_pond_already_bank_under_its_shore_does_not_move():
    # the safari ponds: the wet rules already stand the shore BANK over the water; the grid is rounded to thousandths
    assert gf2glb.levelled_shift([300.0, 310.0], [0.0], 300.1) == 0.0 and gf2glb.levelled_shift([300.0], [0.0], 299.9) == 0.0
    g = grid_of({(0, 1): 3.12, (1, 1): 0.0, (2, 1): 3.12})
    assert abs(field.lake_level(g, RES, 0.0, {(1, 1)}, {(0, 1), (2, 1)}) - 3.0) < 1e-9


def test_the_level_is_bank_under_the_lowest_shore_sample_viridian_route_22_celadon():
    walk = {(0, 1), (2, 1)}
    g = grid_of({(0, 1): 3.50, (1, 1): 2.50, (2, 1): [3.8, 3.50, 3.8, 3.8]})
    assert abs(field.lake_level(g, RES, 0.0, {(1, 1)}, walk) - 3.38) < 1e-9, "Viridian and Route 22 after rule W: street 3.50, level 3.38"
    g = grid_of({(0, 1): 0.0, (1, 1): -1.5, (2, 1): 0.0})
    assert abs(field.lake_level(g, RES, 0.0, {(1, 1)}, walk) + 0.12) < 1e-9, "Celadon: street 0.00 and a pond that stood at its bed, 1.5 under it"
    assert field.lake_level(g, RES, 0.0, {(1, 1)}, set()) is None


def two_ponds():
    """Two groups of water cells on one row: (1, 0) with a low shore (2.0) and (5, 0) with a high shore (5.0)."""
    fm = dict(id='m', tiles=['.W...W.'], cells=[0] * 7, behaviors=[0] * 7, warps=[], connections=[], props=[])
    g = grid_of({(0, 0): 2.0, (1, 0): 0.0, (2, 0): 2.5, (3, 0): 9.0, (4, 0): 5.0, (5, 0): 0.0, (6, 0): 5.0})
    return fm, g


def test_each_group_of_water_cells_has_the_level_of_its_own_shore():
    fm, g = two_ponds()
    levels = field.lake_levels(True, fm, g, RES)
    assert abs(levels[(1, 0)] - (2.0 - field.BANK)) < 1e-9
    assert abs(levels[(5, 0)] - (5.0 - field.BANK)) < 1e-9, "the other pond's shore is its own"
    assert field.BANK == 0.12


def test_the_sea_a_river_and_a_plateau_water_are_not_picked():
    fm, g = two_ponds()
    assert field.lake_levels(False, fm, g, RES) == {}, 'the sea (a map whose model draws no lake, or whose water meets the sea) is never levelled'


def test_a_pond_whose_shore_is_low_comes_down_and_one_whose_shore_is_high_goes_up():
    fm, g = two_ponds()
    level_at = field.lake_level_at(field.lake_levels(True, fm, g, RES), 0.0, 0.0)
    sheets = {0: [300.0, 300.0], 1: [300.0]}
    centres = {0: (100.0, 0.0), 1: (500.0, 0.0)}
    extra = gf2glb.lake_shifts(sheets, {0: 0.0, 1: 0.0}, centres, level_at)
    assert abs(extra[0] - (188.0 - 300.0)) < 1e-6 and abs(extra[1] - (488.0 - 300.0)) < 1e-6, extra


def test_the_waves_of_a_pond_move_with_its_sheet_and_stay_above_it():
    level_at = lambda x, z: 198.0 if x < 300 else None
    levels = {0: [300.0, 300.0], 1: [314.0, 322.0], 2: [300.0]}       # part 1: the waves over part 0's sheet; part 2: the other pond
    centres = {0: (100.0, 0.0), 1: (110.0, 0.0), 2: (500.0, 0.0)}
    extra = gf2glb.lake_shifts(levels, {0: 0.0, 1: 0.0, 2: 0.0}, centres, level_at)
    assert extra == {0: -102.0, 1: -102.0, 2: 0.0}, extra


# ---- the sea gate per water group (D-1287 'every pond'): a closed group of water cells is a pond even on a map that has sea water elsewhere

def _world():
    import register_areas
    try:
        return register_areas.world()
    except FileNotFoundError as e:
        print('skipped:', e)
        return None


def _sea(maps, mid):
    return field.border_sea_cells(maps[mid], maps, open_edge=True)


def test_route_6_pond_is_a_pond_though_its_map_has_sea_water():
    maps = _world()
    if maps is None:
        return
    sea = _sea(maps, 'route6')
    assert sea, 'Route 6 has sea water at its south edge'
    groups = field.area_rules.pond_groups(maps['route6'], sea)
    assert [len(g) for g in groups] == [52] and (2, 23) in groups[0]


def test_route_12_under_the_pier_vermilion_s_harbour_and_every_sea_group_stay_sea():
    maps = _world()
    if maps is None:
        return
    for mid in ('route12', 'vermilion', 'cerulean', 'cinnabar_island', 'route20', 'route21_north', 'route21_south', 'route13', 'route17', 'route18'):
        assert field.area_rules.pond_groups(maps[mid], _sea(maps, mid)) == [], mid


def test_a_group_that_meets_the_map_edge_or_lies_close_to_the_sea_is_sea_only_on_a_map_that_has_sea_water():
    tiles = ['WWWWXXXXXXXXXXXXXXXX',          # the sea, at the left edge
             'WWWW.XXXXXXXXXXXXXXXX',
             'WWWW...XXXXXXXXXXXXXX',
             '.....WW.....WW....WW.',          # a pond 3 cells from the sea, a closed pond far away, a lake at the right edge
             '.....................']
    fm = dict(id='t', tiles=tiles, behaviors=[0] * (len(tiles) * 20), connections=[], warps=[])
    sea = {(x, z) for z in range(3) for x in range(4)}
    far = {(12, 3), (13, 3)}
    near = {(5, 3), (6, 3)}
    edge = {(18, 3), (19, 3)}
    assert [set(g) for g in field.area_rules.pond_groups(fm, sea)] == [far]
    assert sorted(map(sorted, field.area_rules.pond_groups(fm))) == sorted(map(sorted, [far, near, edge, sea])), 'a map with no sea: every group of water is a pond, as before'


# ---- the Setup row: every map on Let's Go's ground with a pond the importer levels (a map none of whose water is the one sea: the gate lake_levels is called under)

def _pond_maps():
    import register_areas
    import test_walk_ground as tw
    maps = register_areas.world()
    return sorted(m for m in tw.LETSGO_GROUND_MAPS if field.area_rules.pond_groups(maps[m], _sea(maps, m)))


def test_the_pond_row_names_the_maps_with_a_pond_computed_from_firereds_tiles():
    import json
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery')
    row = json.load(open(os.path.join(root, 'a-pond-stands-just-under-its-shore.json'), encoding='utf-8'))
    assert row['at'] == '1.2.2'
    named = ['celadon', 'fuchsia', 'route6', 'route10', 'route22', 'route23', 'route25', 'safari_zone_center', 'safari_zone_east', 'safari_zone_north', 'safari_zone_west', 'viridian']
    assert sorted(row['areas']) == sorted(named)
    try:
        got = _pond_maps()
    except FileNotFoundError as e:
        print('skipped:', e)
        return
    assert sorted(row['areas']) == got, 'the row is what the rule says, from FireRed\'s tiles'
