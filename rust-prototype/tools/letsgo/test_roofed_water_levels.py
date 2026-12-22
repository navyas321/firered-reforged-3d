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
