"""paving-holes-laid (design GROUND-HOLES-1221 section 2, second step): paving or stone over a hole that stays is cut at the laid samples' lines and laid on the
walked height instead of dropped. A hole is laid whole or not at all: paving and stone only, one layer, within 0.5 of the walked height, never in `never`.
A vertex strictly inside the laid ground takes the walked height; on the outline it keeps its own, so no slit opens between a laid hole and the ground beside
it or between two laid holes."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402
import hole_lay  # noqa: E402
from test_stood_on_ground import PAVING, GRASS, RES, ROOT, model  # noqa: E402

W, H = 8, 4


def mark_of(cells):
    return [[(i, j) in cells for i in range(W)] for j in range(H)]


def flat_grid(v=0.0):
    return [[v] * W for _ in range(H)]


def info_of(lo, hi=None, pav=True):
    return [[(lo, lo if hi is None else hi, pav)] * W for _ in range(H)]


def laid_cells(mark, info, grid=None, never=()):
    out = hole_lay.lay_holes(mark, info, grid or flat_grid(), set(never))
    return {(i, j) for j, row in enumerate(out) for i, on in enumerate(row) if on}


def test_paving_in_one_layer_within_half_a_level_is_laid_whole():
    cells = {(2, 1), (3, 1), (2, 2), (3, 2)}
    assert laid_cells(mark_of(cells), info_of(0.3)) == cells


def test_lawn_two_layers_far_off_and_never_are_not_laid():
    cells = {(2, 1), (3, 1)}
    assert laid_cells(mark_of(cells), info_of(0.1, pav=False)) == set()
    assert laid_cells(mark_of(cells), info_of(0.0, 0.3)) == set()          # two layers
    assert laid_cells(mark_of(cells), info_of(0.6)) == set()               # more than REACH off
    assert laid_cells(mark_of(cells), info_of(0.1), never={(3, 1)}) == set()
    off = info_of(0.1)
    off[1][3] = None
    assert laid_cells(mark_of(cells), off) == set()                        # no model ground under a sample


def test_one_bad_sample_keeps_the_whole_hole_and_the_mark_is_not_changed():
    cells = {(2, 1), (3, 1), (2, 2)}
    info = info_of(0.1)
    info[2][2] = (0.1, 0.1, False)
    mark = mark_of(cells)
    before = [r[:] for r in mark]
    assert laid_cells(mark, info) == set()
    assert mark == before


def test_inside_is_the_laid_ground_less_its_outline():
    laid = [[(2 <= i <= 3 and 1 <= j <= 2) for i in range(W)] for j in range(H)]
    node = lambda i, j: (i / RES - 0.5, j / RES - 0.5)
    assert hole_lay.inside(laid, RES, *node(3, 2))            # the node every one of the four laid samples meets at
    assert not hole_lay.inside(laid, RES, *node(2, 2))        # on the outline
    assert not hole_lay.inside(laid, RES, *node(4, 2))
    assert hole_lay.inside(laid, RES, 3 / RES - 0.5, 1.5 / RES - 0.5 + 0.25 / 2)        # on the edge two laid samples share
    assert not hole_lay.inside(laid, RES, 0.0, 0.0)


def area(piece, xz):
    pts = [(sum(w * c[0] for w, c in zip(ws, xz)), sum(w * c[1] for w, c in zip(ws, xz))) for ws in piece]
    return abs(sum(pts[k][0] * pts[(k + 1) % len(pts)][1] - pts[(k + 1) % len(pts)][0] * pts[k][1] for k in range(len(pts)))) / 2


def test_split_by_squares_keeps_every_piece():
    tri = [(0.0, 0.0), (2.0, 0.0), (0.0, 2.0)]
    inside, outside = gf2glb.split_by_squares(tri, [(0.5, 1.0, 0.25, 0.75)])
    assert abs(sum(area(p, tri) for p in inside) - 0.25) < 1e-9
    assert abs(sum(area(p, tri) for p in inside + outside) - 2.0) < 1e-9
    assert gf2glb.split_by_squares(tri, [(5.0, 6.0, 5.0, 6.0)]) == ([], [[(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)]])


def made_lay(laid, walked):
    return dict(squares=hole_lay.lay_squares(laid, RES, ROOT), ground=hole_lay.paving_kind, up=0.5,
                y=lambda x, z: walked if hole_lay.inside(laid, RES, x, z) else None)


def lay_one(quad_names, laid, walked, tri_xz=((-0.5, -0.5), (1.5, -0.5), (-0.5, 1.5)), y0=0.2):
    """One paving triangle at height y0 over the made-up laid ground: returns (the vertex positions after, the new triangles)."""
    pos = [(x, y0, z) for x, z in tri_xz]
    nrm = [(0.0, 1.0, 0.0)] * 3
    colr = [0.0] * 3
    polys = [dict(material=0, faces=[0, 1, 2])]
    uv, col = {}, []
    opened = gf2glb.lay_ground_faces(polys, quad_names, pos, nrm, colr, uv, col, {7: None, 3: None}, 3, made_lay(laid, walked), lambda pi, t, tri: False)
    return pos, opened


def test_laid_paving_vertices_inside_take_the_walked_height_the_outline_keeps_its_own():
    laid = [[(2 <= i <= 3 and 1 <= j <= 2) for i in range(W)] for j in range(H)]
    pos, opened = lay_one([PAVING], laid, walked=0.05)
    assert (0, 0) in opened
    inside = [p for p in pos[3:] if hole_lay.inside(laid, RES, p[0], p[2])]
    assert inside and all(abs(p[1] - 0.05) < 1e-9 for p in inside)
    on_outline = [p for p in pos[3:] if not hole_lay.inside(laid, RES, p[0], p[2])]
    assert on_outline and all(abs(p[1] - 0.2) < 1e-6 for p in on_outline)
    assert all(abs(p[1] - 0.2) < 1e-9 for p in pos[:3])      # the original corners lie outside


def test_a_lawn_face_is_never_laid():
    laid = [[(2 <= i <= 3 and 1 <= j <= 2) for i in range(W)] for j in range(H)]
    pos, opened = lay_one([GRASS], laid, walked=0.05)
    assert opened == {} and len(pos) == 3


def test_two_laid_holes_sharing_a_vertex_leave_no_slit():
    # two holes that touch at one outline vertex: the vertex is on the outline of both, so both keep the face's own height there: pieces of each meet at it
    laid = [[((i, j) in {(2, 1), (3, 2)}) for i in range(W)] for j in range(H)]
    pos, opened = lay_one([PAVING], laid, walked=0.05)
    shared = (3 / RES - 0.5, 2 / RES - 0.5)
    assert not hole_lay.inside(laid, RES, *shared)
    at = {round(p[1], 9) for p in pos if abs(p[0] - shared[0]) < 1e-9 and abs(p[2] - shared[1]) < 1e-9}
    assert at == {0.2}, 'every piece corner at the shared vertex keeps the one height'


def test_the_importer_lays_after_the_uncut_rule_and_before_the_ledge_runs_and_gives_the_convert_its_lay():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    a = src.index('cut_mark = uncut_near_holes(md, fm')
    b = src.index("cut_mark, lay_p = lay_paving_holes(md, fm")
    c = src.index('ground_cut.close_ledge_runs(cut_mark')
    assert a < b < c
    assert "lay=md.get('lay')" in src


def test_the_setup_row_names_seven_table_maps_with_no_cave_row():
    import json
    import import_letsgo_field as ilf
    row = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                       'paving-over-a-staying-hole-is-laid-on-the-walked-height.json')
    j = json.load(open(row, encoding='utf-8'))
    assert j['at'] == '1.3.1' and len(j['areas']) == 7 and j['areas'] == sorted(j['areas'])
    rows = ilf.plan()
    for m in j['areas']:
        assert m in ilf.MAPS and m in rows and not any(r['cave'] for r in rows[m]), m


LAWN = 'grass01_com_soil01_com|grass01_com'


def test_lawn_and_soil_are_a_lawn_kind_paving_is_not_and_the_lay_of_either_reads_its_own_kind():
    # lawn-holes-laid: Cerulean's terrace hole wore a stair of one dirt weight a sample; its lawn is laid on the walked height like paving
    assert hole_lay.lawn_kind(LAWN) and hole_lay.lawn_kind('grass01_com_soil01_com|soil01_com_soil') and not hole_lay.lawn_kind(PAVING)
    assert hole_lay.paving_kind(PAVING) and not hole_lay.paving_kind(LAWN)
    assert hole_lay.either_kind(LAWN) and hole_lay.either_kind(PAVING)
    from test_stood_on_ground import model
    m = model([(LAWN, -0.5, 0.5, 0.3, 0.3, True)])
    paved = hole_lay.layers(m, ROOT, 1, 1, RES)
    lawn = hole_lay.layers(m, ROOT, 1, 1, RES, kind=hole_lay.lawn_kind)
    assert all(v is not None and v[2] is False for row in paved for v in row if v), 'under the default kind a lawn sample is not paving: nothing lays it'
    assert all(v is not None and v[2] is True for row in lawn for v in row if v), 'under the lawn kind the same samples are laid'


def test_a_lawn_hole_in_one_layer_within_half_a_level_is_laid_whole_by_the_lawn_info():
    cells = {(2, 1), (3, 1), (2, 2), (3, 2)}
    assert laid_cells(mark_of(cells), info_of(0.3, pav=True)) == cells


def test_the_two_lays_merge_into_one_that_takes_a_face_of_either_kind_at_the_walked_height():
    laid_a = [[(2 <= i <= 3 and 1 <= j <= 2) for i in range(W)] for j in range(H)]
    laid_b = [[(5 <= i <= 6 and 1 <= j <= 2) for i in range(W)] for j in range(H)]
    a = dict(squares=hole_lay.lay_squares(laid_a, RES, ROOT), ground=hole_lay.paving_kind, up=0.5, y=lambda x, z: 0.05 if hole_lay.inside(laid_a, RES, x, z) else None)
    b = dict(squares=hole_lay.lay_squares(laid_b, RES, ROOT), ground=hole_lay.lawn_kind, up=0.5, y=lambda x, z: 0.07 if hole_lay.inside(laid_b, RES, x, z) else None)
    assert hole_lay.merge_lays(None, None) is None and hole_lay.merge_lays(a, None) is a
    both = hole_lay.merge_lays(a, b)
    assert both['ground'](PAVING) and both['ground'](LAWN) and not both['ground']('wall01_com')
    assert len(both['squares']) == len(a['squares']) + len(b['squares'])
    pos, opened = lay_one([LAWN], laid_b, walked=0.07)
    assert opened == {}, 'the paving lay alone leaves a lawn face as it is'
    assert both['ground'](LAWN)


def test_the_importer_lays_lawn_after_paving_and_merges_both_into_the_convert_lay():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    a = src.index("cut_mark, lay_p = lay_paving_holes(md, fm")
    b = src.index("cut_mark, lay_l = lay_paving_holes(md, fm")
    r = src.index("cut_mark, lay_r = lay_paving_holes(md, fm")
    c = src.index("md['lay'] = hole_lay.merge_lays(lay_p, lay_l, lay_r)")
    d = src.index('ground_cut.close_ledge_runs(cut_mark')
    assert a < b < r < c < d


# route14-entrance-again: a hole that holds a cell the rules cannot lay (a ledge, a walk hole, a lipped slab) is laid cell by cell: the cells that pass are laid, the others stay
# the game's sheet, and a vertex between a laid cell and that sheet takes the walked height so the two meet flush.
def cells_of(laid, res=RES):
    return {(i // res, j // res) for j, row in enumerate(laid) for i, on in enumerate(row) if on}


def test_a_hole_with_one_cell_the_rules_cannot_lay_is_laid_cell_by_cell():
    wide, high = 12, 8
    cells = {(i, j) for i in range(4, 12) for j in range(0, 8)}                     # cells (1,0) (2,0) (1,1) (2,1) of RES 4 ... all one hole
    mark = [[(i, j) in cells for i in range(wide)] for j in range(high)]
    info = [[(0.1, 0.1, True)] * wide for _ in range(high)]
    info[0][8] = (0.1, 0.1, False)                                                  # one sample of cell (2, 0) has lawn under it
    grid = [[0.0] * wide for _ in range(high)]
    whole = hole_lay.lay_holes(mark, info, grid, set())
    assert not any(map(any, whole)), 'without a resolution the hole is whole or nothing, as before'
    laid = hole_lay.lay_holes(mark, info, grid, set(), res=RES)
    assert cells_of(laid) == {(1, 0), (1, 1), (2, 1)}, 'every cell that passes is laid, the one that does not is not'
    never = hole_lay.lay_holes(mark, [[(0.1, 0.1, True)] * wide for _ in range(high)], grid, {(9, 5)}, res=RES)
    assert cells_of(never) == {(1, 0), (2, 0), (1, 1)}, 'a ledge or walk-hole sample keeps its own cell out and no other'
    far = hole_lay.lay_holes(mark, [[(0.7, 0.7, True)] * wide for _ in range(high)], grid, set(), res=RES)
    assert not any(map(any, far)), 'more than REACH off: no cell is laid'


def test_a_vertex_between_a_laid_cell_and_a_hole_that_stays_takes_the_walked_height_and_one_beside_real_ground_does_not():
    laid = [[(2 <= i <= 3 and 1 <= j <= 2) for i in range(W)] for j in range(H)]
    stays = [[(4 <= i <= 5 and 1 <= j <= 2) for i in range(W)] for j in range(H)]
    node = lambda i, j: (i / RES - 0.5, j / RES - 0.5)
    assert not hole_lay.inside(laid, RES, *node(4, 2)), 'no hole given: the outline keeps its own height'
    assert hole_lay.inside(laid, RES, *node(4, 2), hole=stays), 'on the edge it shares with a sample of a hole that stays: the walked height'
    assert not hole_lay.inside(laid, RES, *node(4, 3), hole=stays), 'a corner that also touches real ground keeps its own height'
    assert not hole_lay.inside(stays, RES, *node(4, 2), hole=stays), 'no laid sample at the vertex: nothing to ease'


def test_the_importer_lays_by_cell_and_eases_the_edge_against_the_hole_that_stays():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    a = src.index('def lay_paving_holes')
    body = src[a:src.index('def stairs_cells')]
    # route14-entrance-again: the call also hands on the height without the seams (`still`).
    assert 'lay_holes(cut_mark, info, grid, hole_never(md, fm, w, h, res, cut_mark, walk_holes), res=res, still=still, under=under)' in body
    assert 'hole_lay.inside(laid, res, x * s + tx, z * s + tz, hole=staying)' in body


def test_the_importers_step_lays_the_good_cell_and_leaves_the_failing_and_the_lip_cell_on_a_made_up_map():
    # to the end of the step, as the importer runs it: the paving lay, the lawn lay, the merge, the faces laid. Cell 0 is paving a tenth over the walked height, cell 1 has a lip
    # (a second layer a quarter up), cell 2 stands more than a level off.
    import import_letsgo_field as ilf
    from test_stood_on_ground import model
    m = model([(PAVING, -0.5, 0.5, 0.1, 0.1, True), (PAVING, 0.5, 1.5, 0.1, 0.1, True), (PAVING, 0.5, 1.5, 0.25, 0.25, True), (PAVING, 1.5, 2.5, 0.8, 0.8, True)])
    md = dict(rec=dict(m=m), root=ROOT)
    fm = dict(tiles=['...'])
    grid = [[0.0] * 12 for _ in range(4)]
    mark = [[True] * 12 for _ in range(4)]
    mark_1, lay_p = ilf.lay_paving_holes(md, fm, 3, 1, RES, grid, 0.0, mark, set(), lambda *_: None, 'm')
    mark_2, lay_l = ilf.lay_paving_holes(md, fm, 3, 1, RES, grid, 0.0, mark_1, set(), lambda *_: None, 'm', kind=hole_lay.lawn_kind, what='lawn or soil ground')
    stays = {(i // RES, j // RES) for j, row in enumerate(mark_2) for i, on in enumerate(row) if on}
    assert stays == {(1, 0), (2, 0)}, 'the game keeps its sheet on the lip cell and on the far one, and only there'
    lay = hole_lay.merge_lays(lay_p, lay_l)
    pos = [(-0.5, 0.1, -0.5), (0.5, 0.1, -0.5), (-0.5, 0.1, 0.5)]
    nrm, colr, uv, col = [(0.0, 1.0, 0.0)] * 3, [0.0] * 3, {}, []
    opened = gf2glb.lay_ground_faces([dict(material=0, faces=[0, 1, 2])], [PAVING], pos, nrm, colr, uv, col, {7: None, 3: None}, 3, lay, lambda pi, t, tri: False)
    assert opened, 'the good cell\'s face is laid'
    assert any(abs(p[1]) < 1e-9 for p in pos[3:]), 'on the walked height inside the laid ground'
    assert all(p[0] <= 0.5 + 1e-9 for p in pos[3:])


def test_the_cell_by_cell_row_names_only_table_maps_that_are_not_caves_and_includes_route_14():
    import json
    import import_letsgo_field as ilf
    row = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                       'a-hole-with-a-cell-the-rules-cannot-lay-is-laid-cell-by-cell.json')
    j = json.load(open(row, encoding='utf-8'))
    assert j['at'] == '1.3.2' and 'route14' in j['areas'] and j['areas'] == sorted(j['areas'])
    rows = ilf.plan()
    for m in j['areas']:
        assert m in ilf.MAPS and m in rows and not any(r['cave'] for r in rows[m]), m


def test_a_cut_card_of_grass_is_never_the_ground_a_hole_is_laid_with():
    """lawn-card-is-no-ground (Pewter (31,26)): a hung card goes whole in the pass that writes the scene, so a mark freed for it left nothing drawn under one."""
    def laid(card):
        m = model([('grass01_com', -0.5, 2.5, 0.25, 0.25, True)])
        if card:
            m['materials'][0].update(shader='FieldGrassShader02', switches={'DiscardEnable': True}, values={'UVSet01': 1})
        info = hole_lay.layers(m, ROOT, W // RES, 1, RES, kind=hole_lay.lawn_kind)
        mark = [[2 <= i <= 3 for i in range(W)] for _ in range(RES)]
        return sum(map(sum, hole_lay.lay_holes(mark, info, [[0.0] * W for _ in range(RES)], set(), res=RES)))

    assert laid(False) == 2 * RES        # the model's lawn a quarter over the walk: laid, as before
    assert laid(True) == 0               # the same picture as a card: the hole stays, the game draws its ground


def test_a_road_that_the_seam_eased_down_is_laid_on_the_walk_as_the_model_stands_without_the_seam():
    # Route 14's way out to Route 15 (cells 0..2, rows 47..54): the walk goes down 1.27 to Route 15's height over three cells, the model's road stays flat, and every
    # sample more than a level under it was left a hole (the game's striped sheet). Measured against the height without the seams it is one level with the model.
    import import_letsgo_field as ilf
    from test_stood_on_ground import model
    md = dict(rec=dict(m=model([(LAWN, -0.5, 3.5, 0.0, 0.0, True)])), root=ROOT)
    fm = dict(tiles=['....'])
    walk = [-1.27] * RES + [-1.0] * RES + [-0.73] * RES + [-0.43] * RES
    grid = [walk[:] for _ in range(RES)]
    still = [[0.0] * (4 * RES) for _ in range(RES)]
    mark = [[True] * (4 * RES) for _ in range(RES)]

    def lay(**more):
        left, laid = ilf.lay_paving_holes(md, fm, 4, 1, RES, grid, 0.0, mark, set(), lambda *_: None, 'm', kind=hole_lay.lawn_kind, what='lawn or soil ground', **more)
        return {i // RES for row in left for i, on in enumerate(row) if on}, laid

    assert lay()[0] == {0, 1, 2}, 'by the walked height alone the three eased cells stay holes'
    stays, laid = lay(still=still)
    assert stays == set()
    assert abs(laid['y'](-0.3, 0.0) + 1.27) < 1e-9, 'laid on the walk, not on the height without the seam'
    far = [[-3.0] * (4 * RES) for _ in range(RES)]
    assert lay(still=far)[0] == {0, 1, 2}, 'a model that stands off both heights is another thing (a deck, a cliff top) and is not pulled down'


def test_a_road_far_under_the_walk_is_laid_up_and_one_far_over_it_is_not():
    # BUG-3ef82d8b: Saffron's street at 2.72 under a walk that climbs to Route 8
    mark, grid = [[True]], [[3.6]]
    assert hole_lay.lay_holes(mark, [[(2.72, 2.72, True)]], grid, set(), under=hole_lay.ROAD_UNDER) == [[True]]
    assert hole_lay.lay_holes(mark, [[(2.72, 2.72, True)]], grid, set()) == [[False]]
    assert hole_lay.lay_holes(mark, [[(4.4, 4.4, True)]], grid, set(), under=hole_lay.ROAD_UNDER) == [[False]]
