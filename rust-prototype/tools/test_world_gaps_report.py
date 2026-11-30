"""Tests for world_gaps_report.py on a small made-up map (no game files)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import world_gaps_report as r

TREE = 0x0e


def made_up_map():
    # 4 x 2 cells. Row 0: a tree block at x 0-1 (anchor at the even cell 0,0), a tree cell at x 3 whose block anchor
    # (2, 0) is not a tree (so nothing is drawn on it), and an open cell at x 2. Row 1: a plain blocked cell at x 0
    # (a cube is drawn), open cells elsewhere.
    tiles = ['XX.X', 'X...']
    cells = [TREE | 1 << 10, TREE | 1 << 10, 1, TREE | 1 << 10,
             TREE | 1 << 10, 1, 1, 1]
    cells[4] = 0x50 | 1 << 10  # row 1, x 0: blocked, not a tree
    return dict(id='t', tiles=tiles, cells=cells, behaviors=[0] * 8, props=[], warps=[], connections=[], indoor=False)


def test_blocked_tile_with_nothing_drawn_is_listed_and_covered_ones_are_not():
    m = made_up_map()
    blocked, looks = r.blocked_lists(m, r.kit_cover(m))
    assert [b['tile'] for b in blocked] == [[3, 0]]
    assert blocked[0]['covered'] < 0.5
    # The tree block at (0, 0) covers (1, 1) too, an open cell: it looks blocked and is open.
    assert [x['tile'] for x in looks] == [[1, 1]]


def test_a_lets_go_tree_nearby_means_no_kit_tree():
    m = made_up_map()
    blocked, _ = r.blocked_lists(m, r.kit_cover(m, lg_trees=[(0.5, 0.5)]))
    assert [b['tile'] for b in blocked] == [[0, 0], [1, 0], [3, 0]]


def test_triangle_cover_counts_samples_inside_it():
    full = r.tri_samples([(-0.5, 1, -0.5), (0.5, 1, -0.5), (0.5, 1, 0.5)]) | r.tri_samples([(-0.5, 1, -0.5), (0.5, 1, 0.5), (-0.5, 1, 0.5)])
    assert r.share_by_tile(full) == {(0, 0): 1.0}


def test_door_parts_are_connected_pieces():
    tris = [('/x/inndoor/m', [(1, 0, 1), (1.2, 0, 1), (1, 0, 1.2)]), ('/x/inndoor/m', [(5, 0, 5), (5.2, 0, 5), (5, 0, 5.2)]),
            ('/x/house', [(9, 0, 9), (9, 0, 9), (9, 0, 9)])]
    parts = sorted(r.door_parts(tris))
    assert len(parts) == 2 and abs(parts[0][0] - 1.07) < 0.01 and abs(parts[1][1] - 5.07) < 0.01


if __name__ == '__main__':
    for n, f in list(globals().items()):
        if n.startswith('test_'):
            f()
    print('ok')
