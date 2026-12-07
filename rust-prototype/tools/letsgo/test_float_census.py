import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import float_census  # noqa: E402


def test_a_piece_off_the_ground_is_listed_and_one_on_it_is_not():
    slope = lambda x, z: 0.5 * x                                  # a ground that rises along x
    on = ('tree', 'on', [(2.0, 1.0, 3.0), (2.0, 1.1, 3.1), (2.1, 4.0, 3.0)])            # its foot at 1.0 = 0.5 * 2.0
    floating = ('hedge', 'up', [(4.0, 2.3, 1.0), (4.0, 2.4, 1.1)])                       # ground there 2.0: 0.3 above
    sunk = ('boulder', 'down', [(6.0, 2.9, 2.0)])                                          # ground 3.0: 0.1 under
    near = ('tree', 'near', [(8.0, 4.04, 2.0)])                                            # 0.04 off: within the tolerance
    got = float_census.census([on, floating, sunk, near], slope)
    assert [(k, n) for k, n, _, _ in got] == [('hedge', 'up'), ('boulder', 'down')], got
    assert [round(g, 2) for *_, g in got] == [0.3, -0.1], got
    assert float_census.census([floating], slope, offset=0.3) == [], 'the scene\'s own offset over the grid is taken out'
    assert float_census.piece_kind('tree001_newsha1|tree19_01_com') == 'tree' and float_census.piece_kind('grass01_com') is None
