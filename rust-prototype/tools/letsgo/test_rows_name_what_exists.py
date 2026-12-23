"""Setup makes by area only what a row names (notes.rs areas_to_make, import_letsgo_rooms.py rooms_to_update), so every row from 1.3.2 on of the three by-area
groups names things that exist, or is written down here with why it makes its whole group. A scenery name that is no map is made by nobody (the player keeps a
stale file); a rooms name that is no room makes all 252 rooms (1.3.1's "ssanne_deck"). No game file needed beyond data/world.json.
usage: python test_rows_name_what_exists.py   (or pytest)
"""
import glob
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import game_data  # noqa: E402
PROTO = os.path.join(HERE, '..', '..')
sys.path.insert(0, HERE)
import game_data  # noqa: E402
RECIPES = os.path.join(PROTO, '..', 'installer', 'recipes')
SINCE = (1, 3, 2)
# notes.rs STAGE_AREAS: the scenery's stages a row names beside its maps.
STAGES = ('kit', 'battle', 'spawns')
# A row that makes its whole group, and why it must.
WHOLE_GROUP = {
    'rooms-wear-the-walls-firered-draws': "the skirting, the lifts' colours and the hung things are read by rule in every room",
    'bd-trainer-classes-people': "Brilliant Diamond's areas are national numbers; the row adds trainers' bodies, which no number names",
    'bd-blink': 'nine species in ten blink: every species has its eyes read by the one new rule, so all are made again',
    'the-lab-and-centers-are-their-own-rooms': "the floor and wall pictures of every room are read by one new rule, so every room's are made again",
}


def faults(rows, rooms, maps):
    """[what is wrong] over `rows` [(group, row)]."""
    out = []
    for group, row in rows:
        areas = row.get('areas')
        if not isinstance(areas, list) or not areas or 'all' in areas:
            if areas != 'none' and row['id'] not in WHOLE_GROUP:
                out.append(f"{row['id']}: the whole group, and no why")
            continue
        for a in areas:
            if a == 'none':
                continue
            if group == 'letsgo_rooms' and a not in rooms:
                out.append(f"{row['id']}: {a} is no room")
            elif group == 'letsgo_scenery' and a not in maps and a not in STAGES:
                out.append(f"{row['id']}: {a} is no map and no stage")
            elif group == 'bdsp_pokemon' and a not in ('numbers', 'moves') and not a.isdigit():
                out.append(f"{row['id']}: {a} is no national number")
    return out


def rows_from_here_on():
    out = []
    for group in ('letsgo_scenery', 'letsgo_rooms', 'bdsp_pokemon'):
        for path in sorted(glob.glob(os.path.join(RECIPES, group, '*.json'))):
            row = json.load(open(path, encoding='utf-8'))
            at = str(row.get('at', ''))
            if at.count('.') == 2 and tuple(int(n) for n in at.split('.')) >= SINCE:
                out.append((group, row))
    return out


def names():
    rooms = {r['map'] for r in json.load(open(os.path.join(PROTO, 'rooms.json'), encoding='utf-8'))['rooms']}
    world = json.load(open(game_data.data_file('world.json', PROTO), encoding='utf-8'))['maps']
    return rooms, {m['id'] for m in (world.values() if isinstance(world, dict) else world)}


def test_every_row_resolves_to_a_named_set_or_says_why_it_is_the_whole_group():
    rooms, maps = names()
    rows = rows_from_here_on()
    assert len(rows) > 50, 'the rows were not read'
    assert not faults(rows, rooms, maps), faults(rows, rooms, maps)


def test_the_check_names_a_wrong_name_and_an_unexplained_whole_group():
    rows = [('letsgo_rooms', {'id': 'a', 'areas': ['SSAnne_Deck', 'ssanne_deck']}), ('letsgo_scenery', {'id': 'b', 'areas': ['route4', 'Route4', 'battle', 'none']}),
            ('letsgo_scenery', {'id': 'c', 'areas': 'all'}), ('letsgo_rooms', {'id': 'd', 'areas': ['all']}), ('bdsp_pokemon', {'id': 'e', 'areas': ['25', 'numbers', 'pikachu']}),
            ('bdsp_pokemon', {'id': 'bd-trainer-classes-people', 'areas': 'all'}), ('letsgo_rooms', {'id': 'f', 'areas': ['kit']})]
    assert faults(rows, {'SSAnne_Deck'}, {'route4'}) == ['a: ssanne_deck is no room', 'b: Route4 is no map and no stage', 'c: the whole group, and no why', 'd: the whole group, and no why',
                                                         'e: pikachu is no national number', 'f: kit is no room']


if __name__ == '__main__':
    test_the_check_names_a_wrong_name_and_an_unexplained_whole_group()
    test_every_row_resolves_to_a_named_set_or_says_why_it_is_the_whole_group()
    print('OK')
