"""The sea is the datum (SF-9h, BUG-18d92d0a): the one sea of Kanto stands at Let's Go's own level everywhere; where land would be flooded after its
lift, the LAND comes up, never the sea. Each test fails on the rule before it (SF-9e's sea that went down with its model, SF-9f's seam bend).
usage: python test_sea_datum.py   (or pytest)"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_field as field  # noqa: E402
import terrain  # noqa: E402
import wet_rules  # noqa: E402

RES = 1


def test_the_sea_never_moves_whatever_the_model_does():
    assert field.area_sea_lift(-2.15) == 0.0, "Route 13's model went down 2.15: its sea stays at -0.5"
    assert field.area_sea_lift(0.3, seam=-2.43) == 0.0, "SF-9f's bend at a seam is gone"
    assert field.area_sea_lift(0.3) == 0.0
    assert field.area_sea_lift(8.87) == 8.87, "above the plateau a map's water goes up with it (the plateau rule)"
    assert field.area_sea_lift(-2.8, laid=True) == 0.0


def test_no_sea_is_cut_away_for_a_second_sheet_to_flicker_against():
    cells, own = {(1, 0), (2, 0), (3, 0)}, {(3, 0)}
    assert field.sea_cells(cells, own, -2.15) == cells
    assert field.sea_cells(cells, own, 0.0) == cells


def _map(mid, w, h, connections):
    return dict(id=mid, tiles=['.' * w] * h, cells=[0] * (w * h), behaviors=[0] * (w * h), warps=[], connections=connections, props=[])


def _grid(w, h, rows):
    """rows: z -> height; a grid at RES samples a cell."""
    return dict(res=RES, width=w, height=h, grid=[[rows(z)] * (w * RES) for z in range(h * RES)])


def _edge_world():
    a = _map('a', 6, 8, [dict(direction='left', map='b', offset=0)])
    b = _map('b', 2, 8, [dict(direction='right', map='a', offset=0)])
    return a, {'a': a, 'b': b}


def test_an_edge_made_wholly_of_water_measures_nothing():
    a, maps = _edge_world()
    made = {'b': _grid(2, 8, lambda z: 2.0)}
    water = {'a': {(0, z) for z in range(8)}, 'b': {(1, z) for z in range(8)}}
    grid = [[0.0] * (6 * RES) for _ in range(8 * RES)]
    assert field.edge_level(a, grid, RES, maps, made, log=lambda *x: None, water=water) == (0.0, [])


def test_a_mixed_edge_leaves_out_the_pairs_where_either_cell_is_water():
    a, maps = _edge_world()
    made = {'b': _grid(2, 8, lambda z: 5.0 if z < 4 else 1.0)}      # the water half is high (a dug bed's neighbour), the dry half 1.0
    water = {'a': {(0, z) for z in range(4)}, 'b': {(1, z) for z in range(4)}}
    grid = [[0.0] * (6 * RES) for _ in range(8 * RES)]
    offset, _ = field.edge_level(a, grid, RES, maps, made, log=lambda *x: None, water=water)
    assert abs(offset - 1.0) < 1e-6, offset


def test_two_models_that_draw_the_sea_keep_the_levels_they_were_made_at():
    def model(v, seam):
        return {'grid': [[v] * (8 * RES) for _ in range(2 * RES)], 'seam': seam, 'own_sea': True}
    models = [model(0.0, {'right': 4.0}), model(-1.0, {'left': 4.0})]
    field.join_heights(models, RES, 8, 2)
    assert models[1]['offset'] == 0.0, "two seas are not shifted against each other (Route 12's three, Route 20's two)"
    plain = [dict(m, own_sea=False) for m in models]
    field.join_heights(plain, RES, 8, 2)
    assert abs(plain[1]['offset'] - 1.0) < 1e-6, "ground still meets ground"


def _flood(offset, sample, firered, sea=-0.5):
    """A one-cell-wide shore: water at (0, 0), a walkable dry cell at (1, 0) whose samples are `sample`."""
    grid = [[-3.0, sample]]
    return field.flood_lift(grid, RES, offset, sea, water={(0, 0)}, walk={(1, 0)}, firered=firered)


def test_flooded_land_on_a_model_map_comes_up_to_lets_gos_own_height():
    assert _flood(-2.15, -0.05, firered=False) == 0.0, "Route 13: the shore sample lies at -2.2 after the lift: the lift is dropped"


def test_a_beach_on_firereds_ground_is_raised_to_the_bank_over_the_sea():
    assert abs(_flood(0.0, -1.73, firered=True) - 1.35) < 1e-6, "Route 19: its beach at -1.73 is 1.23 under the sea; up to -0.38"


def test_land_that_is_not_flooded_and_a_deck_over_open_water_keep_their_lift():
    assert _flood(-1.26, 1.0, firered=False) == -1.26, "dry land over the sea: nothing to raise"
    grid = [[-3.0, -3.0]]
    assert field.flood_lift(grid, RES, -1.26, -0.5, water={(0, 0), (1, 0)}, walk=set(), firered=False) == -1.26, "a deck over open water"


def test_a_rock_named_for_the_sea_is_not_the_models_own_water():
    verts = [(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 0.0, 1.0)]
    def mask(name, shader):
        mesh = {'polys': [{'material': 0, 'faces': [0, 1, 2]}]}
        m = {'groups': [{'mesh': 0}], 'meshes': [mesh], 'materials': [{'name': name, 'shader': shader}]}
        real, terrain.decode_vertices = terrain.decode_vertices, (lambda _mesh: (3, [verts]))
        try:
            return terrain.water_mask([m], (0, 0, 1.0), 2, 2, 1, bodies_only=True)
        finally:
            terrain.decode_vertices = real
    assert any(any(r) for r in mask('sea_com', 'FieldWaterShader01')), "a sea body is water"
    assert not any(any(r) for r in mask('searock02_com', 'FieldRockShader01')), "a rock named for the sea is dry"


def test_land_beside_water_stands_over_it_and_a_shallow_cell_is_held_shallow():
    level = {(0, 0): -0.5 - 0.3, (2, 0): -0.5 + 0.2, (4, 0): -0.5 - 0.5}
    top = {(1, 0): -0.5, (3, 0): -0.5}
    out = wet_rules.shore_levels(level, top, walk={(0, 0), (2, 0), (4, 0)}, shallow={(4, 0)})
    assert abs(out[(0, 0)] - (-0.5 + 0.12)) < 1e-6, "0.3 under its neighbour's top: raised to top + 0.12"
    assert (2, 0) not in out, "0.2 over: untouched"
    assert abs(out[(4, 0)] - (-0.5 - 0.10)) < 1e-6, "FireRed's shallow water: held 0.10 under the top, no deeper"


if __name__ == '__main__':
    for name, fn in list(globals().items()):
        if name.startswith('test_'):
            fn()
            print('ok', name)


def test_the_ground_the_standing_pieces_are_set_on_is_the_ground_written_on_a_laid_sea_with_a_pond_group():
    # C39 failed on Route 19 (sea1, 12-17): the pieces were set on a grid whose pond beds were lowered to the pond's own level, the written ground
    # lowered them under the laid sea (a rim under SEA_LEVEL). import_map lowers the grid the pieces stand on with one_water(True, ponds, [SEA_LEVEL]);
    # the written ground uses stand_in.sea_beds(..., [sea level]): the two must give the same ground, or C39 stops the import.
    import test_stand_in
    import stand_in
    import area_rules
    import harbour_rules
    fm = test_stand_in.made(['..WW', '..WW', '....', 'W...'], 'secondary/sevii_islands_45', kind='MAP_TYPE_ROUTE')
    res = 4
    ground = lambda x, z: 0.0
    flat = [[0.0] * (4 * res) for _ in range(4 * res)]
    standing = [row[:] for row in flat]
    field.lower_pond_beds(standing, res, harbour_rules.one_water(True, area_rules.ponds(fm, ground), [field.SEA_LEVEL])[1])
    written = [row[:] for row in flat]
    field.lower_pond_beds(written, res, stand_in.sea_beds('m', fm, ground, [field.SEA_LEVEL]))
    assert standing == written, "the standing pieces' ground must be the written ground (C39)"
    plain = [row[:] for row in flat]
    field.lower_pond_beds(plain, res, area_rules.ponds(fm, ground))
    assert plain != written, "a pond's own level is not the bed under a laid sea: the old stand grid was wrong"


def _sea_map(mid, rows, connections):
    return dict(id=mid, tiles=rows, cells=[0] * (len(rows) * len(rows[0])), behaviors=[0] * (len(rows) * len(rows[0])), warps=[], connections=connections, props=[])


def test_route_twelves_sea_joins_the_coast_so_its_models_never_lift_it():
    """Route 12's three area models rose 0.76 to 0.88 (the plateau rule took their sheets to 0.26 to 0.38); their water goes on across the border into Route 13."""
    twelve = _sea_map('r12', ['....', '.WW.', '.WW.', '.WWW'], [dict(direction='down', map='r13', offset=0)])
    thirteen = _sea_map('r13', ['..W.', '..W.'], [dict(direction='up', map='r12', offset=0)])
    maps = {'r12': twelve, 'r13': thirteen}
    sea = field.border_sea_cells(twelve, maps)
    assert {(1, 1), (2, 2), (2, 3)} <= sea, "the water that reaches the border is sea, and the water joined to it"
    for rose in (0.76, 0.88, 0.76):
        assert field.area_sea_lift(rose, sea=True) == 0.0, "its sheet stays at -0.5"


