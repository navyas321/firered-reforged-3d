"""S-31: two walkable cells FireRed puts on one level get no riser (hand-made grids, pure Python)."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as f

RES = 4


def grid_of(w, h, height):
    """A res-4 grid of w x h cells, each sample at height(x, z) of its tile coordinates."""
    return [[height((i + 0.5) / RES - 0.5, (j + 0.5) / RES - 0.5) for i in range(w * RES)] for j in range(h * RES)]


def fm_of(rows):
    return {'id': 't', 'tiles': rows, 'connections': []}


def test_a_step_between_walkable_cells_is_levelled_away():
    fm = fm_of(['.' * 9] * 7)
    g = grid_of(9, 7, lambda x, z: 4.0 if x < 4.5 else 4.8)      # a 0.8 riser mid-map
    assert f.riser_pairs(fm, g, RES)
    f.level_walkable(fm, g, RES, log=lambda *_: None)
    assert f.riser_pairs(fm, g, RES) == []


def test_flat_ground_is_left_alone():
    fm = fm_of(['.' * 6] * 6)
    g = grid_of(6, 6, lambda x, z: 4.0)
    before = [r[:] for r in g]
    assert f.level_walkable(fm, g, RES, log=lambda *_: None) == 0
    assert g == before


def test_a_ledge_wall_or_water_keeps_its_drop():
    fm = fm_of(['.' * 9, '.' * 9, 'LLLLLLLLL', '.' * 9, '.' * 9])
    g = grid_of(9, 5, lambda x, z: 4.0 if z < 2.5 else 3.5)       # FireRed's half-tile ledge
    assert f.riser_pairs(fm, g, RES) == []
    fm['tiles'] = ['.' * 9, '.' * 9, 'XXXXXXXXX', '.' * 9, '.' * 9]
    g = grid_of(9, 5, lambda x, z: 4.0 if z < 2 else 6.0)         # a wall between two levels: not a riser
    assert f.riser_pairs(fm, g, RES) == []


def test_slope_is_spread_and_the_map_border_is_held():
    fm = fm_of(['.' * 12] * 3)
    fm['connections'] = [{'direction': 'left', 'map': 'x'}]
    g = grid_of(12, 3, lambda x, z: 4.0 if x < 5.5 else 6.0)
    edge = [row[0] for row in g]
    f.level_walkable(fm, g, RES, log=lambda *_: None)
    assert f.riser_pairs(fm, g, RES) == []
    assert [row[0] for row in g] == edge                          # the seam stays level
    assert abs(f.terrain.sample(RES, g, 5, 1) - f.terrain.sample(RES, g, 6, 1)) <= f.CENTRE_STEP + 0.01


def test_the_cells_beside_a_ledge_are_its_lip_not_a_riser():
    fm = fm_of(['.' * 9, '.' * 9, '....L....', '.' * 9, '.' * 9])
    g = grid_of(9, 5, lambda x, z: 3.5 if abs(x - 4) < 0.4 and 2.6 < z < 3.4 else 4.0)   # the ledge's taper pulls the cell beside it down
    assert (4, 3) in f.ledge_touch(fm['tiles']) and (3, 2) in f.ledge_touch(fm['tiles'])
    assert f.riser_pairs(fm, g, RES) == []
    before = [r[:] for r in g]
    f.level_walkable(fm, g, RES, log=lambda *_: None)
    assert g == before


if __name__ == '__main__':
    for n, fn in sorted(globals().items()):
        if n.startswith('test_'):
            fn(); print('ok', n)
