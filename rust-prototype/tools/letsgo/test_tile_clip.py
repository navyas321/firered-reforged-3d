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
    # The exact boxes of the pieces. The triangle's long side (x + z = 100) cuts the east and south strips short, so those are checked by the one
    # range along the map's edge that is exact; the others are whole boxes.
    boxes = []
    for poly in pieces:
        pts = [at(wt) for wt in poly]
        boxes.append(tuple(round(v, 6) for v in (min(p[0] for p in pts), max(p[0] for p in pts), min(p[1] for p in pts), max(p[1] for p in pts))))
    rows = [(-50.0, -0.5), (-0.5, 0.5), (0.5, 1.5), (1.5, 2.5), (2.5, 3.5), (3.5, 150.0)]
    west = {(-50.0, -0.5, z0, z1) for z0, z1 in rows}
    north = {(x0, x1, -50.0, -0.5) for x0, x1 in [(-0.5, 0.5), (0.5, 1.5), (1.5, 2.5), (2.5, 3.5)]}
    assert west <= set(boxes) and north <= set(boxes), 'the west strips (one per row and one beyond each end) and the north strips (one per column)'
    assert (3.5, 150.0, -50.0, -0.5) in boxes and (0.5, 1.5, 0.5, 1.5) in boxes, 'the north-east corner strip and the water cell itself'
    # the east strips (one per row) and the south strips (one per column) end on the triangle's long side, x + z = 100: boxes (3.5, 100 - z0, z0, z1) and (x0, x1, 3.5, 100 - x0)
    east_rows = {(3.5, round(100.0 - z0, 6), z0, z1) for z0, z1 in rows[1:5]}
    south_cols = {(x0, x1, 3.5, round(100.0 - x0, 6)) for x0, x1 in [(-0.5, 0.5), (0.5, 1.5), (1.5, 2.5), (2.5, 3.5)]}
    assert east_rows <= set(boxes) and south_cols <= set(boxes), 'the east strips (one per row) and the south strips (one per column), outer ends on the long side'
    assert (3.5, 96.5, 3.5, 96.5) in boxes, 'the south-east corner piece, the triangle left beyond both'
    assert len(boxes) == len(set(boxes)) == 21 == len(west | north | east_rows | south_cols) + 3, '21 pieces in all, each one named above'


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
    # SF-9e: a sea that went down with its model leaves the model's own water to it (sea_cells); the cells are FireRed's water, its bridges and its wet cells
    assert 'cut = water_cut(tx, tz, sea_cells(set(W_cells) | set(under_bridge) | wet_land_cells(fm), model_wet, down), (w, h))' in src and 'if mid in HARBOUR_MAPS else None' not in src


def test_waterfall_and_shallow_water_cells_keep_their_sea():
    import import_letsgo_field as imp
    maps = register_areas.world()
    n = 0
    for mid, fm in maps.items():
        cells = imp.wet_land_cells(fm)
        assert all(fm['behaviors'][z * len(fm['tiles'][0]) + x] in area_rules.WET_BEHAVIOURS for x, z in cells)
        n += len(cells)
    assert n > 0, 'the game has waterfall or shallow water cells'


def test_a_cut_face_gets_vertices_between_its_corners_and_an_uncut_face_is_left_alone():
    near = lambda a, b: all(abs(x - y) < 1e-9 for x, y in zip(a, b))
    pos = [(0.0, 0.0, 0.0), (4.0, 0.0, 0.0), (0.0, 0.0, 4.0)]
    nrm = [(0.0, 1.0, 0.0)] * 3
    colr = [0.0, 1.0, 0.5]
    uv_ext = {3: [], 4: []}
    src_cols = {1: None, 3: [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)], 4: None, 7: [(0, 0, 0, 255), (255, 0, 0, 255), (0, 255, 0, 255)]}
    col_ext = []
    mix = lambda ids, w: gf2glb.mix_vertex(ids, w, pos, nrm, colr, uv_ext, col_ext, src_cols, 3)
    # the face cut by the line x = 2: its left part is the quad corner A, the cut on AB, the cut on BC, corner C; a corner is the face's own
    # vertex (mix_vertex returns its id), the two cuts are new vertices 3 and 4
    left = [(1.0, 0.0, 0.0), (0.5, 0.5, 0.0), (0.0, 0.5, 0.5), (0.0, 0.0, 1.0)]
    tris = gf2glb.cut_face_triangles([left], (0, 1, 2), mix)
    assert tris == [(0, 3, 4), (0, 4, 2)], 'a quad is two triangles fanned from its first vertex'
    assert len(pos) == 5 and [near(pos[i], e) for i, e in ((3, (2, 0, 0)), (4, (2, 0, 2)))] == [True] * 2
    assert all(near(n, (0.0, 1.0, 0.0)) for n in nrm[3:]), 'unit normals'
    assert near([colr[i] for i in (3, 4)], [0.5, 0.75])
    for k in (3, 4):   # picture coordinates 4 have no table of their own: the first's are used
        assert [near(uv, e) for uv, e in zip(uv_ext[k], ((0.5, 0), (0.5, 0.5)))] == [True] * 2, k
    assert [near(c, e) for c, e in zip(col_ext, ((0.5, 0, 0, 1), (0.5, 0.5, 0, 1)))] == [True] * 2
    # an uncut face (nothing to replace it) makes no vertex and is left as it is
    before = (len(pos), len(nrm), len(colr), len(uv_ext[3]), len(col_ext))
    assert gf2glb.cut_face_triangles(None, (0, 1, 2), mix) is None
    assert (len(pos), len(nrm), len(colr), len(uv_ext[3]), len(col_ext)) == before
    # a face with no picture table or vertex colours: the slot holds None (never a made-up zero) and the colour is white (mix_vertex's own rule)
    pos2, nrm2, colr2, uv2, col2 = list(pos[:3]), list(nrm[:3]), list(colr[:3]), {3: [], 4: []}, []
    gf2glb.cut_face_triangles([left], (0, 1, 2), lambda ids, w: gf2glb.mix_vertex(ids, w, pos2, nrm2, colr2, uv2, col2, {1: None, 3: None, 4: None, 7: None}, 3))
    assert uv2[3] == [None] * 2 and col2 == [(1.0, 1.0, 1.0, 1.0)] * 2


if __name__ == '__main__':
    failed = 0
    for name, fn in sorted(globals().items()):
        if name.startswith('test_') and callable(fn):
            try:
                fn()
                print('ok  ', name)
            except Exception as e:  # noqa: BLE001
                failed += 1
                import traceback
                traceback.print_exc()
                print('FAIL', name, e)
    sys.exit(1 if failed else 0)
