"""Rules of the fitted-scenery importer on made-up maps (no game files): S-1 levelling, S-2 a ledge's drop, S-4 the scale floor,
S-7 and S-14 one grass per patch and none in a cave. Each checks against a number of the design or of FireRed (a ledge is a
step of half a tile), not against the code's own output."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules, terrain, import_letsgo_field as imp, world_fit  # noqa: E402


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


def test_s4_a_building_is_never_drawn_under_three_quarters_a_landmark_keeps_its_own_at_the_best_scale_of_a_quarter():
    class Models:
        def aparts(self, rec):
            return [dict(kind='building', key=(0, 1), bbox=(0, 1, 0, 1), tris=[('wall01', [(0, 0, 0), (1, 0, 0), (0, 1, 0)])])]
    rec = dict(name='r')
    door = dict(node='n', centre=(0.5, 0.5), bbox=(0, 1, 0, 1), opening=(0, 1), parts=[(0, 1)])
    saved = (world_fit.door_face, world_fit.tile_face, area_rules.placed_cells)
    world_fit.door_face = lambda d: (0.0, 0.0)
    world_fit.tile_face = lambda at, op: (0.0, 0.0)
    # Every scale of a quarter or more covers a walkable cell; only a smaller one clears.
    area_rules.placed_cells = lambda parts, src, dst, k, ground, fm, free=(), low=None: ([(0, 0), (1, 0)] if k >= 0.7 else [], 0.0)
    try:
        gate = dict(kind='gate', at=(1, 1), cells=[(1, 1)], map='gate')
        assert imp.place_building(Models(), [(rec, door, 'own')], gate, {}, lambda x, z: 0.0, log=lambda *x: None) is None
        # S-23: the building paired with the way in by its door that edges ONE cell is kept over the kind's stand-in
        area_rules.placed_cells = lambda parts, src, dst, k, ground, fm, free=(), low=None: ([(0, 0)] if k >= 0.7 else [], 0.0)
        got = imp.place_building(Models(), [(rec, door, 'own')], gate, {}, lambda x, z: 0.0, log=lambda *x: None)
        assert got is not None and got['cells'] == [(0, 0)]
        area_rules.placed_cells = lambda parts, src, dst, k, ground, fm, free=(), low=None: ([(0, 0), (1, 0)] if k >= 0.7 else [], 0.0)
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
        def aparts(self, rec):
            return [dict(kind='building', key=(0, 1), bbox=(0, 1, 0, 1), tris=[('wall01', [(0, 0, 0), (1, 0, 0), (0, 1, 0)])])]
    rec = dict(name='r')
    door = dict(node='n', centre=(0.5, 0.5), bbox=(0, 1, 0, 1), opening=(0, 1), parts=[(0, 1)])
    saved = (world_fit.door_face, world_fit.tile_face, area_rules.placed_cells)
    world_fit.door_face = lambda d: (0.0, 0.0)
    world_fit.tile_face = lambda at, op: (0.0, 0.0)
    gym = dict(kind='gym', at=(1, 1), cells=[(1, 1)], map='gym')
    fm = dict(tiles=['..'], behaviors=[0, 0])
    try:
        # only a width scale of 15% clears the cell: fitted, the door face fixed (the cells ask for kx), one axis at a time
        area_rules.placed_cells = lambda parts, src, dst, k, ground, fm, free=(), low=None, kx=1.0, kz=1.0: ([] if kx <= 0.85 and kz == 1.0 else [(0, 0)], 0.0)
        got = imp.place_building(Models(), [(rec, door, 'own')], gym, fm, lambda x, z: 0.0, log=lambda *x: None, pinned=True)
        assert got is not None and got['cells'] == [] and got['axis'] == (0.85, 1.0), got
        # nothing within 15% clears it: D-617, the entry is never left undrawn: the building that covers the fewest cells at its best fit is kept, its cells listed; nothing is cut
        area_rules.placed_cells = lambda parts, src, dst, k, ground, fm, free=(), low=None, kx=1.0, kz=1.0: ([(0, 0)], 0.0)
        logged = []
        kept = imp.place_building(Models(), [(rec, door, 'own')], gym, fm, lambda x, z: 0.0, log=logged.append, pinned=True)
        assert kept is not None and kept['cells'] == [(0, 0)], kept
        assert any('STAND-IN' in l for l in logged) and any('keeps the building' in l for l in logged)
        # a door cell is never a fault: the cell the building covers is a door's
        fm2 = dict(tiles=['..'], behaviors=[0, 96])
        area_rules.placed_cells = lambda parts, src, dst, k, ground, fm, free=(), low=None, kx=1.0, kz=1.0: ([] if (1, 0) in free else [(1, 0)], 0.0)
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
    assert bytes(g.bin[:24]) == struct.pack('<6f', *flat)
    g.acc([0, 1, 2, 4000000000], 'SCALAR', comp=5125, target=34963)
    assert bytes(g.bin[24:40]) == struct.pack('<4I', 0, 1, 2, 4000000000)
    assert g.j['accessors'][0]['min'] == [0.5, -1.25, 1e-3] and g.j['accessors'][0]['max'] == [7.0, 0.0, 3.0]
