"""Water under a roof (BUG-1aadb31e) is water: the walk's levels take it as water, so it gets the water's level and no ground is laid on it. A made-up map."""
import wet_rules

#        a quay's roof: the two middle cells are FireRed water under it (passable, elevation 1, no way to them from land)
TILES = ['XXXX', 'W..W', 'WWWW']
CELLS = [0, 0, 0, 0, 0, 0x1000, 0x1000, 0, 0, 0, 0, 0]


def test_a_roofed_cell_is_water_to_the_walks_levels(monkeypatch):
    fm = dict(tiles=TILES, cells=CELLS, behaviors=[0] * 12)
    seen = {}

    def plan(got, *rest, **more):
        seen['tiles'] = got['tiles']
        return dict(raised=[], sunk=set())

    monkeypatch.setattr(wet_rules, 'model_layers', lambda *a: ({}, {}, {}))
    monkeypatch.setattr(wet_rules, 'plan_from', plan)
    sunk, dry = wet_rules.level_from_models(fm, [], 0.0, [[0.0] * 8 for _ in range(6)], 2, False)
    assert seen['tiles'] == ['XXXX', 'WWWW', 'WWWW'] and not sunk and not dry, seen
    assert fm['tiles'] == TILES, 'the map itself is not rewritten'


def test_the_roofed_cells_take_the_waters_level_through_the_real_plan(monkeypatch):
    """Review of #1699: the test above replaces the plan, so the line that sets a roofed cell's samples never ran. Land at 0 in the north row; sea at -0.5
    over its bed in the south row; under the roof the models have the bed and no water (the water pass lays its own sheet there)."""
    res = 2
    fm = dict(id='made_up', tiles=TILES, cells=CELLS, behaviors=[0] * 12)
    layers = {(j, i): [(0.0, 'land', 'sand_com')] if j < res else [(-1.0, 'land', 'sand_com')] + ([(-0.5, 'water', 'sea_com')] if j >= 2 * res or i < res or i >= 3 * res else [])
              for j in range(3 * res) for i in range(4 * res)}
    monkeypatch.setattr(wet_rules, 'model_layers', lambda *a: (layers, {'sand_com': 1.0, 'sea_com': 1.0}, {'sand_com': wet_rules.gf2glb.KIND_GROUND, 'sea_com': wet_rules.gf2glb.KIND_WATER}))
    grid = [[0.0] * (4 * res) for _ in range(3 * res)]
    wet_rules.level_from_models(fm, [], 0.0, grid, res, False)
    assert {grid[j][i] for j in range(res, 2 * res) for i in range(res, 3 * res)} == {-0.5}


def test_a_walked_cell_under_water_with_no_ground_beside_it_does_not_stop_the_import(monkeypatch):
    """Review of #1699: the levels now run inside the import, over every model's whole layers; what the water pass stops on there is left as it is."""
    res = 2
    fm = dict(id='made_up', tiles=['W.W'], cells=[0] * 3, behaviors=[0] * 3)
    layers = {(j, i): [(-1.0, 'land', 'sand_com'), (-0.5, 'water', 'sea_com')] if res <= i < 2 * res else [(-0.5, 'water', 'sea_com')]
              for j in range(res) for i in range(3 * res)}
    monkeypatch.setattr(wet_rules, 'model_layers', lambda *a: (layers, {'sea_com': 1.0}, {}))
    grid = [[-1.0] * (3 * res) for _ in range(res)]
    sunk, dry = wet_rules.level_from_models(fm, [], 0.0, grid, res, False)
    assert sunk == [] and dry == [] and grid == [[-1.0] * (3 * res) for _ in range(res)]
