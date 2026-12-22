import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import import_letsgo_field as field  # noqa: E402


def test_a_map_on_a_laid_sea_comes_up_over_it():
    """BUG-5d7e1a40: Route 19's beach lay under the sea it was laid on."""
    sea = field.sea_to_stand_over(True, False, True, False, False)
    assert sea == dict(level=field.SEA_LEVEL, firered=False)
    assert field.sea_to_stand_over(True, True, True, True, False) is None and field.sea_to_stand_over(False, False, False, True, False) is None
    res = 2
    grid = [[0.0, 0.0, 0.0, 0.0] for _ in range(2)]
    lifted = field.flood_lift(grid, res, -1.831, sea['level'], {(1, 0)}, {(0, 0)}, False)
    assert lifted == 0.0 and grid[0][0] + lifted > sea['level']
