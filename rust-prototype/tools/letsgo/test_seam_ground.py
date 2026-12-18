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


def test_a_neighbour_made_after_gives_every_cell_it_draws_without_its_file():
    """BUG-7fe14cbb: b comes after a in the table (`later`): it has no height file when a is made, but it draws ground on every cell of its
    own that is not water (its model's or the game's), so a's ground is cut at a's edge over each such cell, as b's is cut at b's edge."""
    fm, maps, _ = pair()
    assert f.neighbour_ground_squares(fm, maps, {}, later={'b'}) == [(0.5, 3.5, 1.5, 3.5)]
    tri = [(1.0, 1.0), (3.0, 1.0), (2.0, 3.0)]       # a's piece runs 1.5 past a's edge z = 1.5, over b
    got, changed = pieces(tri, f.neighbour_ground_squares(fm, maps, {}, later={'b'}))
    assert changed and max(z for poly in got for _, z in poly) == Fraction(3, 2)


def test_a_later_neighbours_water_cell_gives_no_square():
    fm, maps, _ = pair()
    maps['b']['tiles'][0][1] = 'W'                    # b's cell (1, 0), at a's (2, 2): water, whose ground b may not lay
    sq = f.neighbour_ground_squares(fm, maps, {}, later={'b'})
    assert all(not (s[0] <= 2.0 <= s[1] and s[2] <= 2.0 <= s[3]) for s in sq)
    assert sorted(sq) == [(0.5, 1.5, 1.5, 2.5), (0.5, 3.5, 2.5, 3.5), (2.5, 3.5, 1.5, 2.5)]


def test_a_later_neighbours_file_is_never_read():
    """R1: a later map's height file on disk (a stale one of an earlier run) changes nothing: a lone run equals the whole run."""
    fm, maps, made = pair(['000000'] * 4)            # every sample its own model's: as a made-before neighbour, it would give nothing
    assert f.neighbour_ground_squares(fm, maps, made) == []
    assert f.neighbour_ground_squares(fm, maps, made, later={'b'}) == f.neighbour_ground_squares(fm, maps, {}, later={'b'}) == [(0.5, 3.5, 1.5, 3.5)]


def test_the_named_seams_are_cut_on_the_earlier_maps_side():
    """The three seams of the record, on the real world: each earlier map's edge is cut over its later neighbour's dry cells."""
    from test_field_cascade import real_world_or_skip
    real_world_or_skip()
    maps = f.world()
    for a, b in (('lavender', 'route12'), ('cerulean', 'route24'), ('route7', 'saffron_connection')):
        later = f.later_in_table(a)
        assert b in later, (a, b)
        before = f.neighbour_ground_squares(maps[a], maps, {})
        assert before == [], (a, before)               # the rule this replaces: no square without the neighbour's file
        c = next(c for c in maps[a]['connections'] if c['map'] == b)
        tiles = maps[b]['tiles']
        wa, ha, wb, hb, o = len(maps[a]['tiles'][0]), len(maps[a]['tiles']), len(tiles[0]), len(tiles), c['offset']
        at = {'down': lambda x, z: (x + o, ha + z), 'up': lambda x, z: (x + o, z - hb), 'left': lambda x, z: (x - wb, z + o),
              'right': lambda x, z: (wa + x, z + o)}[c['direction']]
        sq = f.neighbour_ground_squares(maps[a], maps, {}, later=later)
        inside = lambda x, z: any(s[0] < x < s[1] and s[2] < z < s[3] for s in sq)
        for zb in range(hb):
            for xb in range(wb):
                assert inside(*at(xb, zb)) == (tiles[zb][xb] != 'W'), (a, b, xb, zb, tiles[zb][xb])


def test_a_dry_sample_nothing_of_the_map_draws_is_the_games_ground():
    """BUG-7fe14cbb: the cut above rests on the later map drawing every dry cell of its own. A sample the map's files draw nothing over (no
    land, water or standing piece) that is no hole was drawn by no one (or by a neighbour's piece running on over it): it becomes a hole, the
    game's ground. A water cell is left to the water rules; a sample with something drawn, or already a hole, is not listed."""
    fm = {'tiles': [['.', '.'], ['W', 'X']]}
    res = 2
    holes = [[False] * 4 for _ in range(4)]
    holes[3][3] = True                                         # cell (1, 1), last sample: already the game's
    layers = {(0, 0): [(0.0, 'land', 'grass_a')], (0, 1): [(0.0, 'water', 'sea_com')], (1, 0): [(0.5, 'standing', 'tree_a')],
              (2, 2): [(0.0, 'land', 'cliff_a')]}
    got = f.bare_samples(fm, layers, holes, res)
    assert got == [(0, 2), (0, 3), (1, 1), (1, 2), (1, 3), (2, 3), (3, 2)]       # cell (0, 1) is water: none of its samples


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
    ramp = lambda d: 1 - max(d - f.BLEND_INSET, 0.0) / (3 - f.BLEND_INSET)     # the fall-off starts where the first sample row stands
    assert abs(f.blend_at(fm, residuals, 1.0, 0.0) - ramp(1.5)) < 1e-9
    assert f.blend_at(fm, residuals, 1.0, 1.5 - f.BLEND_INSET) == 1.0       # the first sample row inside the edge: the whole residual (the step at a seam of a large residual)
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


def test_a_rock_face_over_a_neighbours_cell_is_cut_like_the_ground():
    """BUG-3ef82d8b: Saffron Connection's own cliffs stood on 118 of Route 8's cells (75 walkable) because only ground and paving were cut at the seam.
    Outdoors a rock face is cut like the ground; a cave keeps its own rule; a tree is never cut."""
    assert f.seam_cut_material('cliff04_com_soil09_com') and f.seam_cut_material('cliff03_com_grass01_com')
    assert f.seam_cut_material('grass01_com_soil01_com')
    assert not f.seam_cut_material('tree002_newsha')
    assert not f.seam_cut_material('cliff04_com_soil09_com', cave=True)
