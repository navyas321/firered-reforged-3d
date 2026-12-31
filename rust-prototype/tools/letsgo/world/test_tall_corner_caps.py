"""BUG-5e1a7bc1: the maker hands the rock a boulder's cell as floor (the boulder stands on it), beside Navel Rock's slanting coasts laid as
water. A boulder's cell is no walk: the rock beside takes nothing from it, or the lanes of rock beside the two pockets lie a course down, in
path ground, from each pocket to the sea."""
import make_zone
import made_water
from test_made_ground import NAVEL_ROWS, rows_field, stands


def test_a_boulder_s_cell_laid_as_floor_hands_the_rock_beside_it_nothing():
    boulders = {(x, z) for x, z, _, _ in NAVEL_ROWS['boulders']}
    zone = dict(NAVEL_ROWS, cells=make_zone.floored(NAVEL_ROWS['cells'], boulders),
                slants=[[4, 1, 1], [14, 1, -1], [3, 2, 1], [15, 2, -1], [2, 3, 1], [16, 3, -1]])
    field = rows_field(made_water.under_rocks(zone))
    lane = [(2, 5), (3, 5), (4, 5), (14, 5), (15, 5), (16, 5), (6, 7)]
    assert [stands(field, c) for c in lane] == [1.81] * 7