def test_a_lake_wholly_inside_a_raised_model_still_rises_with_it():
    """Ruin Valley's case, unchanged: water that touches no border where the water goes on is inner water, the plateau rule's."""
    valley = _sea_map('v', ['....', '.WW.', '.WW.', '....'], [dict(direction='down', map='next', offset=0)])
    nxt = _sea_map('next', ['WWWW'], [dict(direction='up', map='v', offset=0)])
    maps = {'v': valley, 'next': nxt}
    assert field.border_sea_cells(valley, maps) == set(), "water on the neighbour's side only: no pair of water both sides"
    assert field.area_sea_lift(8.87, sea=False) == 8.87
    assert field.area_sea_lift(0.76) == 0.76, "it rose above the plateau and takes its lake with it"


def test_a_border_pair_needs_water_on_both_sides_and_follows_the_offset():
    a = _sea_map('a', ['..W', '..W'], [dict(direction='right', map='b', offset=1)])
    b = _sea_map('b', ['W...', 'W...', '....'], [dict(direction='left', map='a', offset=-1)])
    assert field.border_sea_cells(a, {'a': a, 'b': b}) == {(2, 0), (2, 1)}
    a2 = _sea_map('a2', ['..W', '..W'], [dict(direction='right', map='c', offset=1)])
    c = _sea_map('c', ['....', 'W...', '....'], [dict(direction='left', map='a2', offset=-1)])
    assert field.border_sea_cells(a2, {'a2': a2, 'c': c}) == set(), "the water across is on the other row (offset 1: a's row 1 meets c's row 0)"


