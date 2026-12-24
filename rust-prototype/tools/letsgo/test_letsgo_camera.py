import import_letsgo_trade as trade


def test_a_near_plane_that_moves_is_read_as_one_value_a_frame():
    # ev0330_masaki (BILL's cottage): near and fov move inside a shot.
    assert trade.in_metres(10.0) == 0.1
    assert trade.in_metres([10.0, 20.0]) == [0.1, 0.2]
