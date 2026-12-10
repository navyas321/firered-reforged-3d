"""vermilion-canal-over-land-row14: the sea of a harbour map lies only on FireRed's water cells, tested over Vermilion's own cells
(world.json: the game's made data, no Let's Go files needed)."""
import inspect
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import area_rules  # noqa: E402
import gf2glb  # noqa: E402
import register_areas  # noqa: E402
import scenery_kinds  # noqa: E402
import tile_clip  # noqa: E402


def area(poly):
    s = 0.0
    for i in range(len(poly)):
        p, q = poly[i], poly[(i + 1) % len(poly)]
        s += p[0] * q[1] - q[0] * p[1]
    return abs(s) / 2


def at(corners, w):
    return (sum(w[k] * corners[k][0] for k in range(3)), sum(w[k] * corners[k][1] for k in range(3)))


def test_a_triangle_wholly_on_the_cells_is_left_whole():
    cells = {(0, 0), (1, 0), (0, 1), (1, 1)}
    assert tile_clip.clip_to_cells([(-0.4, -0.4), (1.4, -0.4), (-0.4, 1.4)], cells) is None


def test_a_triangle_reaching_over_other_cells_is_cut_at_their_edges():
    cells = {(0, 0)}
    corners = [(-2.0, -2.0), (3.0, -2.0), (-2.0, 3.0)]
    pieces = tile_clip.clip_to_cells(corners, cells)
    assert len(pieces) == 1
    pts = [at(corners, w) for w in pieces[0]]
    assert all(-0.5 - 1e-9 <= x <= 0.5 + 1e-9 and -0.5 - 1e-9 <= z <= 0.5 + 1e-9 for x, z in pts), pts
    assert abs(area(pts) - 1.0) < 1e-9, 'the cell is wholly inside the triangle: the piece is the whole cell'
    assert tile_clip.clip_to_cells(corners, {(9, 9)}) == []


def test_the_sea_over_vermilion_covers_only_its_water_cells_inside_the_map_and_none_of_row_14():
    fm = register_areas.world()['vermilion']
    water = area_rules.cells_of(fm, 'W')
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    # Two triangles that cover the map and a margin beyond it, as a big sea face does (the model's sea is a few big triangles).
    lo, hi = -20.0, max(w, h) + 20.0
    inside = 0.0
    beyond = 0.0
    seen = set()
    for corners in ([(lo, lo), (hi, lo), (lo, hi)], [(hi, hi), (hi, lo), (lo, hi)]):
        for polygon in tile_clip.clip_to_cells(corners, water, (w, h)) or []:
            pts = [at(corners, wt) for wt in polygon]
            cx, cz = sum(p[0] for p in pts) / len(pts), sum(p[1] for p in pts) / len(pts)
            cell = area_rules.cell_of(cx, cz)
            if 0 <= cell[0] < w and 0 <= cell[1] < h:
                inside += area(pts)
                seen.add(cell)
                assert cell in water, ('a piece of the sea lies on a cell inside the map that is not water', cell, fm['tiles'][cell[1]][cell[0]])
            else:
                beyond += area(pts)
    assert seen == water and abs(inside - len(water)) < 1e-6, (inside, len(water))
    # beyond the map the open sea stays whole: the margin around the map, as four pieces
    assert abs(beyond - ((hi - lo) ** 2 - w * h)) < 1e-6, beyond
    # the row's cells: row 14 x 11..15 is land between the water rows 12-13 and the houses
    assert all(fm['tiles'][14][x] == '.' for x in range(11, 16)) and all(fm['tiles'][13][x] == 'W' for x in range(11, 16))
    assert not any(c[1] == 14 and 11 <= c[0] <= 15 for c in seen)


def test_what_lies_beyond_the_map_is_strips_that_end_on_the_cells_lines_not_one_piece_per_cell():
    corners = [(-50.0, -50.0), (150.0, -50.0), (-50.0, 150.0)]
    pieces = tile_clip.clip_to_cells(corners, {(1, 1)}, (4, 4))
    # the one water cell, west and east of the map one strip per row and one each beyond its first and last rows (2 x 6), north and south one per column (2 x 4)
    assert pieces is not None and len(pieces) == 1 + 2 * 6 + 2 * 4, len(pieces)
    at = lambda wt: (sum(w * c[0] for w, c in zip(wt, corners)), sum(w * c[1] for w, c in zip(wt, corners)))
    # no strip beyond the map has a corner on a cell line along the map's edge that is not also a corner of the strip beside it: every strip
    # spans exactly one cell's width or height along the edge (or is a corner strip)
    for poly in pieces[1:]:
        xs = [at(wt)[0] for wt in poly]
        zs = [at(wt)[1] for wt in poly]
        along_edge = (max(xs) - min(xs) <= 1 + 1e-9) or (max(zs) - min(zs) <= 1 + 1e-9) or min(xs) < -0.5 - 1e-9 and min(zs) < -0.5 - 1e-9 or max(xs) > 3.5 + 1e-9 and max(zs) > 3.5 + 1e-9 or max(xs) > 3.5 + 1e-9 and min(zs) < -0.5 - 1e-9 or min(xs) < -0.5 - 1e-9 and max(zs) > 3.5 + 1e-9
        assert along_edge, (xs, zs)


def test_a_face_with_no_area_is_whole_on_the_cells_else_dropped():
    flat = [(0.0, 0.0), (0.3, 0.0), (0.1, 0.0)]
    assert tile_clip.clip_to_cells(flat, {(0, 0)}) is None
    assert tile_clip.clip_to_cells(flat, {(5, 5)}) == []


def test_the_cut_is_a_hook_of_convert_and_of_the_sea_kept_by_triangle_on_every_map():
    assert 'cut' in inspect.signature(gf2glb.convert).parameters
    import import_letsgo_field as imp
    cut = imp.water_cut(0.0, 0.0, {(0, 0)}, (5, 5))
    assert cut('grass01', [(0.0, 0.0), (100.0, 0.0), (0.0, 100.0)]) is None, 'only water is cut'
    assert scenery_kinds.kind('sea_com') == 'water'
    pieces = cut('sea_com', [(-500.0, -500.0), (1500.0, -500.0), (-500.0, 1500.0)])
    assert pieces and len(pieces) == 1 + 2 * (2 + 5) + 2 * 5, 'the water cell and the strips beyond the map (a 5 x 5 map)'
    src = inspect.getsource(imp)
    assert 'cut = water_cut(tx, tz, set(W_cells) | set(under_bridge) | wet_land_cells(fm), (w, h))' in src and 'if mid in HARBOUR_MAPS else None' not in src


def test_waterfall_and_shallow_water_cells_keep_their_sea():
    import import_letsgo_field as imp
    maps = register_areas.world()
    n = 0
    for mid, fm in maps.items():
        cells = imp.wet_land_cells(fm)
        assert all(fm['behaviors'][z * len(fm['tiles'][0]) + x] in area_rules.WET_BEHAVIOURS for x, z in cells)
        n += len(cells)
    assert n > 0, 'the game has waterfall or shallow water cells'
