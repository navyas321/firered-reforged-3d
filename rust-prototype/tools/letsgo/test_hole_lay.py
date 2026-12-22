"""The laid ground (hole_lay): the model's ground is cut at the laid samples' lines; a vertex strictly inside the laid ground takes the walked height, on
the outline it keeps its own, so no slit opens between laid ground and the ground beside it. And the released rows of the rules it replaced."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402
import hole_lay  # noqa: E402
from test_stood_on_ground import PAVING, RES, ROOT, model  # noqa: E402

W, H = 8, 4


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
    return dict(squares=hole_lay.lay_squares(laid, RES, ROOT), ground=lambda name: name == PAVING, up=0.5,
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


def test_two_laid_holes_sharing_a_vertex_leave_no_slit():
    # two holes that touch at one outline vertex: the vertex is on the outline of both, so both keep the face's own height there: pieces of each meet at it
    laid = [[((i, j) in {(2, 1), (3, 2)}) for i in range(W)] for j in range(H)]
    pos, opened = lay_one([PAVING], laid, walked=0.05)
    shared = (3 / RES - 0.5, 2 / RES - 0.5)
    assert not hole_lay.inside(laid, RES, *shared)
    at = {round(p[1], 9) for p in pos if abs(p[0] - shared[0]) < 1e-9 and abs(p[2] - shared[1]) < 1e-9}
    assert at == {0.2}, 'every piece corner at the shared vertex keeps the one height'


def test_a_vertex_between_a_laid_cell_and_a_hole_that_stays_takes_the_walked_height_and_one_beside_real_ground_does_not():
    laid = [[(2 <= i <= 3 and 1 <= j <= 2) for i in range(W)] for j in range(H)]
    stays = [[(4 <= i <= 5 and 1 <= j <= 2) for i in range(W)] for j in range(H)]
    node = lambda i, j: (i / RES - 0.5, j / RES - 0.5)
    assert not hole_lay.inside(laid, RES, *node(4, 2)), 'no hole given: the outline keeps its own height'
    assert hole_lay.inside(laid, RES, *node(4, 2), hole=stays), 'on the edge it shares with a sample of a hole that stays: the walked height'
    assert not hole_lay.inside(laid, RES, *node(4, 3), hole=stays), 'a corner that also touches real ground keeps its own height'
    assert not hole_lay.inside(stays, RES, *node(4, 2), hole=stays), 'no laid sample at the vertex: nothing to ease'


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
        grid = [[0.0] * W for _ in range(RES)]
        mark = [[2 <= i <= 3 for i in range(W)] for _ in range(RES)]
        return sum(map(sum, hole_lay.lay_model(mark, hole_lay.ModelGround(m, ROOT, RES, grid), grid, set(), RES)))

    assert laid(False) == 2 * RES        # the model's lawn a quarter over the walk: laid
    assert laid(True) == 0               # the same picture as a card: the hole stays, the game draws its ground
