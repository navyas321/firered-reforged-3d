"""route20-horizon-wedges (BUG-18d92d0a item 3, two sheets of one file): Route 20's two area models (route20_4, route20_5) each carry the donor's
whole sea, sheet for sheet at the same places (read from the 1.3.1 made files: sea_01 x -2200..20400, z 1500..15400, y -50 in both). The wet rules keep one
sheet per wet cell, but the sheets out past the map's cells lay on one another, which the player sees as grey wedges at the horizon. A second model's
copy of a sheet the first model kept goes."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402

TRI = [(0.0, 0.0), (10.0, 0.0), (0.0, 10.0)]


def test_the_first_model_keeps_its_sheet_and_the_second_models_copy_goes():
    seen = {}
    assert area_rules.water_twin(seen, 'a', TRI, -0.5) is False
    assert area_rules.water_twin(seen, 'b', TRI, -0.5) is True


def test_the_same_sheet_met_again_by_its_own_model_is_no_twin():
    seen = {}
    assert area_rules.water_twin(seen, 'a', TRI, -0.5) is False
    assert area_rules.water_twin(seen, 'a', TRI, -0.5) is False


def test_the_corners_in_another_order_are_the_same_sheet():
    seen = {}
    area_rules.water_twin(seen, 'a', TRI, -0.5)
    assert area_rules.water_twin(seen, 'b', [TRI[2], TRI[0], TRI[1]], -0.5) is True


def test_a_sheet_at_another_height_or_another_place_is_another_sheet():
    seen = {}
    area_rules.water_twin(seen, 'a', TRI, -0.5)
    assert area_rules.water_twin(seen, 'b', TRI, 0.5) is False, "a sheet of the second model at another level is its own"
    assert area_rules.water_twin(seen, 'b', [(1.0, 0.0), (10.0, 0.0), (0.0, 10.0)], -0.5) is False


def test_sheets_that_differ_by_rounding_noise_are_the_same_sheet():
    seen = {}
    area_rules.water_twin(seen, 'a', TRI, -0.5)
    assert area_rules.water_twin(seen, 'b', [(0.001, 0.0), (10.0, 0.002), (0.0, 9.999)], -0.5001) is True


# route20-horizon-wedges, the floor of the sea: the donor's sea sheet is a rectangle that ends inside the picture. The harbours carry it on past its edge
# (wet_rules.write_sea_apron, BUG-bb4a0f42); Route 20, a field map with its own sea, never did. area_rules.open_sea_sides names the sides it goes on past.
def _map(rows, connections):
    return dict(tiles=rows, connections=[dict(direction=d, map='x', offset=0) for d in connections])


def test_route_20s_shape_a_sea_strip_joined_left_and_right_is_open_to_the_sea_up_and_down():
    rows = ['W' * 8, 'W' * 8, 'W' * 8, 'W' * 8]
    assert area_rules.open_sea_sides(_map(rows, ['left', 'right'])) == ['up', 'down']


def test_a_side_with_a_connected_map_is_no_open_side():
    assert area_rules.open_sea_sides(_map(['WWWW'] * 4, ['up', 'left', 'right', 'down'])) == []


def test_a_side_is_open_sea_only_when_half_its_edge_is_water():
    rows = ['WW..', '....', '....', '....']      # the top edge is half water, the left edge a quarter, the bottom none
    assert area_rules.open_sea_sides(_map(rows, [])) == ['up']
    assert area_rules.open_sea_sides(_map(['W...', '....', '....', '....'], [])) == [], "one pool cell on an edge is not a sea"


# which sheet is the sea (read from the 1.3.1 made files of the eleven maps): Route 25's sheet lies at 8.46 (a lake), Routes 16 and 17's at 0.0, Cinnabar's first sheet is a strip along its
# north edge, Route 18's first a strip south of its edge; the apron is laid only from a sheet at the datum that reaches every water cell of the open edges.
import wet_rules  # noqa: E402


def test_a_sheet_at_the_datum_that_reaches_the_open_edges_water_is_the_sea():
    rect = (-2.2, 121.8, -2.5, 21.5, -0.5, 'sea')
    edge = [(x, 0) for x in range(120)] + [(x, 19) for x in range(120)]
    assert wet_rules.sheet_carries_sea(rect, -0.5, edge)


def test_a_lake_above_the_datum_is_no_sea():
    assert not wet_rules.sheet_carries_sea((40.5, 71.5, 3.5, 21.2, 8.46, 'lake'), -0.5, [(71, 5)])
    assert not wet_rules.sheet_carries_sea((-2.5, 3.5, -2.5, 21.5, 0.0, 'lake'), -0.5, [(0, 5)])


def test_a_strip_that_stops_short_of_an_open_edges_water_is_not_that_edges_sea():
    assert not wet_rules.sheet_carries_sea((-3.0, 26.0, -2.5, 1.5, -0.5, 'strip'), -0.5, [(0, 19), (5, 19)]), "Cinnabar's north strip, its south edge is the open one"
    assert not wet_rules.sheet_carries_sea((-3.0, 26.0, -2.5, 1.5, -0.5, 'strip'), -0.5, []), "no open water: nothing to carry"


def test_the_water_cells_of_the_open_edges_are_listed_by_side():
    fm = _map(['W.W', '...', 'WW.'], [])
    assert area_rules.open_edge_water(fm, ['up']) == [(0, 0), (2, 0)]
    assert area_rules.open_edge_water(fm, ['down', 'left']) == [(0, 0), (0, 2), (1, 2)]
