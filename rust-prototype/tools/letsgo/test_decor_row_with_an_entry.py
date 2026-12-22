"""Saffron's terrace of decor houses (BUG-c2364d7b, D-1366): Let's Go draws the houses south of Saffron's road as one row (x 17.2..41.3, z 20.2..23.3) and an entry's
cell (27, 21) lies inside its box. A row over a way in is no decor house: it is left out whole, long or short, and the way in's building stands on FireRed's block and
is opened there (block_fit.py). No row is slid, cut round an entry or claimed by one."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
from test_stage2_rules import rows_map  # noqa: E402


def scene(xs=((18, 24), (24, 30), (30, 36), (36, 42))):
    tiles = ['.' * 46 for _ in range(26)]
    for z in (19, 20, 21):
        tiles[z] = '.' * 18 + 'X' * 26 + '.' * 2
    fm = rows_map('saffron', tiles)
    row = [dict(key=(i, 0), kind='building', bbox=(float(a), float(b), 19.6, 21.4), path='town011_00_obj/area07_minka/x', tris=[],
                centre=((a + b) / 2, 20.5)) for i, (a, b) in enumerate(xs)]
    return fm, row


def test_a_row_with_an_entry_in_its_box_is_left_out_whole_however_long():
    for xs in (((18, 24), (24, 30), (30, 36), (36, 42)), ((24, 30),)):
        fm, row = scene(xs=xs)
        why = []
        stay, follow = area_rules.decor_houses(row, fm, {p['key'] for p in row}, set(), [], [], {(27, 21)}, set(), why)
        assert stay == set() and follow == {} and why[0][0] == 'an entry in its box', (stay, why)


def test_no_row_is_slid_or_claimed():
    for name in ('slide_row', 'SLIDE_STEPS', 'DECOR_SLIDE_MAPS', 'row_claims'):
        assert not hasattr(area_rules, name), name
