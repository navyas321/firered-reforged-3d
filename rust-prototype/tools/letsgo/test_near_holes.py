"""ground-holes-uncut (design GROUND-HOLES-1221): a hole (marked samples touching, eight neighbours) the model's own ground stands within NEAR = 0.125 of
the walked height under in every sample needs no cut: freed whole or not at all. Never freed: a sample with no model ground, ground over the walked height
by more than NEAR, a sample in `never` (walk holes, water, ledge and stairs cells). `terrain.stand_off` reads (off, over) per sample."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ground_cut  # noqa: E402
import terrain  # noqa: E402
from test_stood_on_ground import GRASS, PAVING, RES, ROOF, ROOT, model  # noqa: E402


def mark_of(cells, w=8, h=4):
    return [[(i, j) in cells for i in range(w)] for j in range(h)]


def freed_cells(mark, off, never=()):
    f = ground_cut.near_holes(mark, off, set(never))
    return {(i, j) for j, row in enumerate(f) for i, on in enumerate(row) if on}


def flat(v, over=0.0, w=8, h=4):
    return [[(v, over) for _ in range(w)] for _ in range(h)]


def test_four_samples_off_by_006_are_freed():
    cells = {(2, 1), (3, 1), (2, 2), (3, 2)}
    assert freed_cells(mark_of(cells), flat(0.06)) == cells


def test_one_sample_at_013_keeps_the_whole_hole():
    cells = {(2, 1), (3, 1), (2, 2), (3, 2)}
    off = flat(0.06)
    off[2][3] = (0.13, 0.0)
    assert freed_cells(mark_of(cells), off) == set()


def test_no_model_ground_over_ground_and_never_keep_the_hole():
    cells = {(2, 1), (3, 1)}
    off = flat(0.06)
    off[1][3] = None
    assert freed_cells(mark_of(cells), off) == set()
    off = flat(0.06)
    off[1][3] = (0.0, 0.3)          # a layer 0.3 over the walked height
    assert freed_cells(mark_of(cells), off) == set()
    assert freed_cells(mark_of(cells), flat(0.06), never={(3, 1)}) == set()


def test_holes_are_judged_apart_unless_they_touch():
    off = flat(0.06)
    off[1][4] = (0.2, 0.0)          # the middle sample, not marked
    two = {(2, 1), (3, 1), (5, 1), (6, 1)}   # one unmarked sample apart: two holes
    off2 = flat(0.06)
    off2[1][6] = (0.2, 0.0)         # the far hole fails alone
    assert freed_cells(mark_of(two), off2) == {(2, 1), (3, 1)}
    corner = {(2, 1), (3, 2)}       # touching by a corner: one hole
    off3 = flat(0.06)
    off3[2][3] = (0.2, 0.0)
    assert freed_cells(mark_of(corner), off3) == set()


def test_exactly_near_is_freed_and_the_mark_is_not_changed():
    cells = {(2, 1), (3, 1)}
    mark = mark_of(cells)
    before = [row[:] for row in mark]
    assert freed_cells(mark, flat(0.125, 0.125)) == cells
    assert mark == before
    assert ground_cut.without_freed(mark, ground_cut.near_holes(mark, flat(0.1), set())) == mark_of(set())


def stand(quads, walk=lambda i: 0.0):
    grid = [[walk(i) for i in range(3 * RES)] for _ in range(RES)]
    return terrain.stand_off(model(quads), ROOT, 3, 1, RES, grid)


def test_stand_off_flat_face_gives_off_exactly():
    out = stand([(PAVING, -0.5, 2.5, 0.0, 0.0, True)], walk=lambda i: 0.0625)
    off, over = out[1][4]
    assert abs(off - 0.0625) < 1e-6 and abs(over + 0.0625) < 1e-6


def test_stand_off_two_layers_nearest_off_highest_over():
    out = stand([(PAVING, -0.5, 2.5, 0.0, 0.0, True), (GRASS, -0.5, 2.5, 0.3, 0.3, True)], walk=lambda i: 0.02)
    off, over = out[1][4]
    assert abs(off - 0.02) < 1e-6 and abs(over - 0.28) < 1e-6


def test_stand_off_wall_roof_and_down_face_give_none():
    assert stand([(ROOF, -0.5, 2.5, 0.0, 0.0, True)])[1][4] is None
    assert stand([(PAVING, -0.5, 2.5, 0.0, 0.0, False)])[1][4] is None
    assert stand([(PAVING, 0.0, 0.0, 0.0, 1.0, True)])[1][4] is None      # upright: x0 == x1


def test_importer_calls_near_holes_after_one_drawer_and_before_the_ledge_runs():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    a = src.index('ground_cut.one_drawer(walk_holes')
    b = src.index('cut_mark = uncut_near_holes(md, fm')
    c = src.index('ground_cut.close_ledge_runs(cut_mark')
    assert a < b < c
    assert 'ground_cut.near_holes(cut_mark, off, hole_never(' in src      # hole_never: the one place the never set is made (shared with the laid rule)


def test_the_setup_row_names_thirty_eight_table_maps_with_no_cave_row():
    import json
    import import_letsgo_field as ilf
    row = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                       'a-hole-in-the-ground-the-model-nearly-reaches-is-not-cut.json')
    j = json.load(open(row, encoding='utf-8'))
    assert j['at'] == '1.3.1' and len(j['areas']) == 38 and j['areas'] == sorted(j['areas'])
    rows = ilf.plan()
    for m in j['areas']:
        assert m in ilf.MAPS and m in rows, m
        assert not any(r['cave'] for r in rows[m]), m
