"""Rules of the fitted-scenery importer on made-up maps (no game files): S-1 levelling, S-2 a ledge's drop, S-4 the scale floor,
S-7 and S-14 one grass per patch and none in a cave. Each checks against a number of the design or of FireRed (a ledge is a
step of half a tile), not against the code's own output."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules, game_data, terrain, import_letsgo_field as imp, world_fit  # noqa: E402


def rows_map(mid, rows, **kw):
    w = len(rows[0])
    return dict(dict(id=mid, tiles=rows, cells=[0] * (w * len(rows)), behaviors=[0] * (w * len(rows)), warps=[],
                     connections=[], props=[]), **kw)


def test_s1_a_map_is_levelled_to_the_neighbour_made_before_it():
    a = rows_map('a', ['..', '..'], connections=[dict(direction='up', map='b', offset=0)])
    b = rows_map('b', ['..', '..'], connections=[dict(direction='down', map='a', offset=0)])
    made = {'b': dict(res=1, width=2, height=2, grid=[[5.0, 5.0], [5.0, 5.0]])}
    flat = [[0.0, 0.0], [0.0, 0.0]]
    offset, residuals = imp.edge_level(a, flat, 1, {'a': a, 'b': b}, made, log=lambda *x: None)
    assert abs(offset - 5.0) < 1e-6 and residuals == []
    # A neighbour that is not made takes the mean of this edge: a sloped edge is levelled to it.
    sloped = [[1.0, 3.0], [1.0, 3.0]]
    offset, residuals = imp.edge_level(a, sloped, 1, {'a': a, 'b': b}, {}, log=lambda *x: None)
    assert offset == 0.0 and sorted(r for _, cells in residuals for _, r in cells) == [-1.0, 1.0]


def test_s2_a_ledge_cell_steps_half_a_tile_across_its_jump_edge():
    rows = ['...', '.L.', '...']
    fm = rows_map('m', rows)
    fm['behaviors'][4] = 0x3b                      # MB_JUMP_SOUTH on the middle cell
    res = 4
    grid = [[0.0] * (3 * res) for _ in range(3 * res)]
    assert imp.ledge_ground(fm, grid, res, log=lambda *x: None) == 1
    drop = terrain.sample(res, grid, 1, 1 + 0.3) - terrain.sample(res, grid, 1, 1 + 0.7)
    assert abs(drop - 0.5) < 1e-6, drop              # FireRed's ledge: one step of half a tile


def test_s2_the_model_steps_at_a_ledge_by_firered_s_own_drop_and_no_number_of_its_own():
    """R24: a ledge cell (its jump behaviour) is stepped by the model when the ground falls across its whole jump; no number for it, on every map
    (no released-maps branch with a drop of its own, no rounding margin)."""
    assert not hasattr(imp, 'LEDGE_SEEN') and not hasattr(imp, 'LEDGE_MIN') and not hasattr(imp, 'FLOAT_NOISE')
    res = 4
    d = imp.LEDGE_DROPS[0x3b]                       # jumped south
    def grid_with(drop):
        g = [[0.0] * (3 * res) for _ in range(3 * res)]
        for j in range(len(g)):
            if (j + 0.5) / res - 0.5 > 1.5:         # south of the ledge cell's far edge
                g[j] = [-drop] * (3 * res)
        return g
    assert imp.ledge_stepped(res, grid_with(imp.LEDGE_STEP), 1, 1, d)
    assert imp.ledge_stepped(res, grid_with(2.0 ** -20), 1, 1, d)      # any fall at all is the model's own step
    assert not imp.ledge_stepped(res, grid_with(0.0), 1, 1, d)
    assert not imp.ledge_stepped(res, grid_with(-0.25), 1, 1, d)        # ground that rises across the jump is no step


def test_r24_every_map_takes_the_jump_rule_a_gentle_fall_is_kept_and_a_flat_ledge_gets_firered_s_drop():
    """R24 on a map with no `north` flag: the model's ground that falls a little across a jump cell is kept (it was forced to FireRed's drop under
    the old 0.45 rule), and a flat one gets FireRed's drop."""
    res = 4
    for fall, changed in ((0.125, 0), (0.0, 1)):
        fm = rows_map('m', ['...', '.L.', '...'])
        fm['behaviors'][4] = 0x3b
        grid = [[0.0 if (j + 0.5) / res - 0.5 <= 1.5 else -fall] * (3 * res) for j in range(3 * res)]
        assert imp.ledge_ground(fm, grid, res, log=lambda *x: None) == changed, fall
        assert imp.ledges_unstepped(fm, res, grid) == (0, 1), fall      # after the rule the ground falls across it


