"""BUILDING-BACKS-1221, the geometry of a back (building_backs.py): made-up host, made-up pieces."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import building_backs as B
from test_cut_over_cells import made_building, read_tris

FACE = (6.0, 3.5)      # a south arrow at (6, 3): the face it walks into
SIDE = 'down'


def host_tris(z0=8.0, z1=11.0):
    """A box: two side walls with a window-like hole (a triangle each), a front wall at z1, a rear wall at z0, x 4..9, y 0..4."""
    t = []
    for z in (z0, z1):
        t += [((4, 0, z), (9, 0, z), (9, 4, z)), ((4, 0, z), (9, 4, z), (4, 4, z))]
    for x in (4, 9):
        t += [((x, 0, z0), (x, 0, z1), (x, 4, z1)), ((x, 0, z0), (x, 4, z1), (x, 4, z0))]
    return t


def moved(tris, dz):
    return [tuple((x, y, z - dz) for x, y, z in tri) for tri in tris]


def back_of(host, face=FACE):
    host_path = made_building(host)

    def piece(m):
        return made_building(moved(host, m))
    return host_path, B.make_back(host_path, face, SIDE, piece)


def test_a_way_in_is_short_when_its_host_ends_more_than_half_a_cell_from_the_face():
    host = made_building(host_tris())
    gap, rear, depth = B.host_extent(host, FACE, SIDE)
    assert (round(gap, 3), round(rear, 3), round(depth, 3)) == (4.5, 8.0, 3.0)
    assert B.is_short(gap)
    near = made_building(host_tris(3.6, 6.6))
    gap2 = B.host_extent(near, FACE, SIDE)[0]
    assert round(gap2, 3) == 0.1 and not B.is_short(gap2)
    assert B.make_back(near, FACE, SIDE, lambda m: 1 / 0)[1] == []      # no piece is made: make_piece is never called


def test_the_back_ends_on_the_face_the_arrow_walks_into():
    _, (gap, pieces) = back_of(host_tris())
    zs = [v[2] for _, p in pieces for t in read_tris(p) for v in t]
    assert abs(min(zs) - 3.5) < 0.02 and max(zs) <= 8.0 + 1e-3


def test_no_piece_of_a_back_is_scaled():
    host = host_tris()
    _, (gap, pieces) = back_of(host)
    xs = {round(v[0], 3) for _, p in pieces for t in read_tris(p) for v in t}
    ys = {round(v[1], 3) for _, p in pieces for t in read_tris(p) for v in t}
    assert xs == {4.0, 9.0} and min(ys) == 0.0 and max(ys) == 4.0      # a cut at the plane makes new points on the walls' diagonals, never off the box


def test_no_piece_lies_in_front_of_the_hosts_rear_wall():
    _, (gap, pieces) = back_of(host_tris())
    assert all(v[2] <= 8.0 + 1e-3 for _, p in pieces for t in read_tris(p) for v in t)


def test_a_gap_longer_than_the_host_takes_a_whole_copy_and_a_slice():
    _, (gap, pieces) = back_of(host_tris())
    assert [round(m, 3) for m, _ in pieces] == [4.5, 1.5]
    assert B.moves(2.0, 3.0) == [2.0]
    host2 = host_tris(5.5, 8.5)      # gap 2.0, depth 3.0
    _, (gap2, pieces2) = back_of(host2)
    assert round(gap2, 3) == 2.0 and len(pieces2) == 1


def test_the_arrows_direction_picks_the_axis_and_the_side_that_is_cut():
    assert B.along('down') == (2, 1) and B.along('up') == (2, -1) and B.along('right') == (0, 1) and B.along('left') == (0, -1)
    west = made_building([((20, 0, 5), (20, 0, 7), (20, 4, 7)), ((26, 0, 5), (26, 0, 7), (26, 4, 7))])      # a gate whose walls stand at x 20..26; an arrow east at x 14 walks into the face at x 14.0
    gap, rear, depth = B.host_extent(west, (14.0, 6.0), 'right')
    assert (round(gap, 3), round(rear, 3), round(depth, 3)) == (6.0, 20.0, 6.0)


def test_the_setup_row_lists_every_outdoor_map_with_an_arrow_way_into_a_room():
    import json
    import register_areas
    import world_fit
    import import_letsgo_field as imp
    row = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                                      'a-way-in-behind-a-building-that-stops-short-has-the-buildings-back.json'), encoding='utf-8'))
    try:
        maps = register_areas.world()
    except Exception:      # no data/world.json
        return
    can = set()
    for mid, fm in maps.items():
        if fm.get('indoor'):
            continue
        try:
            entries = world_fit.entries(fm, maps)
        except Exception:
            continue
        if any(e['kind'] != 'cave' and imp.back_opening(fm, e) for e in entries):
            can.add(mid)
    assert can and can <= set(row['areas']), sorted(can - set(row['areas']))
