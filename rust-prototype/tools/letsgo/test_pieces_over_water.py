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


def test_a_fence_over_surfed_water_is_cut_and_a_fence_leaning_over_it_stays():
    fm = dict(tiles=['.WWWW', '.WWWW', '.WWWW'])
    view = area_rules.water_view(fm)
    out = part_of((0, 0), box_tris(2.55, 4.45, 0.9, 1.1, 8.4, 9.3, 'roadfence01_com'), 'fence')       # stands over cells 3 and 4 of water
    lean = part_of((0, 1), box_tris(1.0, 2.0, 0.55, 0.7, 8.4, 9.3, 'roadfence01_com'), 'fence')        # a few samples at its end over cell 1: under half
    cut = area_rules.fence_cut([out, lean], view, LEVEL)
    assert cut and all(t in [t for _, t in out['tris']] for t in cut), 'only the fence over the water goes'
    assert area_rules.fence_cut([lean], view, LEVEL) == []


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


def test_the_importer_cuts_and_moves_pieces_over_water_on_every_map_that_is_not_a_cave():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert 'aparts = water_fits(' in src and "md['water']" in src[src.index('def fence_trim_of'):src.index('def fence_leftover_trim')]
