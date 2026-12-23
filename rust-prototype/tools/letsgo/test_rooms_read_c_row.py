"""The Setup row of rooms-read-c names every room whose plan changes: the six houses whose blue chairs are chairs, the Copycat's upstairs
the Cinnabar Lab's entrance,
the two Fan Clubs and the two rooms with a microscope.
usage: python -m pytest test_rooms_read_c_row.py"""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.join(HERE, '..', '..')


def read(*path):
    with open(os.path.join(PROTO, *path), encoding='utf-8') as f:
        return json.load(f)


def test_the_row_names_every_room_that_changes():
    plans = read('room-plans.json')['rooms']
    houses = ['PalletTown_PlayersHouse_1F', 'PalletTown_RivalsHouse', 'PewterCity_House1', 'PewterCity_House2', 'Route2_House', 'ViridianCity_House']
    for m in houses:
        kinds = [p['kind'] for p in plans[m]]
        assert kinds.count('walked chair') == 4 and 'seat' not in kinds, m
    copycat = plans['SaffronCity_CopycatsHouse_2F']
    assert not any(p['kind'] == 'shelf' for p in copycat)
    assert [p['side'] for p in copycat if p['kind'] in ('PC', 'desk')] == ['south', 'south']
    lab = [p['kind'] for p in plans['CinnabarIsland_PokemonLab_Entrance']]
    assert lab.count('walked blue stool') == 2 and lab.count('walked yellow stool') == 2
    for m in ('VermilionCity_PokemonFanClub', 'SaffronCity_PokemonTrainerFanClub'):
        assert sum(p['kind'] == 'walked sofa' and len(p['cells']) == 2 for p in plans[m]) >= 2, m
    for m in ('CinnabarIsland_PokemonLab_ResearchRoom', 'ThreeIsland_House1'):
        assert [p['kind'] for p in plans[m]].count('microscope') == 1, m
    row = read('..', 'installer', 'recipes', 'letsgo_rooms', 'chairs-with-backs-and-the-copycats-computer.json')
    assert row['areas'] == sorted(houses + ['SaffronCity_CopycatsHouse_2F', 'CinnabarIsland_PokemonLab_Entrance', 'CinnabarIsland_PokemonLab_ResearchRoom', 'ThreeIsland_House1',
                                          'VermilionCity_PokemonFanClub', 'SaffronCity_PokemonTrainerFanClub'])
