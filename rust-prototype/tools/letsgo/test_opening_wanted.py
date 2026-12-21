"""safari-entrance-left (1.3.1): an entry of several cells in a row (the Safari Zone's three warp cells (25..27, 30) in its south wall, Route 12's gate)
is walked up to from the side ACROSS the row. A walkable cell beside the row's end (the gap in the wall goes on at (24, 30)) is no way up to it: with
two sides found `opening_wanted` said None, the building was asked for with no wanted opening, its walls fell on the cells one walks out onto and the
entry was left with the game's own kit pieces (a dark board in a frame set in plain stone). No game files: a made-up map.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_field as imp  # noqa: E402


def fm(rows):
    return dict(tiles=rows, cells=[0] * (len(rows) * len(rows[0])), behaviors=[0] * (len(rows) * len(rows[0])), warps=[], connections=[], props=[])


ROWS = ['............',
        '............',
        'XXXX....XXXX',      # the wall's gap: (4..7, 2) walkable, the entry's cells (5..7, 2)
        'XXXXXXXXXXXX',
        'XXXXXXXXXXXX']


def test_a_gap_that_goes_on_beside_a_row_of_cells_is_no_way_up_to_it():
    e = dict(cells=[(5, 2), (6, 2), (7, 2)], at=(6.0, 2.0))
    assert imp.opening_wanted(fm(ROWS), e) == 'up'


def test_a_single_cell_keeps_every_side():
    e = dict(cells=[(5, 2)], at=(5.0, 2.0))
    assert imp.opening_wanted(fm(ROWS), e) is None, "a lone cell with ground on two sides: no side is wanted, as before"


def test_a_row_walked_up_to_from_two_sides_across_it_is_still_none():
    rows = ['XXXXXXXXXXXX', '............', 'XXXX....XXXX', '............', 'XXXXXXXXXXXX']
    e = dict(cells=[(5, 2), (6, 2), (7, 2)], at=(6.0, 2.0))
    assert imp.opening_wanted(fm(rows), e) is None
