"""world-seams (D-1016): the map that holds a cell draws its ground. (a) A map's own ground pieces are cut exactly at its edge over every cell its
neighbour (made before it) draws the ground of, and stay where the neighbour has none; (b) SW-15: a ground piece's vertex in the blend band takes the
very offset the height map takes there (blend_at, which blend_edges adds to every sample)."""
from fractions import Fraction
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402
import import_letsgo_field as f  # noqa: E402


def tiles(w, h):
    return [['.'] * w for _ in range(h)]


def pair(holes=None, off=1):
    """Map a (3 wide, 2 high) with b (3 wide, 2 high) below it, b's x starting `off` cells right of a's."""
    fm = {'tiles': tiles(3, 2), 'connections': [{'map': 'b', 'direction': 'down', 'offset': off}]}
    maps = {'b': {'tiles': tiles(3, 2)}}
    made = {'b': {'res': 2, 'width': 3, 'height': 2, **({'holes': holes} if holes is not None else {})}}
    return fm, maps, made


def area(xz):
    (x0, z0), (x1, z1), (x2, z2) = [(Fraction(x), Fraction(z)) for x, z in xz]
    return abs((x1 - x0) * (z2 - z0) - (x2 - x0) * (z1 - z0)) / 2


def pieces(tri, squares):
    out, changed = gf2glb.cut_outside_squares(tri, squares)
    return [[(sum(Fraction(w) * Fraction(c[0]) for w, c in zip(ws, tri)), sum(Fraction(w) * Fraction(c[1]) for w, c in zip(ws, tri))) for ws in poly]
            for poly in out], changed


def test_a_neighbour_that_draws_all_its_ground_gives_one_rectangle_in_this_maps_frame():
    fm, maps, made = pair()
    # b's cells x 0..2, z 0..1 stand at a's x 1..3, z 2..3 (a is 2 high): sides are halves.
    assert f.neighbour_ground_squares(fm, maps, made) == [(0.5, 3.5, 1.5, 3.5)]


def test_a_triangle_across_the_edge_is_cut_exactly_on_the_edge_line():
    fm, maps, made = pair()
    sq = f.neighbour_ground_squares(fm, maps, made)
    tri = [(1.0, 1.0), (3.0, 1.0), (2.0, 3.0)]       # the apex is 1.5 past the edge z = 1.5
    got, changed = pieces(tri, sq)
    assert changed
    assert all(z <= Fraction(3, 2) for poly in got for _, z in poly)
    assert max(z for poly in got for _, z in poly) == Fraction(3, 2)           # the cut is ON the line
    kept = sum(sum(area([poly[0], poly[k], poly[k + 1]]) for k in range(1, len(poly) - 1)) for poly in got)
    assert kept == area(tri) - area(tri) * Fraction(3, 4) ** 2                 # the apex's similar triangle (3/4 of the height) is gone


def test_a_cell_the_neighbour_does_not_cover_is_untouched():
    # b's cell (1, 0) has one sample of its own model's ground ('0'): no square there, the piece over it stays whole.
    holes = ['111011', '111111', '111111', '111111']
    fm, maps, made = pair(holes)
    sq = f.neighbour_ground_squares(fm, maps, made)
    assert (1.5, 2.5, 1.5, 2.5) not in sq and all(not (s[0] <= 2.0 <= s[1] and s[2] <= 2.0 <= s[3]) for s in sq)
    tri = [(1.6, 1.6), (2.4, 1.6), (2.0, 2.4)]       # wholly over b's cell (1, 0), at a's (2, 2)
    got, changed = pieces(tri, sq)
    assert not changed and len(got) == 1


def test_a_neighbour_not_made_before_gives_nothing():
    fm, maps, _ = pair()
    assert f.neighbour_ground_squares(fm, maps, {}) == []


def test_the_cut_covers_each_side_with_its_own_offset_and_joins_touching_cells():
    fm = {'tiles': tiles(4, 3), 'connections': [{'map': 'r', 'direction': 'right', 'offset': 1}, {'map': 'u', 'direction': 'up', 'offset': 0}]}
    maps = {'r': {'tiles': tiles(2, 2)}, 'u': {'tiles': tiles(4, 1)}}
    made = {'r': {'res': 1, 'width': 2, 'height': 2}, 'u': {'res': 1, 'width': 4, 'height': 1}}
    got = f.neighbour_ground_squares(fm, maps, made)
    assert sorted(got) == [(-0.5, 3.5, -1.5, -0.5), (3.5, 5.5, 0.5, 2.5)]


def test_a_piece_vertex_in_the_band_gets_the_offset_the_height_map_gets_there():
    fm, maps, made = pair()
    cells = [(0, 0.5), (2, 1.5)]
    residuals = [(fm['connections'][0], cells)]
    # a is 2 high: its down edge is z = 1.5; the point (1, 0) is d = 1.5 tiles in (rows = 3); along the edge at x = 1: between the two cells' middles (1.0).
    assert f.blend_at(fm, residuals, 1.0, 0.0) == 0.5
    assert f.blend_at(fm, residuals, 1.0, 1.5) == 1.0                       # on the edge: the whole residual
    assert f.blend_at(fm, residuals, 1.0, 2.5) == 1.0                       # past it: the edge's own, continuous across
    assert f.blend_at(fm, residuals, 1.0, -1.5) == 0.0                       # d = 3 = rows: out of the band
    # and the height map takes exactly that, sample for sample
    res = 2
    grid = [[0.0] * 6 for _ in range(4)]
    f.blend_edges(fm, grid, res, residuals)
    for j in range(4):
        for i in range(6):
            assert grid[j][i] == round(f.blend_at(fm, residuals, (i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5), 3)


def test_the_band_moves_a_vertex_only_ground_faces_use():
    """gf2glb.band_positions, the function convert's band hook is: a vertex of ground faces only rises by the band; one a cliff face shares stays."""
    pos = [(0.0, 1.0, 0.0), (1.0, 1.0, 0.0), (0.0, 1.0, 1.0), (1.0, 1.0, 1.0)]
    polys = [{'material': 0, 'faces': [0, 1, 2]}, {'material': 1, 'faces': [1, 2, 3]}]
    got = gf2glb.band_positions(pos, polys, ['grass_a', 'cliff_a'], lambda x, z: 0.5 + x, f.ground_material)
    assert got == [(0.0, 1.5, 0.0), (1.0, 1.0, 0.0), (0.0, 1.0, 1.0), (1.0, 1.0, 1.0)]


def test_only_ground_materials_take_the_band():
    assert f.ground_material('grass_a') and f.ground_material('roadstone_b')
    assert not f.ground_material('cliff_a') and not f.ground_material('tree_x')
