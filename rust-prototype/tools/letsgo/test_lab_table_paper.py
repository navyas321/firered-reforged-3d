"""G17 (vp-lab-table-paper): Oak's Lab's table piece (t001r0301) carried paper01_r025r01, the printed-paper atlas of another building, as a flat
sheet on the table top (12 vertices, y 0.67): it drew as a white folded slab on each round table. A paper material whose room code is no part of any
other material's code in the piece is left off; a sheet of the room's own code, and a piece of nothing but paper, stay."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402


def tri(m):
    return (m, (0, 1, 2), None, None)


def test_another_rooms_paper_sheet_is_left_off_the_table():
    names = {0: 'table02_t001r0301', 1: 'paper01_r025r01'}
    kept = [t[0] for t in rooms.without_foreign_paper([tri(0), tri(1)], lambda m: names[m])]
    assert kept == [0]


def test_the_rooms_own_paper_and_a_lone_sheet_stay():
    own = {0: 'table02_t001r0301', 1: 'paper01_t001r0301'}
    assert [t[0] for t in rooms.without_foreign_paper([tri(0), tri(1)], lambda m: own[m])] == [0, 1]
    lone = {1: 'paper01_r025r01'}
    assert [t[0] for t in rooms.without_foreign_paper([tri(1)], lambda m: lone[m])] == [1]


def test_made_asks_for_it():
    src = open(os.path.join(HERE, 'import_letsgo_rooms.py'), encoding='utf-8').read()
    assert src.count('tris = without_foreign_paper(tris, lambda m: material_name(mdl, m))') == 2
