"""Maps batch 3: rooms.json's generated rows are what make_room_rows.py writes, and the rules do what room_rules.json says.
usage: python test_room_rows.py   (or pytest). The world.json test is skipped without data/world.json (or under FR3D_GAME_DATA)."""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import make_room_rows as M  # noqa: E402

RULES = json.load(open(M.RULES, encoding='utf-8'))


def m(source, tilesets, indoor=True):
    return dict(source=source, indoor=indoor, tilesets=['primary/building'] + tilesets if indoor else tilesets)


def test_the_rules_by_name_and_by_tileset():
    maps = [
        m('CeladonCity_Gym', ['secondary/celadon_gym']),
        m('ViridianCity_PokemonCenter_1F', ['secondary/pokemon_center']),
        m('ThreeIsland_PokemonCenter_1F', ['secondary/pokemon_center']),
        m('SilphCo_Elevator', ['secondary/silph_co']),
        m('PowerPlant', ['secondary/power_plant']),
        m('SixIsland_House', ['secondary/generic_building_2']),
        m('TrainerTower_1F', ['secondary/trainer_tower']),
        m('TrainerTower_Roof', ['secondary/trainer_tower']),
        dict(source='OneIsland_Harbor', indoor=True, tilesets=['primary/general', 'secondary/island_harbor']),
        dict(source='SSAnne_1F_Room1', indoor=True, tilesets=['primary/general', 'secondary/ss_anne']),
        m('Route1', [], indoor=False),
    ]
    rows = {r['map']: r for r in M.generate(maps, {}, RULES)}
    assert set(rows) == {'CeladonCity_Gym', 'ViridianCity_PokemonCenter_1F', 'ThreeIsland_PokemonCenter_1F', 'SilphCo_Elevator', 'PowerPlant', 'SixIsland_House',
                         'TrainerTower_1F', 'TrainerTower_Roof', 'OneIsland_Harbor'}
    assert rows['CeladonCity_Gym']['letsgo'] == 't007gym/t007gym01_00' and rows['CeladonCity_Gym']['rule'] == 'gym'
    assert rows['ViridianCity_PokemonCenter_1F']['letsgo'] == 't002pc01/t002pc01_00'
    assert rows['ThreeIsland_PokemonCenter_1F']['letsgo'] == 't009pc01/t009pc01_00' and rows['ThreeIsland_PokemonCenter_1F']['rule'].startswith('tileset')
    assert rows['SilphCo_Elevator']['letsgo'] == 't011r04/t011r0401_00'
    assert rows['PowerPlant']['letsgo'] == 'r010r01/r010r0101_00' and 'status' not in rows['PowerPlant']
    assert rows['SixIsland_House']['building'] == 'house' and 'status' not in rows['SixIsland_House']
    # rooms-sevii-by-rule (design SEVII-look-by-rule.md SR-3): the Trainer Tower's floors take the gate's room by their tileset (yellow floor, blue wall), now built
    # (its metatiles have kinds); its roof takes the Celadon Dept. Store's roof by name.
    assert rows['TrainerTower_1F']['letsgo'] == 't011g01/t011g0101_00' and rows['TrainerTower_1F']['rule'] == 'tileset:secondary/trainer_tower' and 'status' not in rows['TrainerTower_1F']
    assert rows['TrainerTower_Roof']['letsgo'] == 't007r05/t007r0506_00' and rows['TrainerTower_Roof']['rule'] == 'named' and 'status' not in rows['TrainerTower_Roof']
    # rooms-sevii-harbours-rc (SR-3): a harbour (primary/general + secondary/island_harbor) takes the Saffron gate, Let's Go's hall with a
    # counter, by its secondary tileset; primary/general keeps every other map without a generated row (the S.S. ANNE's are by hand).
    h = rows['OneIsland_Harbor']
    assert (h['letsgo'], h['building'], h['rule']) == ('t011g01/t011g0101_00', 'gate', 'tileset:secondary/island_harbor') and 'status' not in h


def test_a_center_up_takes_its_ground_floors_room_and_a_hand_row_is_never_touched():
    hand = {'LavenderTown_PokemonCenter_1F': dict(map='LavenderTown_PokemonCenter_1F', letsgo='t005pc01/t005pc01_00', building='center', turned=True)}
    maps = [m('LavenderTown_PokemonCenter_1F', ['secondary/pokemon_center']), m('LavenderTown_PokemonCenter_2F', ['secondary/pokemon_center'])]
    rows = M.generate(maps, hand, RULES)
    assert [r['map'] for r in rows] == ['LavenderTown_PokemonCenter_2F']
    assert rows[0]['letsgo'] == 't005pc01/t005pc01_00' and rows[0]['rule'] == 'center-up' and 'turned' not in rows[0]


def test_rewrite_replaces_only_generated_lines_and_keeps_the_hand_rows():
    text = '{\n "rooms": [\n  {"map": "A", "letsgo": "x/y", "building": "house"},\n  {"map": "B", "letsgo": "x/y", "building": "house", "rule": "old"}\n ],\n "corrections": []\n}\n'
    new = M.rewrite(text, [dict(map='C', letsgo='p/q', building='house', rule='r')])
    data = json.loads(new)
    assert [r['map'] for r in data['rooms']] == ['A', 'C']
    assert M.rewrite(new, [dict(map='C', letsgo='p/q', building='house', rule='r')]) == new


def test_rooms_json_is_what_the_tool_writes():
    world = M.world_path()
    if not os.path.exists(world):
        try:
            import pytest
            pytest.skip('no data/world.json')
        except ImportError:
            print('skipped: no data/world.json')
            return
    assert M.main(['x', '--check']) == 0


if __name__ == '__main__':
    test_the_rules_by_name_and_by_tileset()
    test_a_center_up_takes_its_ground_floors_room_and_a_hand_row_is_never_touched()
    test_rewrite_replaces_only_generated_lines_and_keeps_the_hand_rows()
    test_rooms_json_is_what_the_tool_writes()
    print('ok')
