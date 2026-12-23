"""Nugget Bridge's arch stood on the cells one walks on east of it (maps-read, 12-22): Let's Go's bridge stood three quarters of a cell east of FireRed's walk
(x 10 to 12, its rails on the blocked cells 9 and 13)."""
import json
import os

import import_letsgo_field as field

RAILS = (9.5, 14.0)      # the middles of Let's Go's two arches, in cells of Route 24, as registered without the shift


def test_the_arches_stand_over_the_blocked_cells_beside_the_walk():
    dx = field.MAPS['route24']['bridge_shift'][0]
    assert [int(x + dx + 0.5) for x in RAILS] == [9, 13]


def test_both_models_of_the_bridge_and_ceruleans_half_move_together():
    shift = field.MAPS['route24']['bridge_shift']
    move, root = field.bridge_follows((10.0, 20.0, field.SCALE), (8.5, 20.0, field.SCALE), shift)
    assert root[:2] == (10.0 + shift[0], 20.0) and move == ((1.5 + shift[0]) / field.SCALE, 0.0)
    assert field.MAPS['cerulean']['bridge_shift'] == (1.5 + shift[0], 1.25)


def test_an_update_makes_both_maps_again():
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'nugget-bridge-stands-over-its-walk.json')
    with open(path, encoding='utf-8') as f:
        row = json.load(f)
    assert row['areas'] == ['route24', 'cerulean'] and row['at'] == '1.4.2'