def test_a_flat_island_at_minus_2_62_beside_the_sea_at_minus_0_5_comes_up_to_the_shore_height():
    """Cinnabar's land stood flat at -2.62 (Route 20's old sea level) beside water at the sea's -0.5: the land comes up to the sea plus the bank, on either ground."""
    shore = -0.5 + field.BANK
    off = _flood(-2.24, shore, firered=False)       # a model map (Cinnabar is one: a town with no ledge cells): the lift is dropped, the model's own shore meets its sea
    assert off == 0.0 and shore + off >= shore - 1e-9
    off = _flood(0.0, -2.62, firered=True)           # FireRed's ground: the whole flat shore is raised until its lowest sample stands at the bank
    assert abs((-2.62 + off) - shore) < 1e-6 and -2.62 + off >= shore - 1e-9


def _real_maps():
    return field.world()


def test_the_sea_across_cinnabars_two_borders_is_one_sea_that_never_lifts():
    """Cinnabar joins Route 21 South on its top edge and Route 20 on its right edge (the map data's own connections and water cells): the water on both sides
    of each border is sea, whatever the neighbour's model rose or sank."""
    maps = _real_maps()
    cin, r20, r21 = maps['cinnabar_island'], maps['route20'], maps['route21_south']
    assert {(c['direction'], c['map'], c['offset']) for c in cin['connections']} == {('up', 'route21_south', 0), ('right', 'route20', 0)}
    top = {(x, 0) for x, ch in enumerate(cin['tiles'][0]) if ch == 'W' and r21['tiles'][-1][x] == 'W'}
    right = {(len(cin['tiles'][0]) - 1, z) for z, row in enumerate(cin['tiles']) if row[-1] == 'W' and r20['tiles'][z][0] == 'W'}
    assert top and right
    sea = field.border_sea_cells(cin, maps)
    assert top <= sea and right <= sea, "every water cell on a border with water across it is sea, on Cinnabar's side"
    assert {(x, len(r21['tiles']) - 1) for x, _ in top} <= field.border_sea_cells(r21, maps), "and on Route 21 South's side"
    assert {(0, z) for _, z in right} <= field.border_sea_cells(r20, maps), "and on Route 20's side"
    for rose in (-2.24, 0.0, 0.76, 8.87):
        assert field.area_sea_lift(rose, sea=True) == 0.0


