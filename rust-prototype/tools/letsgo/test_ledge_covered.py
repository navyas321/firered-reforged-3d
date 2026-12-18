"""The ledge cells a Let's Go cliff piece lies over (BUG-247379e8): ledge_rule.covered_ledge_cells and the height file's `ledge_covered`.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_ledge_covered.py"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import ledge_rule  # noqa: E402

SOUTH = ledge_rule.LEDGE_DROPS[0x3b]
EAST = ledge_rule.LEDGE_DROPS[0x38]


def test_a_ledge_cell_with_a_cliff_triangle_over_it_is_listed_and_one_without_is_not():
    ledges = [(3, 65, SOUTH), (4, 65, SOUTH), (9, 20, EAST)]
    cliff = [(3.4, 65.6), (9.1, 20.9)]      # the middles of cliff-material triangles: inside cells (3,65) and (9,20)
    assert ledge_rule.covered_ledge_cells(ledges, cliff) == [[3, 65], [9, 20]]


def test_a_cliff_triangle_over_a_cell_that_is_no_ledge_lists_nothing():
    assert ledge_rule.covered_ledge_cells([(3, 65, SOUTH)], [(7.5, 7.5), (3.5, 66.5)]) == []


def test_a_cell_holds_its_own_unit_square_a_middle_on_a_border_belongs_to_the_next_cell():
    assert ledge_rule.covered_ledge_cells([(3, 65, SOUTH)], [(4.0, 65.5)]) == []
    assert ledge_rule.covered_ledge_cells([(3, 65, SOUTH)], [(3.0, 65.0)]) == [[3, 65]]
    assert ledge_rule.covered_ledge_cells([(3, 65, SOUTH)], [(2.999, 65.5)]) == []


def test_the_result_is_sorted_and_has_each_cell_once():
    got = ledge_rule.covered_ledge_cells([(5, 2, SOUTH), (1, 9, SOUTH)], [(5.5, 2.5), (5.6, 2.4), (1.5, 9.5)])
    assert got == [[1, 9], [5, 2]]


def test_the_importer_writes_the_list_into_a_map_with_ledges_from_the_cliff_material_triangles():
    src = open(os.path.join(HERE, 'import_letsgo_field.py'), encoding='utf-8').read()
    assert "heights['ledge_covered'] = covered_ledge_cells(ledge_cells(fm)" in src
    assert "m_.startswith(CLIFF_MATERIAL)" in src
    assert ledge_rule.CLIFF_MATERIAL == 'cliff'
