"""CAVE-FALLS-STAIRS-1221 part W: one water definition for every cave, one level and one sheet a pool (BUG-32280478)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import import_letsgo_field as imp  # noqa: E402
import stand_in  # noqa: E402


def cave(rows, behaviours=None, warps=()):
    w = len(rows[0])
    beh = [0] * (w * len(rows))
    for (x, z), b in (behaviours or {}).items():
        beh[z * w + x] = b
    return dict(id='cave', tiles=list(rows), cells=[0] * (w * len(rows)), behaviors=beh, warps=[dict(at=list(c)) for c in warps],
                connections=[], props=[], map_type='MAP_TYPE_UNDERGROUND')


def six():
    rows = ['W.....', '......', '..X...', '......', '......', '......']
    return cave(rows, {(0, 0): 0x11, (2, 0): 0x50, (4, 0): 0x28, (0, 3): 0x13, (2, 2): 0x13, (4, 4): 0x51}, warps=[(4, 4)])


def test_cave_water_is_one_definition():
    fm = six()
    got = area_rules.cave_water(fm)
    assert got == {(0, 0), (2, 0), (4, 0), (0, 3)}, got      # a 'W', a current, a spring, a fall on floor; not a fall on 'X', not a warp on a current
    assert stand_in.cave_water(fm) == got


def test_currents_are_no_walk_node():
    rows = ['......', '.....X', '......']
    fm = cave(rows, {(1, 1): 0x50, (2, 1): 0x51})
    grid = [[0.0] * 6 * 4 for _ in range(3 * 4)]
    node = imp.terrace_ground(area_rules.cave_wet(fm), grid, 4)[2]
    assert (1, 1) not in node and (2, 1) not in node and (0, 0) in node
    assert (1, 1) in imp.terrace_ground(fm, grid, 4)[2]      # the plain map still holds them (the game's own cells do not change)


def test_one_pool_one_level():
    rows = ['......', '......', '......']
    fm = cave(rows, {(x, 1): 0x50 for x in range(1, 5)} | {(1, 0): 0x11, (2, 0): 0x11})
    wet = area_rules.cave_wet(fm)
    assert wet['tiles'][0][1] == 'W' and wet['tiles'][1][2] == 'W' and fm['tiles'][1][2] == '.'
    pools = area_rules.cave_pools(fm, {}, lambda x, z: 1.0)
    assert len(pools) == 1 and len(pools[0]['set']) == 6
    sheet = {c: -0.5 for c in [(1, 1), (2, 1), (3, 1), (4, 1)]}      # the model's own water covers 4 of its 6 cells
    assert area_rules.cave_pools(fm, sheet, lambda x, z: 1.0)[0]['level'] == -0.5
    assert area_rules.cave_pools(fm, {}, lambda x, z: 1.0)[0]['level'] == round(1.0 - 0.12, 3)      # no model water: cave_ponds' level


def test_pool_floor_is_under_its_sheet():
    grid = [[1.0, 1.0, -2.0, -2.0] for _ in range(2)]
    pools = [dict(set={(0, 0), (1, 0)}, level=-0.5)]
    out = area_rules.pool_floor(grid, 2, pools)
    assert out[0] == [-0.8, -0.8, -2.0, -2.0], out      # over a pool cell: 0.3 under the level, never raised
    assert grid[0] == [1.0, 1.0, -2.0, -2.0], 'the grid given is not changed'


def test_caves_with_w_only_keep_their_water():
    fm = cave(['W.', '.W'])
    assert area_rules.cave_wet(fm) == fm


# --- the row's map list comes from the rule (CAVE-FALLS-STAIRS part W, #1447) ---
ROW = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'cave-currents-and-falls-are-water.json')
HERE = os.path.dirname(os.path.abspath(__file__))


def _before_model(fm):
    """The water a model cave had before part W: its water letters alone."""
    return {(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch == 'W'}


def _before_sevii(fm):
    """The water a Sevii-rule cave had before part W (stand_in.cave_water as it was): letters, hot springs, currents, falls on a cell that is no wall."""
    w = len(fm['tiles'][0])
    warps = {tuple(wp['at']) for wp in fm.get('warps', [])}
    return {(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row)
            if (x, z) not in warps and (ch == 'W' or fm['behaviors'][z * w + x] in (0x28, 0x50, 0x51, 0x52, 0x53) or (fm['behaviors'][z * w + x] == 0x13 and ch != 'X'))}


def _world():
    import json
    import game_data
    return {m['id']: m for m in json.load(open(game_data.data_file('world.json', os.path.dirname(os.path.dirname(HERE))), encoding='utf-8'))['maps']}


def _maps_the_rule_changes():
    """From FireRed's own cells: every cave whose water the rule changes: a model cave (a row of the table, terraced) whose water was its letters only,
    a cave the Sevii rules make (stand_in: Sevii caves and the rowless floors) whose water was the older definition."""
    maps = _world()
    rows = imp.plan()
    out = set()
    for mid, fm in maps.items():
        if fm.get('map_type') != 'MAP_TYPE_UNDERGROUND':
            continue
        if mid in rows and imp.MAPS.get(mid, {}).get('terraced'):
            if area_rules.cave_water(fm) != _before_model(fm):
                out.add(mid)
        elif mid in imp.sevii_maps(maps) or mid in imp.rowless_caves(maps):
            if area_rules.cave_water(fm) != _before_sevii(fm):
                out.add(mid)
    return out


def test_the_row_names_every_map_the_rule_changes():
    import json
    row = json.load(open(ROW, encoding='utf-8'))
    changed = _maps_the_rule_changes()
    assert changed >= {'seafoam_islands_b3f', 'seafoam_islands_b4f'}, changed
    assert sorted(row['areas']) == sorted(changed), (row['areas'], sorted(changed))
    assert row['at'] == '1.3.1'


def test_no_cell_gets_two_sheets():
    """A cell's water is drawn by ONE path: the wet rules' sheet (a model cave made from Let's Go's water) or the game's pond sheet (a cave the Sevii rules make,
    stand_in.cave_ponds). The wet rules read the cave's currents and falls as water only in a model cave."""
    maps = _world()
    made_by_sevii = set(imp.sevii_maps(maps)) | set(imp.rowless_caves(maps))
    for mid, fm in maps.items():
        if fm.get('map_type') != 'MAP_TYPE_UNDERGROUND':
            continue
        wet = imp.wet_map(mid, fm)
        if mid in made_by_sevii:
            assert wet is fm, f'{mid}: the Sevii rules draw its water as ponds; the wet rules must not lay a sheet on those cells too'
        elif imp.MAPS.get(mid, {}).get('terraced'):
            assert wet['tiles'] == area_rules.cave_wet(fm)['tiles']
        else:
            assert wet is fm
    assert imp.wet_map('seafoam_islands_b3f', maps['seafoam_islands_b3f']) is not maps['seafoam_islands_b3f']
    assert imp.wet_map('seafoam_islands_b4f', maps['seafoam_islands_b4f']) is maps['seafoam_islands_b4f']
