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


def test_a_tree_number_is_read_in_its_own_tileset():
    m = made_up_map()
    m['tilesets'] = ['primary/general', 'secondary/pallet_town']
    assert r.is_tree(m, 0x0e) and r.is_tree(m, 0x2aa)
    m['tilesets'] = ['primary/general', 'secondary/cerulean_city']
    assert r.is_tree(m, 0x0e) and not r.is_tree(m, 0x2aa)
    del m['tilesets']
    assert r.is_tree(m, 0x2aa), 'an older import without tilesets: every listed number'


def test_kit_doors_stand_on_the_face_one_walks_through():
    # 3 x 3: a building row on top. (1, 0): FireRed's door (entered walking north); (0, 1): an open tile with a south
    # arrow warp; (2, 1): an open doorway against the building to its north.
    tiles = ['XXX', '...', '...']
    m = dict(id='t', tiles=tiles, cells=[1 << 10] * 3 + [1] * 6, behaviors=[0, r.MB_WARP_DOOR, 0, 0x65, 0, 0x60, 0, 0, 0],
             props=[], connections=[], indoor=False,
             warps=[dict(at=[1, 0], map='in'), dict(at=[0, 1], map='in'), dict(at=[2, 1], map='in'), dict(at=[1, 2], map='out')])
    maps = {'in': dict(indoor=True), 'out': dict(indoor=False)}
    rows = {tuple(d['tile']): d for d in r.kit_doors(m, maps)}
    assert set(rows) == {(1, 0), (0, 1), (2, 1)}, 'only ways into buildings'
    assert rows[(1, 0)]['face'] == [1, 0.5] and rows[(1, 0)]['door']
    assert rows[(0, 1)]['into'] == [0, 1] and rows[(0, 1)]['face'] == [0, 0.5] and not rows[(0, 1)]['door']
    assert rows[(2, 1)]['into'] == [0, -1] and rows[(2, 1)]['face'] == [2, 1.5]
    # Under a house prop the building draws its own door.
    m['props'] = [dict(kind='house', at=[0, 0], size=[3, 1])]
    assert (1, 0) not in {tuple(d['tile']) for d in r.kit_doors(m, maps)}


def test_an_open_entry_tile_gets_walls_on_its_free_sides():
    # The same made-up map as world_fill.rs: open entry tiles (1, 1) and (2, 1) walked into southward, open ground at
    # (0, 1), a blocked cell at (3, 1): one wall, on (1, 1)'s west face.
    tiles = ['....', '...X', 'XXXX']
    beh = [0] * 12
    beh[5] = beh[6] = 0x65
    m = dict(id='t', tiles=tiles, cells=[1] * 7 + [1 << 10] * 5, behaviors=beh, props=[], connections=[], indoor=False,
             warps=[dict(at=[1, 1], map='in'), dict(at=[2, 1], map='in')])
    rows = r.kit_doors(m, {'in': dict(indoor=True)})
    walls = r.porch_walls(m, rows)
    assert walls == [((1, 1), (-1, 0))]
    assert r.free_faces(m, rows, walls) == []
    assert r.free_faces(m, rows, []) == [dict(tile=[1, 1], side=[-1, 0])]
    # A tileset row added from the decomp's data: Viridian City's 0x2ba is a tree, its 0x2aa is not.
    m['tilesets'] = ['primary/general', 'secondary/viridian_city']
    assert r.is_tree(m, 0x2ba) and not r.is_tree(m, 0x2aa)


if __name__ == '__main__':
    for n, f in list(globals().items()):
        if n.startswith('test_'):
            f()
    print('ok')
