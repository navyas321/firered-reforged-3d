"""A room with no Let's Go room of its own stands in one that FireRed draws as it draws this room (BUG-ad83c165): the same secondary tileset, or
the rule says why another one reads nearer."""
import json
import os

import make_room_rows as M

# the second tileset of the own rooms the rules name (FireRed's map.json layouts)
DRAWN = {
    't002pc01': 'pokemon_center', 't009pc01': 'pokemon_center', 't009fs01': 'mart', 't006r02': 'generic_building_1', 't004r06': 'generic_building_2',
    's001r01': 'safari_zone_building', 't009r01': 'lab', 'r005r01': 'fan_club_daycare', 't007r06': 'game_corner', 't003r01': 'museum',
    't011r04': 'silph_co', 't011g01': 'generic_building_2',
}
RULES = json.load(open(M.RULES, encoding='utf-8'))


def test_a_tileset_donor_is_drawn_with_that_tileset_or_says_why():
    bad = [ts for ts, d in RULES['tilesets'].items() if 'secondary/' + DRAWN[d['letsgo'].split('/')[0]] != ts and not d.get('why')]
    assert not bad, bad


def test_sevii_houses_are_one_family():
    def m(source, ts):
        return dict(source=source, indoor=True, tilesets=['primary/building', 'secondary/' + ts])
    maps = [m('OneIsland_House1', 'generic_building_2'), m('SevenIsland_House_Room1', 'seafoam_islands'), m('SevenIsland_House_Room2', 'generic_building_2'),
            m('ThreeIsland_House1', 'lab'), m('FourIsland_LoreleisHouse', 'safari_zone_building'), m('FiveIsland_ResortGorgeous_House', 'museum')]
    rows = M.generate(maps, {}, RULES)
    assert {r['letsgo'] for r in rows} == {'t004r06/t004r0601_00'}, [(r['map'], r['letsgo']) for r in rows]
    assert {r['building'] for r in rows} == {'house'}


def test_the_hand_row_of_indigos_upper_floor_is_a_centers():
    rows = {r['map']: r for r in json.load(open(M.ROOMS, encoding='utf-8'))['rooms']}
    assert rows['IndigoPlateau_PokemonCenter_2F']['letsgo'] == 't009pc01/t009pc01_00'