def test_inner_water_whose_model_sits_lower_stays_at_the_datum():
    """A pond below its surroundings (its model went down): the plateau rule lifts only what rose above it, so the water is never moved down either."""
    assert field.area_sea_lift(-2.15) == 0.0 and field.area_sea_lift(-0.4) == 0.0 and field.area_sea_lift(field.PLATEAU) == 0.0


def test_the_maps_lift_comes_first_so_a_flat_island_far_under_the_sea_is_no_longer_low_when_the_wet_rules_run():
    """The importer lifts the map's level (flood_lift, in level_with_sea) while it makes the map's ground; the wet rules run after the whole run (water_pass), on
    the files and the height grid as written. So on a Cinnabar-type map the wet rules see the lifted island: no cell is named as low ground and no edge row stands
    above the cells inland of it. Left unlifted, the same island is named (the water's level is then in question) and not raised into a dyke."""
    import tempfile
    import test_wet_rules as tw
    tiles = ['....W']
    sea = -0.5
    low = -2.62
    off = field.flood_lift([[low] * 4 + [-3.0]], RES, 0.0, sea, water={(4, 0)}, walk={(3, 0)}, firered=True)      # the map's lift, as the importer takes it
    for lifted, grid_level in ((True, low + off), (False, low)):
        folder = tempfile.mkdtemp()
        grid = [[grid_level] * 4 + [-3.0, -3.0]]
        ground = tw.ground_scene(folder, range(4), grid)
        water = tw.water_scene(folder, [4], sea)
        got = wet_rules.plan(tw.fm_of(tiles), [ground, water], grid, RES)
        if lifted:
            assert got['lowland'] == [] and got['raised'] == []
            levels = {round(grid_level, 3)}
            assert len(levels) == 1 and grid_level >= sea + field.BANK - 1e-9, "the whole island is at or above the bank: no edge row over the cells inland of it"
        else:
            assert [c for c, _, _, _ in got['lowland']] == [(3, 0)], "unlifted, the edge cell is named"
            assert got['raised'] == [], "and not raised into a dyke by W1b or by the shore rule"


def test_the_rule_that_sets_a_water_level_records_it_in_the_height_file():
    assert field.record_water_levels({}, [(-0.5, False), (-0.5, False)]) == {'sea_level': -0.5}
    assert field.record_water_levels({'grid': []}, [(8.37, True), (-0.5, False)]) == {'grid': [], 'sea_level': -0.5, 'lake_levels': [8.37]}
    assert field.record_water_levels({}, [(8.37, True), (8.371, True)]) == {'lake_levels': [8.37, 8.371]}
    assert field.record_water_levels({}, []) == {}, "no water file written: nothing recorded"


def test_a_model_s_own_water_on_a_plateau_lifts_with_its_model_but_the_sea_stays_at_the_datum():
    """Route 10 and Route 23 at 1.1.0 (82c6932af3 kept every model's own water at the datum: `water_lift=0.0`): the river of a model that rose over the plateau
    lies at the datum 9.75 under its bank. Inner water (no border where the water goes on) lifts with its model, as `area_sea_lift` has it; a joined sea or a
    model that did not rise stays; a model with no water of its own has none to place."""
    assert field.own_water_lift(True, 8.87, False) is None, "Route 10 (a plateau river): the water lifts with its model"
    assert field.own_water_lift(True, 8.87, True) == 0.0, "water that goes on across a border is the sea: the datum"
    assert field.own_water_lift(True, 0.3, False) == 0.0, "a model that did not rise over the plateau keeps its sea at the datum"
    assert field.own_water_lift(False, 8.87, False) is None
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert "water_lift=own_water_lift(" in src and "water_lift=0.0 if md.get('own_sea') else None" not in src


def test_the_setup_row_names_route_10_and_route_23_only():
    """Measured (no import) on the 1.1.0 made files: the maps whose lowest ground under their water cells is more than 1.0 over the held level and whose water
    is not joined across a border are Route 10 (ground 7.75 over water -0.03) and Route 23 (1.38 over -0.5); Route 4's pool is joined (a body step's)."""
    import json
    row = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                       'a-plateau-river-stays-at-its-bank-with-its-model.json')
    assert sorted(json.load(open(row, encoding='utf-8'))['areas']) == ['route10', 'route23']
