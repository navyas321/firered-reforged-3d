"""low-pieces-left (1.3.1): a placed building (a gate, a house's eave) that reaches into the space RED's body takes over a cell he walks on slides back along its door's
axis by the least quarter cells that clear it (slide_back with body=True: no second function); one that already stands clear is left. Made-up maps, no game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import import_letsgo_field as imp  # noqa: E402
from test_over_walked import FLAT, box  # noqa: E402

FM = dict(tiles=['.....', '..XXX', '.....'])      # the walked cell (1, 1) lies left of the blocked row


def house(x0):
    return [box((0, 0), x0, 4.4, 0.6, 1.4, y1=3.0, kind='building', name='house01')]


def test_a_wall_that_reaches_0_1_into_the_box_of_a_walked_cell_slides_back_by_a_quarter():
    parts = house(1.15)                       # its left wall 0.1 inside the box of (1, 1) (x 0.75 to 1.25)
    cells, _ = area_rules.placed_box_cells(parts, (0, 0), (0, 0), 1.0, FLAT, FM)
    assert cells == [(1, 1)], cells
    door = dict(opening='left')
    slid = imp.slide_back(parts, {(0, 0)}, (0, 0), (0, 0), 1.0, FLAT, FM, (), door, body=True)
    assert slid is not None and slid[2] == 0.25, slid
    assert area_rules.placed_box_cells(parts, (0, 0), slid[0], 1.0, FLAT, FM)[0] == []


def test_a_wall_clear_of_the_box_is_not_slid():
    parts = house(1.3)
    assert area_rules.placed_box_cells(parts, (0, 0), (0, 0), 1.0, FLAT, FM)[0] == []
    assert imp.slide_back(parts, {(0, 0)}, (0, 0), (0, 0), 1.0, FLAT, FM, (), dict(opening='left'), body=True) is None


def test_the_slide_for_the_body_box_is_at_most_half_a_cell():
    parts = house(0.7)                          # the wall stands 0.55 in the box of (1, 1): half a cell does not clear it
    assert imp.slide_back(parts, {(0, 0)}, (0, 0), (0, 0), 1.0, FLAT, FM, (), dict(opening='left'), body=True, slide_max=imp.BODY_SLIDE_MAX) is None
