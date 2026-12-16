"""BUG-268a6413 (D-1141, S-24 on a pinned map): the entry's own building at its best pinned fit that still covers a cell one walks on is kept without the
low part (a step, a strip, wholly under head height) that alone covers it; a part that reaches head height is a wall and the building stays a stand-in
(D-595 / D-617, unchanged). Made maps and parts: no game file is read."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as imp
from test_area_rules import made_map
from test_meet_ground import box_building

# FireRed blocks rows 0..3; row 4 and below are open. The entry (a door in the building's front) is (4, 4).
ROWS = ['XXXXXXXXX', 'XXXXXXXXX', 'XXXXXXXXX', 'XXXXXXXXX', '.........', '.........', '.........', '.........']


def strip(x0, x1, z0, z1, top):
    """A low part standing in front of the walls: a box with a top face `top` high."""
    quad = lambda y: [((x0, y, z0), (x1, y, z0), (x1, y, z1)), ((x0, y, z0), (x1, y, z1), (x0, y, z1))]
    face = []
    for i in range(int((z1 - z0) / 0.25)):          # the box is solid: a wall in every quarter of a cell across it
        zm = z0 + 0.125 + 0.25 * i
        face += [((x0, 0.0, zm), (x1, 0.0, zm), (x1, top, zm)), ((x0, 0.0, zm), (x1, top, zm), (x0, top, zm))]
    tris = [('bm_comwall01', t) for t in quad(0.0) + quad(top) + face]
    return dict(key=(2, 0), kind='building', tris=tris, bbox=(x0, x1, z0, z1))


def place(top, pinned=True):
    fm = made_map(ROWS)
    door = dict(opening='down', bbox=(3.0, 5.0, 3.875, 4.0), centre=(4.0, 3.9375), node='door', parts=[(1, 0)], kind='gate')
    rec = dict(doors=[door], name='own')
    wall = box_building(0.0, 8.0, 1.0, 4.5)
    # a strip along the door's own row, to its right: scaling about the door's face never takes it off the row
    parts = [wall, strip(6.0, 8.0, 4.5, 5.5, top)]

    class Models:
        def aparts(self, r, trees=True):
            return parts
        boxes = aparts

        def lighten(self, r):
            pass
    entry = dict(at=(3.5, 4.0), kind='gate', map='m', cells=[(3, 4), (4, 4)])
    lines = []
    chosen = imp.place_building(Models(), [(rec, door, 'own')], entry, fm, lambda x, z: 0.0, log=lines.append, pinned=pinned)
    return chosen, lines


def test_a_low_strip_over_the_one_cell_left_is_taken_off_and_the_building_is_kept():
    chosen, lines = place(0.5)
    assert chosen is not None and chosen['cells'] == [], lines
    assert (2, 0) not in chosen['keep'] and (1, 0) in chosen['keep'], 'the strip is off, the walls stay'
    assert any('D-1141' in l for l in lines), lines


def test_a_part_that_reaches_head_height_is_a_wall_and_the_fit_is_as_it_was():
    chosen, lines = place(2.0)
    # D-595 / D-617, unchanged: the building is kept at its best pinned fit with the cells it still covers listed, and the log says so
    assert chosen is not None and chosen['cells'] == [(6, 4), (7, 4)] and (2, 0) in chosen['keep'], lines
    assert any('STAND-IN for this building (D-595)' in l for l in lines), lines
    assert not any('D-1141' in l for l in lines), lines
