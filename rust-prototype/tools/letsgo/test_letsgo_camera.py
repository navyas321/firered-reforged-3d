import struct

import import_letsgo_trade as trade


def test_a_near_plane_that_moves_is_read_as_one_value_a_frame():
    # ev0330_masaki (BILL's cottage): near and fov move inside a shot.
    assert trade.in_metres(10.0) == 0.1
    assert trade.in_metres([10.0, 20.0]) == [0.1, 0.2]


def test_a_particle_tracks_place_and_size_are_read_in_metres():
    # ev0330_masaki: 0xd is where a track's effect stands (centimetres), 0xf how large it is.
    def record(start, end, track, op, *values):
        return struct.pack('<4I', start, end, track, op << 16) + struct.pack('<4f', *values)

    data = struct.pack('<4I', 0, 0, 0, 1353) + record(136, 136, 41, 0xd, 497.81, 0, 216.03, 0) + record(714, 714, 47, 0xf, 3, 3, 3, 0)
    assert trade.places(data) == {41: [(136, 'at', [4.9781, 0.0, 2.1603])], 47: [(714, 'scale', [3.0, 3.0, 3.0])]}
