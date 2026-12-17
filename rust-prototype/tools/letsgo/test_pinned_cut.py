"""BUG-268a6413 (D-1152, replacing D-1141): the entry's own building at its best pinned fit that still covers one or two edge cells one walks on is kept and
marked to be cut by pieces over them (`scene_ground.cut_over_cells`, the deck's cut): at most 2 cells, none a door cell or in front of a door, each with a
walkable cell beside it that the building does not cover; else it stays a stand-in as D-595 has it. Made maps, parts and scene: no game file is read."""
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


def place(top, pinned=True, width=2.0):
    fm = made_map(ROWS)
    door = dict(opening='down', bbox=(3.0, 5.0, 3.875, 4.0), centre=(4.0, 3.9375), node='door', parts=[(1, 0)], kind='gate')
    rec = dict(doors=[door], name='own')
    wall = box_building(0.0, 8.0, 1.0, 4.5)
    # a strip along the door's own row, to its right: scaling about the door's face never takes it off the row
    parts = [wall, strip(6.0, 6.0 + width, 4.5, 5.5, top)]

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


def test_one_or_two_edge_cells_are_cut_by_pieces_and_the_building_is_kept():
    chosen, lines = place(0.5)
    assert chosen is not None and chosen['cells'] == [], lines
    assert chosen['cut'] == ((6, 4), (7, 4)), chosen
    assert (2, 0) in chosen['keep'] and (1, 0) in chosen['keep'], 'no whole part is taken off: the cut is by pieces'
    assert any('D-1152' in l for l in lines), lines


def test_the_cut_holds_for_a_wall_that_reaches_head_height_too():
    chosen, lines = place(2.0)
    assert chosen is not None and chosen['cut'] == ((6, 4), (7, 4)) and (2, 0) in chosen['keep'], lines


def test_more_than_two_cells_stay_a_stand_in():
    chosen, lines = place(0.5, width=3.0)
    assert chosen is not None and 'cut' not in chosen and len(chosen['cells']) == 3, (chosen, lines)
    assert any('STAND-IN for this building (D-595)' in l for l in lines), lines


def test_the_bounds_of_the_cut():
    fm = made_map(ROWS)
    free = lambda cells, door=(), cover=(): imp.cut_cells_ok(cells, door, set(cover), fm)
    assert free([(6, 4)]) and free([(6, 4), (7, 4)])
    assert not free([]) and not free([(5, 4), (6, 4), (7, 4)]), 'one or two'
    assert not free([(6, 4)], door=[(6, 4)]), 'never a door cell or the cell in front of a door'
    assert not free([(6, 4)], cover=[(6, 5), (5, 4), (7, 4), (6, 3)]), 'no walkable neighbour the building leaves free: a tunnel into the building'
    assert free([(6, 4)], cover=[(5, 4), (7, 4), (6, 3)]), 'one free neighbour is enough (a notch at the edge)'
