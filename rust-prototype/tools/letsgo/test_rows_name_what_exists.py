"""Setup makes by area only what a row names (notes.rs areas_to_make), so every row from 1.3.2 on of the by-area groups names things that
exist, or is written down here with why it makes its whole group. A scenery name that is no map is made by nobody (the player keeps a stale
file). No game file needed beyond data/world.json.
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
RECIPES = os.path.join(PROTO, '..', 'installer', 'recipes')
SINCE = (1, 3, 2)
# notes.rs STAGE_AREAS: the scenery's stages a row names beside its maps.
STAGES = ('kit', 'battle', 'spawns')
# A row that makes its whole group, and why it must.
WHOLE_GROUP = {
    'bd-trainer-classes-people': "Brilliant Diamond's areas are national numbers; the row adds trainers' bodies, which no number names",
    'a-brilliant-diamond-short-legged-follower-bounds': 'every Brilliant Diamond species has its walking and running clips measured again',
    'a-brilliant-diamond-pokemons-feet-are-measured': 'the measure reads every model whole: each species is measured again',
    'bd-faces-are-brilliant-diamonds': 'every species has its eye and mouth tracks read from its own clips',
    'bd-blink': 'nine species in ten blink: every species has its eyes read by the one new rule, so all are made again',
}


def faults(rows, maps):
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
            if group == 'letsgo_scenery' and a not in maps and a not in STAGES:
                out.append(f"{row['id']}: {a} is no map and no stage")
            elif group == 'bdsp_pokemon' and a not in ('numbers', 'moves') and not a.isdigit():
                out.append(f"{row['id']}: {a} is no national number")
    return out


def rows_from_here_on():
    out = []
    for group in ('letsgo_scenery', 'bdsp_pokemon'):
        for path in sorted(glob.glob(os.path.join(RECIPES, group, '*.json'))):
            row = json.load(open(path, encoding='utf-8'))
            at = str(row.get('at', ''))
            if at.count('.') == 2 and tuple(int(n) for n in at.split('.')) >= SINCE:
                out.append((group, row))
    return out


def map_names():
    world = json.load(open(game_data.data_file('world.json', PROTO), encoding='utf-8'))['maps']
    return {m['id'] for m in (world.values() if isinstance(world, dict) else world)}


def test_every_row_resolves_to_a_named_set_or_says_why_it_is_the_whole_group():
    maps = map_names()
    rows = rows_from_here_on()
    assert len(rows) > 50, 'the rows were not read'
    assert not faults(rows, maps), faults(rows, maps)


def test_the_check_names_a_wrong_name_and_an_unexplained_whole_group():
    rows = [('letsgo_scenery', {'id': 'b', 'areas': ['route4', 'Route4', 'battle', 'none']}), ('letsgo_scenery', {'id': 'c', 'areas': 'all'}),
            ('bdsp_pokemon', {'id': 'e', 'areas': ['25', 'numbers', 'pikachu']}), ('bdsp_pokemon', {'id': 'bd-trainer-classes-people', 'areas': 'all'})]
    assert faults(rows, {'route4'}) == ['b: Route4 is no map and no stage', 'c: the whole group, and no why', 'e: pikachu is no national number']


if __name__ == '__main__':
    test_the_check_names_a_wrong_name_and_an_unexplained_whole_group()
    test_every_row_resolves_to_a_named_set_or_says_why_it_is_the_whole_group()
    print('OK')


def test_a_world_row_names_zones_and_not_the_place_laid_on_one():
    """The S.S. Anne's pier was named 'ssanne_exterior', FireRed's place; its zone is t006r0301, so no update made it again."""
    laid = {}
    for path in glob.glob(os.path.join(HERE, 'layers', 'rows', '*.json')):
        row = json.load(open(path, encoding='utf-8'))
        laid[row['firered']] = row['zone']
    zones = set(laid.values())
    assert laid['ssanne_exterior'] == 't006r0301'
    wrong = []
    for path in sorted(glob.glob(os.path.join(RECIPES, 'letsgo_world', '*.json'))):
        row = json.load(open(path, encoding='utf-8'))
        at = str(row.get('at', ''))
        if isinstance(row.get('areas'), list) and at.count('.') == 2 and tuple(int(n) for n in at.split('.')) >= (2, 2, 0):
            wrong += [f"{row['id']}: {a} is laid on {laid[a]}" for a in row['areas'] if a in laid and a not in zones]
    assert not wrong, wrong

