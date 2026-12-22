"""D-260, no invisible walls: the rule that lists a blocked cell whose side shows nothing, and the report's copy of the game's own.

No game files: a made-up map and made-up cover samples.
"""
import os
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


def test_every_blocked_tree_cell_the_kit_dresses_is_undergrowth_in_the_report():
    import world_gaps_report as r
    # D-703 (world_fill.rs every_blocked_tree_cell_the_kit_dresses_gets_undergrowth): two rows of tree tiles (0x0e) over a lawn, a kit
    # tree over each 2x2 block of them: every blocked cell is undergrowth, the cells under the crowns too, and no open cell gets anything.
    m = {'tiles': ['XXXX', 'XXXX', '....'], 'cells': [0x0e] * 12, 'behaviors': [0] * 12, 'map_type': 'MAP_TYPE_ROUTE', 'tree_metatiles': [0x0e],
         'bush_metatiles': [], 'fence_metatiles': [], 'stone_metatiles': [], 'props': []}
    assert sorted(r.fillers(m, lambda x, z: 0.0, True, (), True, 3)) == [(x, z, 'bush') for x in range(4) for z in range(2)]


def test_a_cave_lists_no_cell_for_the_games_bush_on_which_a_stone_stands(tmp_path, monkeypatch):
    """BUG-d497c68c: a bright bush stood in Rock Tunnel beside its own stone."""
    monkeypatch.setattr(wall_faces, 'map_samples', lambda *a: 'samples')
    monkeypatch.setattr(wall_faces, 'bare_cells', lambda fm, s: [(1, 1), (2, 2)])
    monkeypatch.setattr(wall_faces, 'stood_on', lambda s, x, z: (x, z) == (1, 1))
    assert wall_faces.write_walls(str(tmp_path), 'made', dict(cave=True), {}, None, None) == [(2, 2)]
    assert wall_faces.write_walls(str(tmp_path), 'made', dict(), {}, None, None) == [(1, 1), (2, 2)], 'outdoors as before'
