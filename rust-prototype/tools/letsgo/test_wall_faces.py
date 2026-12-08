"""D-260, no invisible walls: the rule that lists a blocked cell whose side shows nothing, and the report's copy of the game's own.

No game files: a made-up map and made-up cover samples.
"""
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))
import wall_faces  # noqa: E402


def fm(rows):
    return {'tiles': rows}


def test_a_side_with_nothing_at_its_edge_is_an_invisible_wall():
    # Row 0 blocks, row 1 is open: the south side of every cell of row 0 is the side one meets it from.
    m = fm(['XXX', '...'])
    centre = wall_faces.rect_samples(0.9, -0.1, 1.1, 0.1)                   # a trunk in the middle of cell (1, 0)
    assert wall_faces.bare_cells(m, centre) == [(0, 0), (1, 0), (2, 0)]
    edge = wall_faces.rect_samples(-0.5, 0.0, 2.5, 0.5)                    # undergrowth along the whole south half
    assert wall_faces.bare_cells(m, edge) == []
    assert wall_faces.bare_cells(m, wall_faces.rect_samples(0.5, 0.0, 1.5, 0.5)) == [(0, 0), (2, 0)], 'a side is judged on its own band'


def test_a_cell_nobody_walks_up_to_has_no_side_to_show():
    m = fm(['XXX', 'XXX', 'XXX'])
    assert wall_faces.bare_cells(m, set()) == []
    water = fm(['XW', 'WW'])
    assert wall_faces.bare_cells(water, set()) == [], 'water is no open side'
    assert wall_faces.bare_cells(fm(['X.']), set()) == [(0, 0)]


def test_the_cells_a_fence_or_a_sign_shows_whole_count_whole():
    m = fm(['X', '.'])
    assert wall_faces.bare_cells(m, set()) == [(0, 0)]
    assert wall_faces.bare_cells(m, wall_faces.whole_cells(set(), {(0, 0)})) == []


def test_the_report_and_the_game_agree_on_the_kit_tree_reach():
    import world_gaps_report as r
    src = open(os.path.join(os.path.dirname(os.path.dirname(HERE)), 'src', 'world_fill.rs'), encoding='utf-8').read()
    reach = json.loads(re.search(r'pub const KIT_TREE_REACH: \[f32; 3\] = (\[[0-9., ]+\]);', src).group(1))
    assert r.KIT_TREE_REACH == reach
    assert float(re.search(r'pub const FACE_SHOWN: f32 = ([0-9.]+);', src).group(1)) == wall_faces.FACE_SHOWN


def test_a_tree_row_at_the_edge_of_a_lawn_is_listed_when_its_crown_stops_short():
    import world_gaps_report as r
    # Two rows of tree tiles (0x0e) over a lawn; the trees stand at the middle of each 2x2 block of them.
    w = 4
    m = {'tiles': ['XXXX', 'XXXX', '....'], 'cells': [0x0e] * 12, 'behaviors': [0] * 12, 'map_type': 'MAP_TYPE_ROUTE', 'tree_metatiles': [0x0e],
         'bush_metatiles': [], 'fence_metatiles': [], 'stone_metatiles': [], 'props': []}
    spots = r.kit_tree_spots(m, (), True, 3)
    assert len(spots) == 2 and all(s[0][1] == 0.5 for s in spots)
    # The south side of row 1 is 1.0 from them across: under a crown of 0.8 it is bare, and the filler list says so.
    assert r.bare_face(m, 0, 1, spots)
    assert (0, 1, 'bush') in r.fillers(m, lambda x, z: 0.0, True, (), True, 3)
    assert not r.bare_face(m, 0, 1, [((0.5, 1.5), 1.2)])
