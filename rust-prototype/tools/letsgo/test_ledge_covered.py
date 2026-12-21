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
    # BUG-247379e8 (Route 10 (3,65)): the list is the cells where a cliff piece spans the ground's drop (spanning_ledge_cells), no longer the cells a piece
    # merely lies in; the importer's call changed with it.
    # ledge-slabs (12-21): the list is then read one bank to a row (ledge_rule.one_bank), so the call is wrapped; the spanning rule itself is the same
    assert "heights['ledge_covered'] = ledge_rule.one_bank(ledge_cells(fm), spanning_ledge_cells(ledge_cells(fm)" in src
    assert "m_.startswith(CLIFF_MATERIAL)" in src
    assert ledge_rule.CLIFF_MATERIAL == 'cliff'


def ground_with_a_step(upper, lower, at_z=65.5):
    """A ground that falls from `upper` to `lower` across z = at_z (the cell border a south jump crosses)."""
    return lambda x, z: upper if z < at_z else lower


def tri(*pts):
    return [tuple(p) for p in pts]


def test_a_piece_that_spans_the_drop_in_the_jump_zone_covers_the_cell():
    # Route 10 (3,65): the ground falls 5.47 -> 4.97 at z 65.5, the piece is a steep ramp z 65.25..65.5 from 5.47 down to 4.97.
    ground = ground_with_a_step(5.47, 4.97)
    ramp = [tri((4.0, 5.32, 65.4), (3.0, 5.47, 65.25), (3.0, 5.14, 65.45)), tri((4.0, 4.97, 65.45), (3.0, 5.14, 65.45), (3.0, 4.97, 65.5))]
    assert ledge_rule.spanning_ledge_cells([(3, 65, SOUTH)], ramp, ground) == [[3, 65]]


def test_a_piece_that_stops_short_of_the_drop_covers_nothing():
    ground = ground_with_a_step(5.47, 4.97)
    short = [tri((3.0, 5.47, 65.3), (3.4, 5.40, 65.4), (3.0, 5.2, 65.5))]      # reaches only 5.2: 0.23 above the foot
    assert ledge_rule.spanning_ledge_cells([(3, 65, SOUTH)], short, ground) == []
    low = [tri((3.0, 5.0, 65.3), (3.4, 4.97, 65.4), (3.0, 4.97, 65.5))]      # starts 0.47 below the upper ground
    assert ledge_rule.spanning_ledge_cells([(3, 65, SOUTH)], low, ground) == []


def test_the_jump_zone_runs_from_the_cells_middle_to_the_landing_cells_middle_and_half_a_cell_across():
    ground = ground_with_a_step(5.47, 4.97)
    def full(cx, cz):
        return [tri((cx, 5.47, cz), (cx + 0.1, 4.97, cz), (cx, 4.97, cz + 0.1))]
    cell = [(3, 65, SOUTH)]
    assert ledge_rule.spanning_ledge_cells(cell, full(3.0, 65.6), ground) == [[3, 65]]     # the foot half of the zone: z 65..66
    assert ledge_rule.spanning_ledge_cells(cell, full(3.0, 64.7), ground) == []             # behind the ledge cell's middle
    assert ledge_rule.spanning_ledge_cells(cell, full(3.0, 66.2), ground) == []             # past the landing cell's middle
    assert ledge_rule.spanning_ledge_cells(cell, full(3.45, 65.5), ground) == [[3, 65]]     # within half a cell across
    assert ledge_rule.spanning_ledge_cells(cell, full(3.6, 65.5), ground) == []             # the next cell across


# The Setup row names exactly the maps whose list changes under the spanning rule. Measured (no import) by running the line's old rule
# (covered_ledge_cells) and the new one (spanning_ledge_cells) over each ledge map's made scenes and height file of the 1.1.0 install:
# 16 maps change; the other 20 maps the row used to name (every map with ledges) keep their list as it was.
LEDGE_ROW_MAPS = ['celadon', 'fuchsia', 'mt_moon_b2f', 'pewter', 'route10', 'route14', 'route15', 'route22', 'route24', 'route25', 'route3',
                  'route4', 'route6', 'route7', 'route9', 'viridian']


def test_the_setup_row_names_exactly_the_maps_whose_ledge_list_changes():
    row = os.path.join(HERE, '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'ledge-cells-list-only-where-the-piece-spans-the-drop.json')
    import json
    areas = json.load(open(row, encoding='utf-8'))['areas']
    assert sorted(areas) == sorted(LEDGE_ROW_MAPS)
