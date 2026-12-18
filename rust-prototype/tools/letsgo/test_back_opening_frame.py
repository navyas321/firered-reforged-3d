"""BUG-2071c0c1 (Cerulean's burgled house: a wall with no hole where its back way in is): the doorway frame a back way in takes.
Let's Go's houses open to the south only. A back way in whose arrow points north (the building's wall faces north) must still get the kit's frame:
the frame of the opposite opening if the kit has one, else the frame of the side's own opening, set by its rear face (a frame is the same from
either side). A side no frame of the kit opens to gets none (Route 10's back opening: the kit has no sideways frame; it is not drawn)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as imp  # noqa: E402


def cand(opening, name='house'):
    return ({'name': name}, {'opening': opening, 'parts': [(1, 1)]})


def test_north_back_way_takes_a_south_opening_frame():
    got = imp.back_opening_door([cand('down')], 'up')
    assert got is not None and got[1]['opening'] == 'down'


def test_the_opposite_opening_is_preferred():
    got = imp.back_opening_door([cand('up', 'a'), cand('down', 'b')], 'up')
    assert got[0]['name'] == 'b'


def test_a_side_the_kit_has_no_frame_for_gets_none():
    assert imp.back_opening_door([cand('down')], 'left') is None
    assert imp.back_opening_door([], 'up') is None
