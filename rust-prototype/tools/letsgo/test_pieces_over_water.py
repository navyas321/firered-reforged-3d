"""pieces-over-water: hedges, fences and trees of the model that stand over water one can surf on are moved or cut as they are over cells one walks on, with the water's surface as the ground.
Made-up maps, no game files. Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_pieces_over_water.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
from test_over_walked import box, box_tris, part_of  # noqa: E402

LEVEL = lambda x, z: 8.4


def test_a_water_cell_reached_from_a_shore_is_surfed_and_a_closed_pond_is_not():
    fm = dict(tiles=['XXXXXXXX', 'X.WWXWXX', 'XXXXXXXX', 'XXXXWWWX', 'XXXXWWWX', 'XXXXXXXX'])
    assert area_rules.surfed_cells(fm) == {(2, 1), (3, 1)}, 'the pond of (5,1) and the lake at (4..6,3..4) have no shore to enter from'
    view = area_rules.water_view(fm)
    assert area_rules.walkable(view, 2, 1) and not area_rules.walkable(view, 1, 1) and area_rules.water_view(dict(tiles=['XXX', 'XWX', 'XXX'])) is None


def test_a_tree_over_surfed_water_is_moved_off_it_by_the_walked_cells_rule():
    fm = dict(tiles=['XXXXXXX', 'X.WWWWX', 'XXXXXXX'])
    view = area_rules.water_view(fm)
    tree = box((0, 0), 2.1, 4.9, 0.6, 1.4, y0=8.4, y1=9.9, kind='tree', name='tree01')
    assert area_rules.over_walked([tree], view, LEVEL), 'it names cells of the water as it stands'
    res = area_rules.over_walked_props([tree], view, LEVEL, middle_cull=False, movable=('tree',))
    assert res['moved'] or res['gone'] or res['cut'], 'it is moved, cut or taken: the rule of the walked cells'
    assert area_rules.over_walked_props([tree], view, LEVEL, middle_cull=False) == dict(moved={}, cut=[], gone=set(), notes=[]), 'a prop-only call leaves a tree alone'


def test_a_boat_or_a_pier_prop_over_water_is_not_touched():
    # the rule works on trees and fences only: a boat is meant to be on the water
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    body = src[src.index('def water_fits'):]
    body = body[:body.index('\ndef ', 10)]
    assert "'tree'" in body and "'fence'" in body and "'prop'" not in body and "'building'" not in body



def test_a_tree_cut_by_pieces_over_water_loses_its_crown_pieces_where_drop_reads_a_trees(monkeypatch):
    """The water rule's "cut by pieces" of a tree went to `prop_trim`, which `drop` reads for a prop or a sign only, so the piece stayed drawn over the water. It goes to
    `trim`, the crown's triangles alone: a trunk stays, so no crown is left without one."""
    import import_letsgo_field as F
    trunk = ((3.0, 8.4, 1.4), (3.2, 9.0, 1.4), (2.8, 9.0, 1.4))
    card = ((4.4, 8.6, 1.4), (4.8, 9.2, 1.4), (4.2, 9.2, 1.4))
    tree = part_of((0, 0), [('tree2_tree_miki', trunk), ('tree001_newsha1', card)], 'tree')
    sea = part_of((1, 0), [('water01', ((2.0, 8.4, 1.0), (6.0, 8.4, 1.0), (6.0, 8.4, 2.0)))], 'water')
    monkeypatch.setattr(area_rules, 'over_walked_props', lambda *a, **k: dict(moved={}, cut=[trunk, card], gone=set(), notes=[]))
    md = dict(cave=False, root=[0.0, 0.0], shift={}, trim=set())
    F.water_fits(md, [tree, sea], dict(tiles=['XXXXXXX', 'X.WWWWX', 'XXXXXXX']), lambda line: None, 'made_up')
    key = lambda t: area_rules.tri_key(sum(v[0] for v in t) / 3 / F.SCALE, sum(v[2] for v in t) / 3 / F.SCALE, max(v[1] for v in t) / F.SCALE)
    assert key(card) in md['trim'], 'the crown piece is cut where drop reads a tree'
    assert key(trunk) not in md['trim'], 'the trunk stays'
