"""route24-sky-hole: a walked sample over water far below it is bare ground, which the game draws."""
import import_letsgo_field as f


def test_water_far_under_a_walked_cell_draws_no_ground_there():
    fm = dict(tiles=['.W'])
    wall = dict(tiles=['XW'])
    res = 2
    grid = [[4.45] * 4 for _ in range(2)]
    layers = {(0, 0): [(4.44, 'land', 'grass')], (0, 1): [(3.03, 'water', 'sea_com')],          # the slit beside a bridge's edge
              (1, 0): [(3.03, 'water', 'sea_com'), (4.31, 'land', 'bridge')], (1, 1): [(4.3, 'water', 'shallows')]}
    holes = [[False] * 4 for _ in range(2)]
    assert f.bare_samples(fm, layers, holes, res, grid) == [(0, 1)], 'the deck and the shallows draw; the water cell is its own'
    assert f.bare_samples(wall, layers, holes, res, grid) == [], 'a blocked cell over the sea takes no ground slab'
    assert f.bare_samples(fm, layers, holes, res) == [], 'without the heights: as before'
