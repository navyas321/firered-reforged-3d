"""R24: the rules Routes 24 and 25 needed (a hedge of loose cards kept or taken away a cell at a time, rock fills from whole rocks).
Hand-made parts, pure Python: no game file is read.
usage: python test_north_rules.py   (or pytest)
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import area_rules  # noqa: E402


def card(i, x, z, size=0.3):
    """A loose hedge card (no trunk) of one tree material, its middle at (x, z)."""
    tri = (('tree06_01', ((x - size, 1.0, z - size), (x + size, 1.0, z - size), (x, 1.2, z + size))),)
    return dict(kind='tree', tris=list(tri), bbox=(x - size, x + size, z - size, z + size), centre=(x, z), path='h', key=(0, i), low=1.0)


def test_loose_cards_stay_cards_by_default_and_join_by_cell_for_the_north():
    # Four cards in one cell (middles in cell (3, 3)), spread so that no two lie in each other's boxes, and one in the next cell.
    parts = [card(0, 2.7, 3.0, 0.05), card(1, 3.0, 2.7, 0.05), card(2, 3.3, 3.0, 0.05), card(3, 3.0, 3.3, 0.05), card(4, 4.2, 3.0, 0.05)]
    assert len(area_rules.things(parts)) == 5
    joined = area_rules.things(parts, by_cell=True)
    assert sorted(len(t['parts']) for t in joined) == [1, 4]


def test_a_cell_of_cards_is_kept_or_taken_whole():
    parts = [card(0, 2.8, 3.0, 0.05), card(1, 3.2, 3.0, 0.05)]
    for t in area_rules.things(parts, by_cell=True):
        assert len(t['parts']) == 2
