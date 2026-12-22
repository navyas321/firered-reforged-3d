"""rooms-causes rows 15, 16, 19, 25: a barrel that stood as four pink tubs, rubble as tall white blocks, the Pokemon Tower's walls white-grey where FireRed's
are purple, the restaurant's counter a yellow ledge where FireRed's is pale blue. Each is a row of rooms.json."""
import json
import os

import import_letsgo_rooms as rooms

PROTO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def table():
    with open(os.path.join(PROTO, 'rooms.json'), encoding='utf-8') as f:
        return json.load(f)


def test_the_corridors_bin_is_one_made_barrel():
    assert rooms.made_how(table(), 'SSAnne_B1F_Corridor', 'bin') == 'barrel'
    assert rooms.made_colour(table(), 'SSAnne_B1F_Corridor', 'bin') == (0.45, 0.47, 0.75)


def test_the_power_plants_rubble_is_made_as_low_broken_stone():
    assert rooms.made_how(table(), 'PowerPlant', 'rock') == 'rubble'
    assert 'rubble' in rooms.COLOURED


def test_the_restaurants_counter_is_firereds_pale_blue():
    assert rooms.made_colour(table(), 'CeladonCity_Restaurant', 'counter') == (0.75, 0.9, 1.0)


def test_the_towers_walls_are_tinted_purple_and_no_other_rooms():
    purple = (0.66, 0.55, 0.86)
    for floor in range(1, 8):
        assert rooms.wall_tinted(table(), f'PokemonTower_{floor}F', None) == list(purple), floor
    assert rooms.wall_tinted(table(), 'PokemonTower_7F', [0.5, 1.0, 1.0]) == [0.33, 0.55, 0.86]
    assert rooms.wall_tinted(table(), 'PewterCity_Gym', [0.5, 0.5, 0.5]) == [0.5, 0.5, 0.5]
    assert rooms.wall_tinted(table(), 'PewterCity_Gym', None) is None
