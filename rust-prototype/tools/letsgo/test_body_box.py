"""props-left (1.3.1): a prop that reaches into the space RED's body takes (the middle half of a cell, 0.25 to 1.6 above the ground) over a cell FireRed walks is moved or
taken away whatever its sample count (rule P named a cell only at 8 of its 16 samples: a lamp post or a rail was never named). One that stays outside the box
(a low plant under 0.25, a thing above 1.6, or at the cell's edge) is left alone. Made-up maps, no game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
from test_over_walked import FLAT, box, moved  # noqa: E402

FM = dict(tiles=['.....', 'XXXXX', '.....'])


def test_a_thin_rail_reaching_into_the_middle_of_a_walked_cell_is_moved_out_of_the_box():
    post = box((0, 0), 1.9, 2.1, 0.2, 1.8, y1=0.8, name='lamp01')       # a thin rail, its middle on the blocked row, its end 0.2 into the walked cell's middle: a few samples, never 8
    assert area_rules.over_walked([post], FM, FLAT) == {}, 'rule P never named it'
    res = area_rules.over_walked_props([post], FM, FLAT)
    assert (0, 0) in res['moved'] and not res['gone'], res
    moved = area_rules.moved_part(post, res['moved'][(0, 0)])
    assert area_rules.body_box_cells([t for _, t in moved['tris']], FLAT, 0.0, FM) == set()


def test_a_post_at_the_cells_edge_or_low_or_high_is_left_alone():
    edge = box((0, 0), 2.35, 2.45, 0.3, 1.7, y1=0.8)                      # its end 0.3 from the walked cell's middle: outside the half
    low = box((1, 0), 3.9, 4.1, 0.2, 1.8, y1=0.2)                          # 0.2 high: under 0.25
    high = box((2, 0), 0.9, 1.1, 0.2, 1.8, y0=1.7, y1=2.5)                 # starts at 1.7: over 1.6
    res = area_rules.over_walked_props([edge, low, high], FM, FLAT)
    assert res['moved'] == {} and not res['gone'] and not res['cut'], res


def test_no_clean_place_keeps_the_place_rule_p_took_before_the_box(monkeypatch):
    """Fuchsia's bench (15 props moved, then cut: 220 triangles): where no place in reach is outside the box, the place rule P took before the box stays."""
    fm = dict(tiles=['.....', 'XXXXX'])
    bench = box((0, 0), 1.05, 2.95, 0.0, 1.2)                              # 0.5 over the walked row; its first place (0, +0.25) still reaches 0.1 into the box of (1, 0) and (3, 0)
    orig = area_rules.body_box_cells
    monkeypatch.setattr(area_rules, 'body_box_cells', lambda *a, **k: set())
    before = area_rules.over_walked_props([bench], fm, FLAT)
    monkeypatch.setattr(area_rules, 'body_box_cells', orig)
    assert [(f['dx'], f['dz']) for f in before['moved'].values()] == [(0.0, 0.25)] and not before['cut'] and not before['gone'], before
    assert area_rules.body_box_cells([t for _, t in moved(bench, before, (0, 0))['tris']], FLAT, 0.0, fm), 'that place is in the box'
    monkeypatch.setattr(area_rules, 'PROP_SHIFTS', [(0.0, 0.25), (0.0, -0.25)])    # the places in reach: none is clear of the box
    res = area_rules.over_walked_props([bench], fm, FLAT)
    assert res['moved'] == before['moved'] and not res['cut'] and not res['gone'], res


def _post(x, key, z0=0.9, z1=1.1):
    return box(key, x - 0.1, x + 0.1, z0, z1, y1=1.0)


def _groups(posts):
    flat = [t for p in posts for _, t in p['tris']]
    return flat, area_rules._vertex_groups(flat)


def test_a_loose_end_post_of_a_row_is_cut_but_not_one_in_the_middle_or_a_block():
    fm = dict(tiles=['...........', 'XXXXXXXXXX.', '...........'])
    row = [_post(i, (0, i)) for i in range(11)]                           # eleven posts of a rail; the last stands in the middle of the walked cell (10, 1)
    flat, group = _groups(row)
    boxcells = lambda tris, dy: area_rules.body_box_cells(tris, FLAT, dy, fm)
    assert area_rules.loose_box_groups(flat, group, boxcells, 0.0, group[0], len(flat)) == {group[-1]}, 'the end post'
    mid = [_post(i, (0, i), 0.9, 1.1) for i in range(11)]
    fm2 = dict(tiles=['...........', 'XXXXX.XXXXX', '...........'])         # now the walked cell is the sixth: a post in the middle of the row, with posts each side of it
    flat, group = _groups(mid)
    boxcells2 = lambda tris, dy: area_rules.body_box_cells(tris, FLAT, dy, fm2)
    assert area_rules.loose_box_groups(flat, group, boxcells2, 0.0, group[0], len(flat)) == set(), 'a gap in the row'
    cube = [box((0, 0), 4.0, 5.2, 0.4, 1.6, y1=1.0), box((0, 1), 4.9, 5.1, 0.9, 1.1, y1=1.0)]   # a compact thing: one side is not twice the other
    flat, group = _groups(cube)
    assert area_rules.loose_box_groups(flat, group, boxcells, 0.0, group[0], len(flat)) == set()
