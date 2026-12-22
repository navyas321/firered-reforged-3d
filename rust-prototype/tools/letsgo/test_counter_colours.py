"""rooms-causes rows 13 and the Routes 7 and 8 gates: the counters FireRed draws cream stood blue (the Underground Path entrances, borrowed from the Game
Corner's building) and grey (the gates' made ones, the tile mean of a counter laid across)."""
import json
import os

import import_letsgo_rooms as rooms

PROTO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
CREAM = (0.93, 0.9, 0.75)


def table():
    with open(os.path.join(PROTO, 'rooms.json'), encoding='utf-8') as f:
        return json.load(f)


def test_the_underground_paths_counters_are_made_in_fireds_cream():
    for side in ('North', 'South', 'East', 'West'):
        name = f'UndergroundPath_{side}Entrance'
        assert rooms.made_how(table(), name, 'counter') == 'counter', name
        assert rooms.made_colour(table(), name, 'counter') == CREAM, name


def test_the_gate_counters_of_routes_7_and_8_are_cream():
    for name in ('Route7_EastEntrance', 'Route8_WestEntrance'):
        assert rooms.made_colour(table(), name, 'counter') == CREAM, name
