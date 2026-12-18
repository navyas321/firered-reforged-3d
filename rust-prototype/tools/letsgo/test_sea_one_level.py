"""BUG-18d92d0a step 4: one sea level. A sea sheet is set to the datum (-0.5) itself, not left where its model was authored (Route 18's east model
drew its sea at 0.47 beside the area's -0.5, Route 14's water at -1.0), and water that reaches an edge no neighbour covers is the open sea."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402
import import_letsgo_field as field  # noqa: E402
from test_sea_datum import _sea_map  # noqa: E402


def test_water_that_reaches_an_edge_no_neighbour_covers_is_the_open_sea():
    # Route 14: its water column runs down the right edge, and the one map joined there covers only its first two rows
    a = _sea_map('a', ['..W', '..W', '..W'], [dict(direction='right', map='b', offset=0)])
    b = _sea_map('b', ['....', '....'], [dict(direction='left', map='a', offset=0)])
    maps = {'a': a, 'b': b}
    assert field.border_sea_cells(a, maps) == set(), "water both sides is what the plain reading asks"
    assert field.border_sea_cells(a, maps, open_edge=True) == {(2, 0), (2, 1), (2, 2)}, "the row no neighbour covers is open sea, and its body with it"


def test_a_pond_that_touches_no_edge_is_no_open_sea():
    a = _sea_map('a', ['....', '.WW.', '.WW.', '....'], [dict(direction='right', map='b', offset=0)])
    b = _sea_map('b', ['....'], [dict(direction='left', map='a', offset=0)])
    assert field.border_sea_cells(a, {'a': a, 'b': b}, open_edge=True) == set()


def test_water_that_meets_land_across_the_edge_is_not_the_open_sea():
    a = _sea_map('a', ['..W', '..W'], [dict(direction='right', map='b', offset=0)])
    b = _sea_map('b', ['....', '....'], [dict(direction='left', map='a', offset=0)])
    assert field.border_sea_cells(a, {'a': a, 'b': b}, open_edge=True) == set()


def test_a_sea_sheet_is_set_on_the_datum_by_its_lowest_level():
    # Route 18's east sea at 0.47 (47 model units) and its waves above it: the whole body moves by one amount
    levels = [47.0, 47.0, 48.0, 61.0]
    dy = gf2glb.water_to_shift(levels, -50.0)
    assert dy == -97.0 and min(v + dy for v in levels) == -50.0
    assert gf2glb.water_to_shift([-100.0, -99.0, -86.0], -50.0) == 50.0, "Route 14's sheet at -1.0 comes up to -0.5"
    assert gf2glb.water_to_shift([-50.0, -43.0], -50.0) == 0.0, "a sea already on the datum does not move"


def test_only_the_sea_is_set_on_the_datum():
    assert field.sea_water_to(True) == field.SEA_LEVEL / field.SCALE
    assert field.sea_water_to(False) is None, "a pond or lake keeps where its model has it (Fuchsia's pond, a plateau river)"