def test_d740_a_town_s_ledge_is_the_kit_s_raised_ledge_and_leaves_no_pit():
    # Cerulean's two ledges by the gym (MB_JUMP_SOUTH, a run of three cells): on a town's flat ground the ledge stands up from the
    # ground, half a tile above the ground beyond at its jump edge, and no cell but the ledge's own moves (the old drop left a pit).
    rows = ['.....', '.LLL.', '.....', '.....']
    fm = rows_map('m', rows, map_type='MAP_TYPE_TOWN')
    for x in (1, 2, 3):
        fm['behaviors'][5 + x] = 0x3b
    res = 8
    grid = [[1.0] * (5 * res) for _ in range(4 * res)]
    assert imp.ledge_ground(fm, grid, res, log=lambda *x: None) == 3
    for j in range(4 * res):
        for i in range(5 * res):
            x, z = (i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5
            if not (0.5 < x < 3.5 and 0.5 < z < 1.5):
                assert grid[j][i] == 1.0, (x, z, grid[j][i])           # no pit, no step beyond the ledge's own cells
    # The middle cell stands half a tile up from where the game reads a ledge's top (0.3 toward the drop) to the jump edge, where the game
    # draws the lip; its first sample from the upper side rises 0.0625 / 0.8 of it.
    at = lambda x, z: grid[round((z + 0.5) * res - 0.5)][round((x + 0.5) * res - 0.5)]
    assert at(2.0625, 1.3125) == 1.5 and at(2.0625, 1.4375) == 1.5
    assert at(2.0625, 0.5625) == round(1.0 + 0.5 * (0.0625 / 0.8), 3)
    # The run's open ends slope to the ground: the west cell's first sample along the run (0.0625 from its open end) rises 0.0625 / 0.35 of it.
    assert at(0.5625, 1.4375) == round(1.0 + 0.5 * (0.0625 / 0.35), 3)
    # Every cell is a ledge by the importer's own rule (the ground falls across its jump, R24) and the game draws its lip over it (top at 0.3
    # over ground at 0.8 by LIP_MIN_DROP), so a second pass changes nothing.
    for x in (1, 2, 3):
        assert imp.ledge_stepped(res, grid, x, 1, (0, 1))
        assert terrain.sample(res, grid, x, 1.3) - terrain.sample(res, grid, x, 1.8) >= imp.LIP_MIN_DROP
    assert imp.ledge_ground(fm, grid, res, log=lambda *x: None) == 0


def test_755_a_town_s_ledge_the_model_already_steps_at_is_left_as_it_is_and_has_no_trench():
    # Cerulean's model (review-755.md: the gym ledge 35..37,20 is 0.5 at z 19.12 and 0 at z 19.38): the ground steps down a quarter cell inside
    # the upper cell, before the ledge cell's middle (the ground does not fall across the jump itself). The ledge is the model's own:
    # nothing is built (a ridge there stood a second ledge past a trench 0.5 deep), and the trench check finds none.
    rows = ['.....', '.....', '.LLL.', '.....', '.....']
    fm = rows_map('m', rows, map_type='MAP_TYPE_TOWN')
    for x in (1, 2, 3):
        fm['behaviors'][10 + x] = 0x3b
    res = 4
    grid = [[0.5 if (j + 0.5) / res - 0.5 < 1.25 else 0.0 for _ in range(5 * res)] for j in range(5 * res)]
    assert not any(imp.ledge_stepped(res, grid, x, 2, (0, 1)) for x in (1, 2, 3)) and all(imp.model_steps(grid, res, x, 2, (0, 1)) for x in (1, 2, 3))
    # cerulean-edges (coordinator 12-21): this step lies before the face quads (no fall across the jump edge), so the game's face would stand on level ground
    # (a flat slab): #755's reason, the model's own drawn step, does not hold and the cells are built. The no-trench half of #755 is kept: no trench results.
    assert not any(imp.ledge_edge_falls(res, grid, x, 2, (0, 1)) for x in (1, 2, 3))
    assert imp.ledge_ground(fm, grid, res, log=lambda *x: None) == 3
    assert imp.ledge_trenches(fm, grid, res) == []


def test_755_the_trench_check_sees_a_second_ledge_stood_past_the_model_s_step():
    # The 7ffee1a import of Cerulean: the model's step a quarter cell inside the upper cell, then a ridge from 0 up to 0.5 on the ledge cell.
    rows = ['...', '.L.', '...']
    fm = rows_map('m', rows, map_type='MAP_TYPE_TOWN')
    fm['behaviors'][4] = 0x3b
    res = 4
    grid = [[0.5 if (j + 0.5) / res - 0.5 < 0.25 else 0.0 for _ in range(3 * res)] for j in range(3 * res)]
    for j in range(res, 2 * res):
        for i in range(res, 2 * res):
            grid[j][i] = round(0.5 * min(1.0, ((j + 0.5) / res - 0.5 - 1 + 0.5) / 0.8), 3)
    assert [(x, z) for x, z, _ in imp.ledge_trenches(fm, grid, res)] == [(1, 1)]


def test_755_a_ridge_rises_from_no_lower_than_the_upper_cell():
    # A model with a dip of its own (0.2 deep) in the front half of the upper cell, its ground back at the upper cell's height where one
    # lands: no fall from where one stands to where one lands, so the ridge is built; the dip is filled up to the upper cell's ground and the
    # ridge's back stands there, so no trench.
    rows = ['...', '.L.', '...', '...']
    fm = rows_map('m', rows, map_type='MAP_TYPE_TOWN')
    fm['behaviors'][4] = 0x3b
    res = 4
    grid = [[-0.2 if 0.25 <= (j + 0.5) / res - 0.5 < 0.5 else 0.0 for _ in range(3 * res)] for j in range(4 * res)]
    assert not imp.model_steps(grid, res, 1, 1, (0, 1))
    assert imp.ledge_trenches(fm, grid, res) != []
    assert imp.ledge_ground(fm, grid, res, log=lambda *x: None) == 1
    assert imp.ledge_stepped(res, grid, 1, 1, (0, 1))
    # (away from the run's open ends, which slope down to the ground over RIDGE_END)
    mid = [i for i in range(res, 2 * res) if abs((i + 0.5) / res - 1.5) < 0.5 - imp.RIDGE_END]
    assert mid and min(grid[j][i] for j in range(res // 2, 2 * res) for i in mid) >= 0.0
    assert imp.ledge_trenches(fm, grid, res) == []


def test_755_the_kit_s_raised_ledge_on_flat_ground_is_no_trench():
    # D-740: on a town's flat ground the ledge cell is the kit's raised ledge, rising from the upper cell's ground to the lip with no fall
    # before it: the trench check finds none (the real import's 13 Viridian and 14 Celadon ridges were read as trenches before).
    rows = ['...', '.L.', '...', '...']
    fm = rows_map('m', rows, map_type='MAP_TYPE_TOWN')
    fm['behaviors'][4] = 0x3b
    res = 4
    grid = [[0.0 for _ in range(3 * res)] for _ in range(4 * res)]
    assert imp.ledge_ground(fm, grid, res, log=lambda *x: None) == 1
    assert max(max(row) for row in grid) == imp.LEDGE_STEP
    assert imp.ledge_trenches(fm, grid, res) == []


def test_755_no_town_s_imported_ledge_has_a_trench():
    # Your own import (FIRERED_LETSGO_ASSETS: the folder that holds letsgo/<map>_height.json; skipped without it): every ledge cell of the
    # six towns with ledges (installer/recipes.json town-ledges-raised) has no trench, on Let's Go's real ground.
    assets = os.environ.get('FIRERED_LETSGO_ASSETS')
    if not assets:
        import pytest
        pytest.skip('FIRERED_LETSGO_ASSETS is not set')
    import json
    world = game_data.data_file('world.json', os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..'))
    maps = {m['id']: m for m in json.load(open(world, encoding='utf-8'))['maps']}
    found = {}
    for t in ('viridian', 'pewter', 'cerulean', 'celadon', 'fuchsia', 'saffron'):
        h = json.load(open(os.path.join(assets, 'letsgo', f'{t}_height.json'), encoding='utf-8'))
        trenches = imp.ledge_trenches(maps[t], h['grid'], h['res'])
        if trenches:
            found[t] = trenches
    assert not found, found


def test_755_a_town_s_plain_slope_is_the_model_s_own_ledge():
    # R24 in a town: ground that falls evenly from where one stands to where one lands falls across the jump, so it is the model's ledge
    # (no number for how far): nothing is built on it and the ground is left as it is.
    rows = ['...', '.L.', '...', '...']
    fm = rows_map('m', rows, map_type='MAP_TYPE_TOWN')
    fm['behaviors'][4] = 0x3b
    res = 4
    grid = [[imp.LEDGE_STEP * (1.0 - ((j + 0.5) / res - 0.5) / 2.0) for _ in range(3 * res)] for j in range(4 * res)]
    before = [row[:] for row in grid]
    assert imp.ledge_stepped(res, grid, 1, 1, (0, 1))
    assert imp.ledge_ground(fm, grid, res, log=lambda *x: None) == 0
    assert grid == before


def test_755_a_built_ledge_beside_the_model_s_own_step_slopes_down_to_it():
    # A run of three south ledges whose east cell is the model's own step (it falls a quarter cell inside its upper cell, as Cerulean's
    # gym ledge does) and the other two stand on flat ground: the two are built, the east one is left as it is, and the middle cell ends
    # toward it as at an open end of the run, sloping down over RIDGE_END (no half-tile face standing over the model's lower ground).
    rows = ['.....', '.....', '.LLL.', '.....', '.....']
    fm = rows_map('m', rows, map_type='MAP_TYPE_TOWN')
    for x in (1, 2, 3):
        fm['behaviors'][10 + x] = 0x3b
    res = 4
    pos = lambda k: (k + 0.5) / res - 0.5
    # cerulean-edges: the east cell's ground falls across its face (the step at z 2.5), so it is the model's own; (a step before the face is built, below)
    grid = [[0.5 if (2.5 <= pos(i) < 3.5 and pos(j) < 2.5) else 0.0 for i in range(5 * res)] for j in range(5 * res)]
    assert imp.ledge_stepped(res, grid, 3, 2, (0, 1)) and not imp.ledge_stepped(res, grid, 2, 2, (0, 1))
    assert imp.ledge_ground(fm, grid, res, log=lambda *x: None) == 2
    at = lambda x, z: grid[round((z + 0.5) * res - 0.5)][round((x + 0.5) * res - 0.5)]
    # The middle cell's last sample toward the east (0.125 from the cell's edge), on its flat top (0.375 toward the drop): RIDGE_END's slope.
    assert at(2.375, 2.375) == round(imp.LEDGE_STEP * (0.125 / imp.RIDGE_END), 3)
    # Its samples away from the east end stand the whole step up.
    assert at(1.875, 2.375) == imp.LEDGE_STEP
    # The east cell is the model's own: untouched.
    east = [(i, j) for j in range(5 * res) for i in range(5 * res) if 2.5 <= pos(i) < 3.5]
    assert [grid[j][i] for i, j in east] == [0.5 if pos(j) < 2.5 else 0.0 for i, j in east]


def test_755_the_ledge_numbers_are_the_game_s_own():
    # LIP_MIN_DROP (the trench check's bar) and RIDGE_END are the game's own constants, read from its source.
    import re
    src = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), 'src')
    pres = open(os.path.join(src, 'presentation.rs'), encoding='utf-8').read()
    fill = open(os.path.join(src, 'world_fill.rs'), encoding='utf-8').read()
    assert float(re.search(r'const LIP_MIN_DROP: f32 = ([0-9.]+);', pres).group(1)) == imp.LIP_MIN_DROP
    assert float(re.search(r'pub const KIT_RIDGE_END: f32 = ([0-9.]+);', fill).group(1)) == imp.RIDGE_END


def test_d740_a_town_keeps_its_model_s_ground_a_route_may_take_firered_s():
    assert imp.town(rows_map('t', ['.'], map_type='MAP_TYPE_TOWN'))
    assert not imp.town(rows_map('r', ['.'], map_type='MAP_TYPE_ROUTE'))


def test_s4_a_building_is_never_drawn_under_three_quarters_a_landmark_keeps_its_own_at_the_best_scale_of_a_quarter():
    class Models:
        def aparts(self, rec, trees=True):
            return [dict(kind='building', key=(0, 1), bbox=(0, 1, 0, 1), tris=[('wall01', [(0, 0, 0), (1, 0, 0), (0, 1, 0)])])]

        boxes = aparts      # (Models.boxes: building_of and building_area read the boxes of the parts)
        lighten = staticmethod(lambda rec: None)      # (Models.lighten: place_building lets go a model it read only to judge it)
    rec = dict(name='r')
    door = dict(node='n', centre=(0.5, 0.5), bbox=(0, 1, 0, 1), opening=(0, 1), parts=[(0, 1)])
    saved = (world_fit.door_face, world_fit.tile_face, area_rules.placed_cells)
    world_fit.door_face = lambda d: (0.0, 0.0)
    world_fit.tile_face = lambda at, op: (0.0, 0.0)
    # Every scale of a quarter or more covers a walkable cell; only a smaller one clears.
    area_rules.placed_cells = lambda parts, src, dst, k, ground, fm, free=(), low=None, walked_only=True: ([(0, 0), (1, 0)] if k >= 0.7 else [], 0.0)
    try:
        gate = dict(kind='gate', at=(1, 1), cells=[(1, 1)], map='gate')
        # vp-cobble-blocks (D-1278): was `is None` (a gate whose own building keeps two cells at every scale was not drawn: Route 2's south gate house went to
        # no_building and stood as FireRed's kit body on cobble cubes). The own building is drawn at its best fit, its cells listed, as D-617 has it for every map.
        got = imp.place_building(Models(), [(rec, door, 'own')], gate, {}, lambda x, z: 0.0, log=lambda *x: None)
        assert got is not None and got['cells'] == [(0, 0), (1, 0)] and got['scale'] >= 0.75
        # S-23: the building paired with the way in by its door that edges ONE cell is kept over the kind's stand-in
        area_rules.placed_cells = lambda parts, src, dst, k, ground, fm, free=(), low=None, walked_only=True: ([(0, 0)] if k >= 0.7 else [], 0.0)
        got = imp.place_building(Models(), [(rec, door, 'own')], gate, {}, lambda x, z: 0.0, log=lambda *x: None)
        assert got is not None and got['cells'] == [(0, 0)]
        area_rules.placed_cells = lambda parts, src, dst, k, ground, fm, free=(), low=None, walked_only=True: ([(0, 0), (1, 0)] if k >= 0.7 else [], 0.0)
        gym = dict(kind='gym', at=(1, 1), cells=[(1, 1)], map='gym')
        got = imp.place_building(Models(), [(rec, door, 'own')], gym, {}, lambda x, z: 0.0, log=lambda *x: None)
        assert got is not None and got['scale'] >= 0.75 and got['cells'] == [(0, 0), (1, 0)] and not got['shrunk']   # a landmark keeps its own building, never below a quarter, its wall cells listed
    finally:
        world_fit.door_face, world_fit.tile_face, area_rules.placed_cells = saved


def test_s7_s14_one_grass_per_patch_and_none_in_a_cave():
    grass = {(0, 0), (1, 0), (5, 5)}
    have = {(0, 0), (5, 5)}                           # the area's grass covers one cell of the first patch and all of the second
    assert area_rules.kit_grass(grass, have, cave=False) == {(0, 0), (1, 0)}
    assert area_rules.kit_grass(grass, have, cave=True) == set()


def test_s17_a_pond_lies_one_rim_below_the_lowest_ground_beside_it():
    fm = rows_map('m', ['...', '.W.', '.W.', '...'])
    ground = lambda x, z: 5.0 if (x, z) != (0, 3) else 4.0       # one bank cell is lower
    ponds = area_rules.ponds(fm, ground)
    assert len(ponds) == 1 and ponds[0]['set'] == {(1, 1), (1, 2)}
    assert abs(ponds[0]['level'] - 4.88) < 1e-9      # the banks are the cells beside it, not the corner cell (0, 3): 5.0 less a rim


def test_d595_a_pinned_building_is_fitted_about_its_door_face_or_becomes_a_stand_in():
    class Models:
        def aparts(self, rec, trees=True):
            return [dict(kind='building', key=(0, 1), bbox=(0, 1, 0, 1), tris=[('wall01', [(0, 0, 0), (1, 0, 0), (0, 1, 0)])])]

        boxes = aparts      # (Models.boxes: building_of and building_area read the boxes of the parts)
        lighten = staticmethod(lambda rec: None)      # (Models.lighten: place_building lets go a model it read only to judge it)
    rec = dict(name='r')
    door = dict(node='n', centre=(0.5, 0.5), bbox=(0, 1, 0, 1), opening=(0, 1), parts=[(0, 1)])
    saved = (world_fit.door_face, world_fit.tile_face, area_rules.placed_cells)
    world_fit.door_face = lambda d: (0.0, 0.0)
    world_fit.tile_face = lambda at, op: (0.0, 0.0)
    gym = dict(kind='gym', at=(1, 1), cells=[(1, 1)], map='gym')
    fm = dict(tiles=['..'], behaviors=[0, 0])
    try:
        # only a width scale of 15% clears the cell: fitted, the door face fixed (the cells ask for kx), one axis at a time
        area_rules.placed_cells = lambda parts, src, dst, k, ground, fm, free=(), low=None, kx=1.0, kz=1.0, walked_only=True: ([] if kx <= 0.85 and kz == 1.0 else [(0, 0)], 0.0)
        got = imp.place_building(Models(), [(rec, door, 'own')], gym, fm, lambda x, z: 0.0, log=lambda *x: None, pinned=True)
        assert got is not None and got['cells'] == [] and got['axis'] == (0.85, 1.0), got
        # nothing within 15% clears it: D-617, the entry is never left undrawn: the building that covers the fewest cells at its best fit is kept, its cells listed.
        # The one cell has no free walkable cell beside it (a one-cell map), which the cut by pieces needs (D-1152: an edge cell, never a tunnel), so nothing is cut
        fm1 = dict(tiles=['.'], behaviors=[0])
        area_rules.placed_cells = lambda parts, src, dst, k, ground, fm, free=(), low=None, kx=1.0, kz=1.0, walked_only=True: ([(0, 0)], 0.0)
        logged = []
        kept = imp.place_building(Models(), [(rec, door, 'own')], gym, fm1, lambda x, z: 0.0, log=logged.append, pinned=True)
        assert kept is not None and kept['cells'] == [(0, 0)] and not kept.get('cut'), kept
        assert any('STAND-IN' in l for l in logged) and any('keeps the building' in l for l in logged)
        # a door cell is never a fault: the cell the building covers is a door's
        fm2 = dict(tiles=['..'], behaviors=[0, 96])
        area_rules.placed_cells = lambda parts, src, dst, k, ground, fm, free=(), low=None, kx=1.0, kz=1.0, walked_only=True: ([] if (1, 0) in free else [(1, 0)], 0.0)
        got = imp.place_building(Models(), [(rec, door, 'own')], gym, fm2, lambda x, z: 0.0, log=lambda *x: None, pinned=True)
        assert got is not None and got['cells'] == []
    finally:
        world_fit.door_face, world_fit.tile_face, area_rules.placed_cells = saved


def test_an_accessor_is_written_as_the_same_bytes_struct_would_pack_without_the_copies():
    import struct
    import gf2glb
    g = gf2glb.GLB()
    vals = [(0.5, -1.25, 3.0), (7.0, 0.0, 1e-3)]
    g.acc(vals, 'VEC3', minmax=True)
    flat = [c for v in vals for c in v]
    joined = lambda: b''.join(bytes(p) for p in g.pieces)      # the binary chunk is kept as its pieces (gf2glb.GLB)
    assert joined()[:24] == struct.pack('<6f', *flat)
    g.acc([0, 1, 2, 4000000000], 'SCALAR', comp=5125, target=34963)
    assert joined()[24:40] == struct.pack('<4I', 0, 1, 2, 4000000000)
    assert g.j['accessors'][0]['min'] == [0.5, -1.25, 1e-3] and g.j['accessors'][0]['max'] == [7.0, 0.0, 3.0]


def test_the_importer_and_the_gaps_report_call_the_one_ledge_rule():
    import ledge_rule
    sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    try:
        import world_gaps_report
    finally:
        sys.path.pop(0)
    assert imp.ledge_stepped is ledge_rule.ledge_stepped and imp.model_steps is ledge_rule.model_steps
    assert imp.town is ledge_rule.town and imp.LEDGE_DROPS is ledge_rule.LEDGE_DROPS
    assert world_gaps_report.ledge_rule is ledge_rule and world_gaps_report.LEDGE_DROPS is ledge_rule.LEDGE_DROPS


def test_a_building_is_the_parts_under_its_own_node_not_whatever_its_box_touches():
    # Saffron (town011_00): the dojo (town011_00_obj/bldg_kakutou) stands against the gym (town011_00_obj/bldg_gym): the gym's building takes the
    # gym's parts only. A part directly under the object node names no building of its own: touching decides for it, as before.
    def part(key, x0, x1, path, kind='building'):
        return dict(key=key, kind=kind, bbox=(x0, x1, 0.0, 3.0), path=path, tris=[], centre=((x0 + x1) / 2, 1.5))
    gym = [part((1, 0), 4.0, 7.0, 'town011_00_obj/bldg_gym/gym_wall'), part((1, 1), 4.0, 7.0, 'town011_00_obj/bldg_gym/gym_roof'),
           part((2, 0), 4.0, 5.0, 'town011_00_obj/bldg_gym/gym_door', 'door')]
    dojo = [part((3, 0), 1.0, 4.0, 'town011_00_obj/bldg_kakutou/kakutou_body'), part((3, 1), 1.0, 4.0, 'town011_00_obj/bldg_kakutou/kakutou_roof')]
    shed = [part((4, 0), 7.0, 8.0, 'town011_00_obj/shed')]
    parts = gym + dojo + shed
    models = type('M', (), {'aparts': staticmethod(lambda r: parts), 'boxes': staticmethod(lambda r: parts)})()
    door = dict(node='gym_door', centre=(4.5, 3.0), bbox=(4.0, 5.0, 2.9, 3.0), parts=[(2, 0)], opening='down')
    imp._BUILDINGS.clear()
    keep = imp.building_of(models, dict(doors=[]), door)
    imp._BUILDINGS.clear()
    assert keep == {(1, 0), (1, 1), (2, 0), (4, 0)}, keep
    assert imp.building_node(dojo[0]) == 'town011_00_obj/bldg_kakutou' and imp.building_node(shed[0]) is None


def test_the_models_own_boxes_carry_the_node_a_building_is_told_by():
    """BUG-268a6413: building_of reads a part's node from Models.boxes, the boxes kept for every model (and handed to a run's parts). They
    held key, kind and box only, so every part's node was None and the rule above never held in a real import: Saffron's Gym took the
    Fighting Dojo's walls, which stand on (38, 12), and town004_00's house took the Pokemon Center beside it."""
    def part(key, x0, x1, path, kind='building'):
        return dict(key=key, kind=kind, bbox=(x0, x1, 0.0, 3.0), path=path, tris=[], centre=((x0 + x1) / 2, 1.5))
    house = [part((1, 0), 0.0, 6.0, 'town004_00_obj/house/house_wall01'), part((1, 1), 0.0, 6.0, 'town004_00_obj/house/house_roof'),
             part((2, 0), 1.0, 2.0, 'town004_00_obj/house/com_doorway/f52c', 'door')]
    pc = [part((3, 0), 6.05, 11.0, 'town004_00_obj/bldg_pc/roof_pc'), part((3, 1), 6.05, 11.0, 'town004_00_obj/bldg_pc/window_pc')]
    models = imp.Models('no romfs is read', 'no work folder is written')
    rec = imp.ModelRecord(area='area04', name='town004_00', root=(0.0, 0.0, imp.SCALE), lane_map=None, lane_log=print, lane=None,
                          doors=[], aparts=house + pc)
    rec.models = models
    assert [b['path'] for b in models.boxes(rec)] == [p['path'] for p in house + pc]
    door = dict(node='com_doorway', centre=(1.5, 3.0), bbox=(1.0, 2.0, 2.9, 3.0), parts=[(2, 0)], opening='down')
    imp._BUILDINGS.clear()
    keep = imp.building_of(models, rec, door)
    imp._BUILDINGS.clear()
    assert keep == {(1, 0), (1, 1), (2, 0)}, keep        # the Center touches the house (a twentieth of a cell apart) and is not in it
    # A door under a door node of its own beside its building (Cerulean's gym: town004_00_obj/com_doorway03/doorway_01_gym beside bldg_gym)
    # names no building: the building is the one its box touches, and the Center against the gym is still another building.
    gym = [part((4, 0), 12.0, 18.0, 'town004_00_obj/bldg_gym/gym_wall'), part((5, 0), 14.0, 15.0, 'town004_00_obj/com_doorway03/doorway_01_gym', 'door')]
    pc2 = [part((6, 0), 18.05, 22.0, 'town004_00_obj/bldg_pc/roof_pc')]
    rec2 = imp.ModelRecord(area='area04', name='town004_00', root=(0.0, 0.0, imp.SCALE), lane_map=None, lane_log=print, lane=None,
                           doors=[], aparts=gym + pc2)
    rec2.models = models
    door2 = dict(node='doorway_01_gym', centre=(14.5, 3.0), bbox=(14.0, 15.0, 2.9, 3.0), parts=[(5, 0)], opening='down')
    keep2 = imp.building_of(models, rec2, door2)
    imp._BUILDINGS.clear()
    assert keep2 == {(4, 0), (5, 0)}, keep2
    # A model whose top node is the building itself (Bill's house: masaki_house_group/...) names that building's own groups, not other
    # buildings: touching decides, and the windows and corner blocks stay with the door's house.
    bill = [part((7, 0), 30.0, 36.0, 'masaki_house_group/masaki_house_window_group/w'), part((7, 1), 30.0, 36.0, 'masaki_house_group/masaki_house_kado_block_group/k'),
            part((8, 0), 31.0, 32.0, 'masaki_house_group/door_light/doorway_01', 'door')]
    rec3 = imp.ModelRecord(area='area04', name='road025_00', root=(0.0, 0.0, imp.SCALE), lane_map=None, lane_log=print, lane=None,
                           doors=[], aparts=bill)
    rec3.models = models
    door3 = dict(node='doorway_01', centre=(31.5, 3.0), bbox=(31.0, 32.0, 2.9, 3.0), parts=[(8, 0)], opening='down')
    keep3 = imp.building_of(models, rec3, door3)
    imp._BUILDINGS.clear()
    assert keep3 == {(7, 0), (7, 1), (8, 0)}, keep3


def test_c2364d7b_a_house_of_blocked_cells_that_no_entry_carries_is_drawn_where_the_model_has_it():
    """Celadon's rows of houses beside the Gym and the Mansion (0.20.5 drew them with the Gym that touched them; the node rule, 157c9778bd, stopped
    that and SF-4 left them out as buildings with no door): a house of cells that all block, with no entry on them and no door of the model under its
    node, stays, walls with roof (judged as one house by its whole box: a wall is thinner than half a cell); a house over a cell one walks on, over
    water, at an entry, under a door's node, already placed, or with no node of its own stays out, and roofs alone are never a house the rule keeps
    when their walls are not."""
    fm = rows_map('town', ['.' * 30 for _ in range(4)] + ['.' + 'X' * 28 + '.' for _ in range(3)] + ['.' * 30 for _ in range(3)])
    fm['tiles'][5] = fm['tiles'][5][:20] + 'W' * 4 + fm['tiles'][5][24:]
    def part(key, box, path):
        return dict(key=key, kind='building', bbox=box, path=path, tris=[], centre=((box[0] + box[1]) / 2, (box[2] + box[3]) / 2))
    node_of = imp.building_node
    # house A, cells (2..5, 4..6): a front wall slab thinner than half a cell, side walls, and the roof lid over all
    A = [part((1, 0), (1.6, 5.4, 6.3, 6.5), 'town_obj/houseA/wall'), part((1, 1), (1.6, 1.8, 3.6, 6.5), 'town_obj/houseA/wall'),
         part((1, 2), (1.5, 5.5, 3.5, 6.5), 'town_obj/houseA/roof')]
    walls_only = A[:2]
    assert area_rules.footprint_cells((1.6, 5.4, 6.3, 6.5)) == [], 'a slab alone stands on no cell: the cluster is what is judged'
    over_walk = [part((2, 0), (10.6, 13.4, 2.6, 6.4), 'town_obj/houseB/wall')]       # row 3 is walked on
    over_water = [part((3, 0), (19.6, 22.4, 3.6, 6.4), 'town_obj/houseW/wall')]      # (20..23, 5) is water
    at_door = [part((4, 0), (25.6, 27.4, 3.6, 6.4), 'town_obj/houseC/wall')]
    no_node = [part((5, 0), (6.6, 8.4, 3.6, 6.4), 'town_obj')]
    placed = [part((6, 0), (14.6, 16.4, 3.6, 6.4), 'town_obj/houseD/wall')]
    entry = [part((7, 0), (16.6, 17.4, 3.6, 6.4), 'town_obj/houseE/wall')]
    allp = A + over_walk + over_water + at_door + no_node + placed + entry
    gone = {p['key'] for p in allp}
    got = area_rules.decor_buildings(allp, fm, gone, {(6, 0)}, {'town_obj/houseC'}, node_of, {(17, 5)})
    assert got == {(1, 0), (1, 1), (1, 2)}, got
    assert area_rules.decor_buildings(A, fm, set(), set(), set(), node_of, set()) == set(), 'a part SF-4 did not take is not this rule\'s'
    assert area_rules.decor_buildings(A, fm, gone, set(), set(), node_of, {(3, 5)}) == set(), 'an entry under the house keeps all of it out'
    assert area_rules.footprint_cells((1.6, 4.4, 0.6, 3.4)) == [(x, z) for z in (1, 2, 3) for x in (2, 3, 4)]


def _decor_scene(walked_east_col=None):
    """A town 30 wide, 10 tall. The Gym (model box x 10.6..17.4, z 6.6..9.4) is placed 4 cells north (dst = src + (0, -4)); a door-less house beside it
    (model box x 17.5..22.4, z 6.6..9.4, touching the Gym within 0.1) stands over cells one walks on where the model has it (row 9 and 8 are open),
    and on blocked cells (rows 2..5) where the Gym's move carries it."""
    tiles = ['.' * 30 for _ in range(10)]
    for z in range(2, 6):
        tiles[z] = '.' * 10 + 'X' * 14 + '.' * 6              # x 10..23 blocked on rows 2..5
    if walked_east_col is not None:                              # one column of the landing opened: the house is too wide there
        tiles = [t[:walked_east_col] + '.' + t[walked_east_col + 1:] if 2 <= z < 6 else t for z, t in enumerate(tiles)]
    fm = rows_map('town', tiles)
    def part(key, box, kind='building'):
        return dict(key=key, kind=kind, bbox=box, path='town/x', tris=[], centre=((box[0] + box[1]) / 2, (box[2] + box[3]) / 2))
    gym = [part((1, 0), (10.6, 17.4, 6.6, 9.4))]
    house = [part((2, 0), (17.5, 22.4, 6.6, 9.4))]
    carrier = dict(entry=(14, 3), boxes=[g['bbox'] for g in gym], cover=set(), src=(14.0, 9.5), dst=(14.0, 5.5), k=1.0, axis=(1.0, 1.0), own=True)
    return fm, gym, house, carrier


def test_c2364d7b_a_decor_house_over_walked_cells_follows_the_one_own_building_it_touches():
    """The Celadon Gym row and Cerulean's Mart-side house stand over cells one walks on where the model has them; 0.20.5 drew them with the building
    that touched them. A door-less house that cannot stand in place follows the placement of the one own building it touches, tested on the cells it lands on.
    Today's rule (decor_buildings: in place only) draws neither."""
    fm, gym, house, carrier = _decor_scene()
    parts = gym + house
    gone = {(2, 0)}
    assert area_rules.decor_buildings(parts, fm, gone, {(1, 0)}, set(), imp.building_node, set()) == set(), 'today: not in place, nothing is drawn'
    stay, follow = area_rules.decor_houses(parts, fm, gone, {(1, 0)}, [], [carrier], set(), set())
    assert stay == set() and set(follow) == {(2, 0)}, (stay, follow)
    f = follow[(2, 0)]
    assert (f['dx'], f['dz'], f['kx'], f['kz'], f['squeeze']) == (0.0, -4.0, 1.0, 1.0, None), f
    assert f['box'] == [17.5, 22.4, 2.6, 5.4]


def test_c2364d7b_a_follower_too_wide_for_its_landing_is_squeezed_once_about_the_contact_face_or_left_out_whole():
    fm, gym, house, carrier = _decor_scene(walked_east_col=22)       # column 22 of the landing is walked: the house (to x 22.4) is 0.9 wide there
    stay, follow = area_rules.decor_houses(gym + house, fm, {(2, 0)}, {(1, 0)}, [], [carrier], set(), set())
    f = follow[(2, 0)]
    assert f['squeeze'] == ('x', 0.9) and abs(f['box'][0] - 17.5) < 1e-9 and f['box'][1] < 21.95, f        # pinned at its west face (the contact face): shrinks east
    fm2, gym, house, carrier = _decor_scene(walked_east_col=18)       # the walked column is at the contact face: no squeeze about it clears it
    why = []
    assert area_rules.decor_houses(gym + house, fm2, {(2, 0)}, {(1, 0)}, [], [carrier], set(), set(), why) == (set(), {})
    assert why and 'refuse' in why[0][0], why


def test_c2364d7b_a_house_is_never_a_follower_when_it_is_not_a_decor_house_or_not_one_carrier_alone():
    fm, gym, house, carrier = _decor_scene()
    gone = {(2, 0)}
    base = lambda **kw: area_rules.decor_houses(gym + house, fm, gone, {(1, 0)}, kw.get('doors', []), kw.get('carriers', [carrier]), kw.get('entries', set()), kw.get('occupied', set()))
    assert base()[1], 'sanity: it follows'
    assert base(doors=[(21.0, 22.0, 9.0, 9.9)]) == (set(), {}), 'a door of the model within 0.6 of its box: an entry house'
    assert base(entries={(20, 8)}) == (set(), {}), 'an entry cell in its box'
    assert base(carriers=[dict(carrier, own=False)]) == (set(), {}), 'the carrier is a stand-in or a donor copy'
    assert base(carriers=[carrier, dict(carrier, entry=(15, 3))]) == (set(), {}), 'two carriers touch it'
    assert base(carriers=[]) == (set(), {}), 'no carrier touches it'
    assert base(occupied={(20, 4)}) == (set(), {}), 'it lands on a cell of another placed building'
    withdoor = gym + house + [dict(key=(3, 0), kind='door', bbox=(18.0, 19.0, 9.4, 9.6), path='town/door', tris=[], centre=(18.5, 9.5))]
    assert area_rules.decor_houses(withdoor, fm, gone | {(3, 0)}, {(1, 0)}, [], [carrier], set(), set()) == (set(), {}), 'a part of a door in the cluster'
    # a cluster valid in place beside a moved building stays, zero move
    fm3, g3, h3, c3 = _decor_scene()
    fm3['tiles'] = [t if z not in (8, 9) else '.' * 10 + 'X' * 14 + '.' * 6 for z, t in enumerate(fm3['tiles'])]     # now its place cells (rows 7..9) are blocked too
    fm3['tiles'][7] = '.' * 10 + 'X' * 14 + '.' * 6
    assert area_rules.decor_houses(g3 + h3, fm3, gone, {(1, 0)}, [], [c3], set(), set()) == ({(2, 0)}, {})


def test_c2364d7b_the_rule_runs_on_the_maps_it_is_proven_on_only():
    # CHANGED (BUG-c2364d7b, option A decided 12-18): the old assertion kept Cerulean out of the list because its house beside the Mart was not yet measured
    # ('Cerulean needs the same debug line'); the 1.1.0 files and the rule's own run on Cerulean's real parts (test_cerulean_decor.py) now say it follows the
    # Mart squeezed by at most 10%, so Cerulean joins; Vermilion, Lavender and Cinnabar stay out until a census.
    assert area_rules.DECOR_MAPS == ('celadon', 'cerulean', 'saffron_connection')
    assert not {'vermilion', 'lavender', 'cinnabar_island'} & set(area_rules.DECOR_MAPS)


# --- BUG-c2364d7b, Celadon (12-17): a decor house on cells FireRed blocks stays; it is left out only on cells one walks on or as a duplicate ---------

def _celadon_scene():
    """Celadon's three decor clusters. A town 40 wide, 24 tall. House A (box x 17.6..24.3, z 7.8..10.8): all its cells are blocked, and a placed building's
    cover takes the one column x 18 (0.7 cell of its box): not a duplicate. House B (box x 24.2..28.2, z 15.8..18.8): blocked on rows 17 and 18, its eaves
    (the triangles above head height) reach out over the walked rows 16 and 19; its walls stand on the blocked rows only. House C (box x 30.6..34.4,
    z 5.6..8.4): over walked cells, it follows the one own building it touches (the Gym's placement, four cells north)."""
    tiles = ['.' * 40 for _ in range(24)]
    def block(x0, x1, z0, z1):
        for z in range(z0, z1 + 1):
            tiles[z] = tiles[z][:x0] + 'X' * (x1 - x0 + 1) + tiles[z][x1 + 1:]
    block(18, 24, 8, 11)
    block(24, 28, 17, 18)
    block(30, 35, 1, 4)
    fm = rows_map('celadon', tiles)
    def tri(x0, x1, z0, z1, y):
        return ('n', [(x0, y, z0), (x1, y, z0), (x1, y, z1)])
    def part(key, box, walls=None, kind='building'):
        wall = walls or box
        tris = [tri(wall[0], wall[1], wall[2], wall[3], 0.2), tri(wall[0], wall[1], wall[2], wall[3], 2.0)]       # a wall's foot and its top
        tris += [tri(box[0], box[1], box[2], box[3], 4.0)] if walls else []                                          # eaves over the whole box
        return dict(key=key, kind=kind, bbox=box, path='town/x', tris=tris, centre=((box[0] + box[1]) / 2, (box[2] + box[3]) / 2))
    a = part((2, 0), (17.6, 24.3, 7.8, 10.8))
    b = part((3, 0), (24.2, 28.2, 15.8, 18.8), walls=(24.2, 28.2, 16.6, 18.4))
    gym = part((1, 0), (24.0, 30.5, 5.6, 8.4))
    c = part((4, 0), (30.6, 34.4, 5.6, 8.4))
    carrier = dict(entry=(27, 4), boxes=[gym['bbox']], cover=set(), src=(27.0, 8.5), dst=(27.0, 4.5), k=1.0, axis=(1.0, 1.0), own=True)
    occupied = {(18, 9), (18, 10), (18, 11)}
    return fm, [gym, a, b, c], carrier, occupied


def test_c2364d7b_celadon_two_decor_houses_on_blocked_cells_stay_and_the_third_follows():
    fm, parts, carrier, occupied = _celadon_scene()
    why = []
    gone = {(2, 0), (3, 0), (4, 0)}
    stay, follow = area_rules.decor_houses(parts, fm, gone, {(1, 0)}, [], [carrier], set(), occupied, why)
    assert stay == {(2, 0), (3, 0)}, (stay, follow, why)
    assert set(follow) == {(4, 0)}, (stay, follow, why)


def test_c2364d7b_a_decor_house_whose_cells_are_mostly_a_placed_buildings_cover_is_a_duplicate_and_is_left_out():
    fm, parts, carrier, _ = _celadon_scene()
    cover = {(x, z) for x in range(18, 25) for z in range(8, 12)}
    why = []
    stay, follow = area_rules.decor_houses(parts, fm, {(2, 0)}, {(1, 0)}, [], [], set(), cover, why)
    assert stay == set() and follow == {} and why, (stay, follow, why)


def _ledge_ground_where(res, high_to, low_from, map_type=None):
    """A 3x3 map with a ledge cell (1, 1) jumped south on ground at 0 down to `high_to` (in z), -0.5 from `low_from` on, a straight fall between."""
    kw = {'map_type': map_type} if map_type else {}
    fm = rows_map('m', ['...', '.L.', '...'], **kw)
    fm['behaviors'][4] = 0x3b
    def at(z):
        if z <= high_to:
            return 0.0
        return -0.5 if z >= low_from else -0.5 * (z - high_to) / (low_from - high_to)
    return fm, [[at((j + 0.5) / res - 0.5)] * (3 * res) for j in range(3 * res)]


def test_bug_247379e8_a_ledge_the_ground_fell_at_before_its_jump_edge_gets_firered_s_drop_at_the_edge():
    """The model's own step lies half a cell early (Route 9 (36,4): the fall is between the cell's middle and a quarter beyond it, and the ground
    is level over the two quarters either side of the jump edge where the game draws the cliff). `ledge_stepped` (middle to middle) passes it; the
    face then stood on level ground, a flat slab. The rule is the same one: the ground falls across the jump edge, or the ledge gets FireRed's
    drop."""
    res = 8
    d = imp.LEDGE_DROPS[0x3b]
    fm, grid = _ledge_ground_where(res, 0.6, 1.1)
    assert imp.ledge_stepped(res, grid, 1, 1, d), "the middle-to-middle test is passed"
    assert not imp.ledge_edge_falls(res, grid, 1, 1, d), "and the ground is level where the face is drawn"
    assert imp.ledge_ground(fm, grid, res, log=lambda *x: None) == 1
    assert imp.ledge_edge_falls(res, grid, 1, 1, d)
    drop = terrain.sample(res, grid, 1, 1 + 0.3) - terrain.sample(res, grid, 1, 1 + 0.7)
    assert abs(drop - imp.LEDGE_STEP) < 1e-6, drop
    assert imp.ledge_ground(fm, grid, res, log=lambda *x: None) == 0, "a second pass changes nothing"


def _ledge_ground_late_step(res, map_type=None, total=0.5, slope=0.05):
    """A 3x3 map with a ledge cell (1, 1) jumped south: a gentle fall of `slope` over z 1.0..1.7 (the two ground quads either side of the jump edge,
    z 1.25 and 1.75, lie on it), then a step of the rest of `total` between z 1.7 and 1.9: the step stands outside the face quads."""
    kw = {'map_type': map_type} if map_type else {}
    fm = rows_map('m', ['...', '.L.', '...'], **kw)
    fm['behaviors'][4] = 0x3b
    def at(z):
        if z <= 1.0:
            return 0.0
        if z <= 1.7:
            return -slope * (z - 1.0) / 0.7
        return -total if z >= 1.9 else -slope - (total - slope) * (z - 1.7) / 0.2
    return fm, [[at((j + 0.5) / res - 0.5)] * (3 * res) for j in range(3 * res)]


def test_ledge_slabs_part_2_a_step_of_a_full_lip_outside_the_face_quads_gets_firered_s_drop_a_gentle_slope_stays():
    """The 78 route cells of part 2 (a): the ground falls a step (LIP_MIN_DROP, the least fall the game reads as a ledge) from the ledge cell's middle to
    the landing's, but less than a step across the two face quads, so the game's face stands on a near-level strip with no lip. FireRed's drop is
    built there. The same fall in all that is no step (the 0.125 test: a gentle slope, R24) is left as it is, and a town keeps its own rule (#755)."""
    res = 8
    d = imp.LEDGE_DROPS[0x3b]
    fm, grid = _ledge_ground_late_step(res)
    assert imp.ledge_stepped(res, grid, 1, 1, d) and imp.ledge_edge_falls(res, grid, 1, 1, d), "the part 1 rule passes it: the ground falls across the edge, a little"
    quad = terrain.sample(res, grid, 1, 1.25) - terrain.sample(res, grid, 1, 1.75)
    assert 0 < quad < imp.LIP_MIN_DROP and terrain.sample(res, grid, 1, 1) - terrain.sample(res, grid, 1, 2) >= imp.LIP_MIN_DROP
    assert imp.ledge_ground(fm, grid, res, log=lambda *x: None) == 1
    assert terrain.sample(res, grid, 1, 1.25) - terrain.sample(res, grid, 1, 1.75) >= imp.LIP_MIN_DROP - 1e-6, "a lip's worth of drop at the face now"
    assert imp.ledge_ground(fm, grid, res, log=lambda *x: None) == 0, "a second pass changes nothing"
    # a gentle slope all the way (0.15 in all, under a step) stays
    fm, grid = _ledge_ground_late_step(res, total=0.15, slope=0.1)
    before = [row[:] for row in grid]
    assert imp.ledge_ground(fm, grid, res, log=lambda *x: None) == 0 and grid == before
    # a town keeps its own rule
    fm, grid = _ledge_ground_late_step(res, map_type='MAP_TYPE_TOWN')
    before = [row[:] for row in grid]
    assert imp.ledge_ground(fm, grid, res, log=lambda *x: None) == 0 and grid == before


def test_bug_247379e8_a_ground_that_falls_across_the_jump_edge_is_kept_and_a_town_keeps_its_own_rule():
    res = 8
    d = imp.LEDGE_DROPS[0x3b]
    # The fall runs across the jump edge (a quarter either side of it): the model's own step, as before.
    fm, grid = _ledge_ground_where(res, 1.0, 2.0)
    assert imp.ledge_edge_falls(res, grid, 1, 1, d)
    assert imp.ledge_ground(fm, grid, res, log=lambda *x: None) == 0
    # A ground that rises across the edge falls nowhere there.
    assert not imp.ledge_edge_falls(res, [[0.0] * (3 * res) if (j + 0.5) / res - 0.5 < 1.5 else [0.25] * (3 * res) for j in range(3 * res)], 1, 1, d)
    # A town's ledge is the kit's raised ledge, built only where the model has no step of its own (#755): the step across the face stays as it was.
    fm, grid = _ledge_ground_where(res, 1.0, 1.6, map_type='MAP_TYPE_TOWN')
    before = [row[:] for row in grid]
    assert imp.ledge_edge_falls(res, grid, 1, 1, d, imp.TOWN_NO_STEP)
    assert imp.ledge_ground(fm, grid, res, log=lambda *x: None) == 0 and grid == before
    # ledge-face-seen: the early step (before the face quads) is no step of the model's own in a town either: the face would stand on level ground (a
    # flat slab, the riser bare), so the cell is built like a flat-ground ledge (it was left as the model's own, #755's first reading).
    fm, grid = _ledge_ground_where(res, 0.6, 1.1, map_type='MAP_TYPE_TOWN')
    assert not imp.ledge_edge_falls(res, grid, 1, 1, d, imp.TOWN_NO_STEP)
    assert imp.ledge_ground(fm, grid, res, log=lambda *x: None) == 1


def test_fuchsia_wedge_a_town_s_ledge_on_ground_that_barely_falls_is_built_whole():
    # Fuchsia's four ledge cells (5..8, 35) stand on ground that falls 0.002 to 0.004 across their jump (the model draws no ledge there): "no number" read
    # that as the model's own step for three of them and built only the fourth, one lone mound with a slanted end. A fall under TOWN_NO_STEP is no step
    # of the model's own: every cell of the run is built, side by side, ends sloping only at the run's two ends.
    rows = ['......', '.LLLL.', '......', '......']
    fm = rows_map('m', rows, map_type='MAP_TYPE_TOWN')
    for x in (1, 2, 3, 4):
        fm['behaviors'][6 + x] = 0x3b
    res = 4
    grid = [[1.0 - 0.003 * ((j + 0.5) / res - 0.5) for _ in range(6 * res)] for j in range(4 * res)]
    assert all(imp.ledge_stepped(res, grid, x, 1, (0, 1)) for x in (1, 2, 3, 4)), 'the old reading: any fall is a step'
    assert imp.ledge_ground(fm, grid, res, log=lambda *x: None) == 4
    at = lambda x, z: grid[round((z + 0.5) * res - 0.5)][round((x + 0.5) * res - 0.5)]
    assert at(2.0625, 1.4375) == at(3.0625, 1.4375) == at(2.5625, 1.4375) and at(2.0625, 1.4375) > 1.4, 'one level over the run\'s middle cells'


def test_cerulean_edges_a_town_ledge_cell_is_the_model_s_own_step_only_where_the_ground_falls_across_its_face():
    # cerulean-edges (#755 narrowed): the model's own step is left as it is because the model draws the drop. Where the ground falls from the upper cell to
    # the landing cell but NOT across the jump edge's face quads (a quarter either side), the game's face stands on level ground: a flat slab, and
    # #755's reason does not hold. That cell is built like a flat-ground ledge; a cell whose ground does fall across its face stays the model's.
    rows = ['.....', '.....', '.LL..', '.....', '.....']
    fm = rows_map('m', rows, map_type='MAP_TYPE_TOWN')
    for x in (1, 2):
        fm['behaviors'][10 + x] = 0x3b
    res = 4
    pos = lambda k: (k + 0.5) / res - 0.5
    # x = 1: the step lies at z 1.25 (before the cell's middle, none across its face); x = 2: the step lies across the face, z 2.5
    grid = [[0.5 if pos(j) < (1.25 if pos(i) < 1.5 else 2.5) else 0.0 for i in range(5 * res)] for j in range(5 * res)]
    assert imp.model_steps(grid, res, 1, 2, (0, 1)) and imp.model_steps(grid, res, 2, 2, (0, 1))
    assert not imp.ledge_edge_falls(res, grid, 1, 2, (0, 1)) and imp.ledge_edge_falls(res, grid, 2, 2, (0, 1))
    before = [row[:] for row in grid]
    assert imp.ledge_ground(fm, grid, res, log=lambda *x: None) == 1
    east = [(i, j) for j in range(5 * res) for i in range(5 * res) if 1.5 <= pos(i) < 2.5]
    assert [grid[j][i] for i, j in east] == [before[j][i] for i, j in east], 'the cell whose ground falls across its face is untouched'
    west = [(i, j) for j in range(5 * res) for i in range(5 * res) if 0.5 <= pos(i) < 1.5]
    assert [grid[j][i] for i, j in west] != [before[j][i] for i, j in west], 'the cell with no fall across its face is built'


def test_ledge_face_seen_a_town_ledge_whose_ground_falls_off_the_face_is_built_unless_a_cliff_piece_covers_it():
    # ledge-face-seen (Fuchsia (4,30..34) and (28,30..34): the ground falls between the cell's middle and a quarter beyond it, level over the two quarters
    # either side of the jump edge where the game draws its face; the middle-to-middle test passes it): in a town the cell is built like a flat-ground ledge,
    # so the face stands where the ground falls. A cell a Let's Go cliff piece covers (Viridian (7..40,30)) has no game face: its ground is left as it is.
    res = 8
    d = imp.LEDGE_DROPS[0x3b]
    fm, grid = _ledge_ground_where(res, 0.6, 1.1, map_type='MAP_TYPE_TOWN')
    assert imp.ledge_stepped(res, grid, 1, 1, d, imp.TOWN_NO_STEP) and not imp.ledge_edge_falls(res, grid, 1, 1, d, imp.TOWN_NO_STEP)
    before = [row[:] for row in grid]
    assert imp.ledge_ground(fm, grid, res, log=lambda *x: None, covered={(1, 1)}) == 0 and grid == before
    assert imp.ledge_ground(fm, grid, res, log=lambda *x: None, covered=set()) == 1 and grid != before
    # the same ground under a fall under TOWN_NO_STEP across the edge is flat: also built (the Fuchsia wedge), and a map that is no town keeps its own rule
    fm, grid = _ledge_ground_where(res, 0.6, 1.1)
    assert imp.ledge_ground(fm, grid, res, log=lambda *x: None) == 1


def test_ledge_face_seen_covered_ledges_reads_the_cliff_pieces_of_the_models_before_the_ground_is_shaped(monkeypatch):
    # A cliff piece whose triangles lie over the ledge cell's jump zone and reach from the upper ground (0) to the lower (-0.5) covers it; a town only.
    res = 8
    fm, grid = _ledge_ground_where(res, 0.6, 1.1, map_type='MAP_TYPE_TOWN')
    piece = [[(0.8, 0.0, 1.2), (1.2, 0.0, 1.3), (1.0, -0.5, 1.6)]]
    monkeypatch.setattr(imp.terrain, 'cliff_triangles', lambda m, root, prefix: piece)
    md = [{'rec': {'m': None}, 'root': (0, 0, 1.0)}]
    assert imp.covered_ledges(fm, md, grid, res) == {(1, 1)}
    fm2, grid2 = _ledge_ground_where(res, 0.6, 1.1)
    assert imp.covered_ledges(fm2, md, grid2, res) == set()
    monkeypatch.setattr(imp.terrain, 'cliff_triangles', lambda m, root, prefix: [])
    assert imp.covered_ledges(fm, md, grid, res) == set()
