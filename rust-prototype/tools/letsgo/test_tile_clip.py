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


def test_the_sea_over_vermilion_covers_only_its_water_cells_and_none_of_row_14():
    fm = register_areas.world()['vermilion']
    water = area_rules.cells_of(fm, 'W')
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    # Two triangles that cover the whole map, as a big sea face does (the model's sea is a few big triangles).
    lo, hi = -1.0, max(w, h) + 1.0
    total = 0.0
    seen = set()
    for corners in ([(lo, lo), (hi, lo), (lo, hi)], [(hi, hi), (hi, lo), (lo, hi)]):
        for polygon in tile_clip.clip_to_cells(corners, water) or []:
            pts = [at(corners, wt) for wt in polygon]
            total += area(pts)
            cx, cz = sum(p[0] for p in pts) / len(pts), sum(p[1] for p in pts) / len(pts)
            cell = area_rules.cell_of(cx, cz)
            seen.add(cell)
            assert cell in water, ('a piece of the sea lies on a cell that is not water', cell, fm['tiles'][cell[1]][cell[0]])
    in_map = {c for c in water if 0 <= c[0] < w and 0 <= c[1] < h}
    assert seen == in_map and abs(total - len(in_map)) < 1e-6, (total, len(in_map))
    # #the row's cells: row 14 x 11..15 is land between the water rows 12-13 and the houses
    assert all(fm['tiles'][14][x] == '.' for x in range(11, 16)) and all(fm['tiles'][13][x] == 'W' for x in range(11, 16))
    assert not any(c[1] == 14 and 11 <= c[0] <= 15 for c in seen)


def test_a_face_with_no_area_is_whole_on_the_cells_else_dropped():
    flat = [(0.0, 0.0), (0.3, 0.0), (0.1, 0.0)]
    assert tile_clip.clip_to_cells(flat, {(0, 0)}) is None
    assert tile_clip.clip_to_cells(flat, {(5, 5)}) == []


def test_the_cut_is_a_hook_of_convert_and_of_the_harbour_sea_only():
    assert 'cut' in inspect.signature(gf2glb.convert).parameters
    import import_letsgo_field as imp
    cut = imp.water_cut(0.0, 0.0, {(0, 0)})
    assert cut('grass01', [(0.0, 0.0), (100.0, 0.0), (0.0, 100.0)]) is None, 'only water is cut'
    assert scenery_kinds.kind('sea_com') == 'water'
    pieces = cut('sea_com', [(-500.0, -500.0), (1500.0, -500.0), (-500.0, 1500.0)])
    assert pieces and len(pieces) == 1
    src = inspect.getsource(imp)
    assert 'cut = water_cut(tx, tz, set(W_cells) | set(under_bridge)) if mid in HARBOUR_MAPS else None' in src
