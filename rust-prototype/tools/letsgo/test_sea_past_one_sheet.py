"""sea-past-the-edge: past an edge of a map whose border is water the GAME lays the sea (the border fill, then its strips), so the import lays no second
sheet of its own over it (the apron, `<map>_seafar.glb`): two sheets at one level ended in straight seams and flat sheets."""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import area_rules  # noqa: E402
import game_data  # noqa: E402

PROTO = os.path.join(HERE, '..', '..')


def maps():
    with open(game_data.data_file('world.json', PROTO), encoding='utf-8') as f:
        return {m['id']: m for m in json.load(f)['maps']}


def test_a_map_with_a_sea_border_gets_no_apron():
    ms = maps()
    for mid in ('route12', 'route13', 'route19', 'route20', 'route21_north', 'route21_south'):
        assert area_rules.open_sea_sides(ms[mid]), mid
        assert area_rules.border_is_water(ms[mid], ms), mid
        assert area_rules.sea_apron_sides(ms[mid], ms) == [], mid
    for mid in ('pallet', 'route1', 'viridian', 'pewter'):
        assert not area_rules.border_is_water(ms[mid], ms), mid


def test_a_land_border_keeps_the_apron_on_its_open_sides():
    sea = {'id': 'a', 'tiles': ['WWWW'] * 4, 'cells': [1] * 16, 'border': [2, 2, 2, 2], 'tilesets': ['p', 's'], 'connections': []}
    land = dict(sea, id='b', tiles=['....'] * 4, cells=[2] * 16)
    ms = {'a': sea, 'b': land}
    assert area_rules.sea_apron_sides(sea, ms) == area_rules.open_sea_sides(sea) != []


def test_no_water_border_gets_a_second_sea_from_the_import():
    ms = maps()
    wet = [m for m in ms.values() if not m.get('indoor') and area_rules.border_is_water(m, ms)]
    assert len(wet) > 6 and all(area_rules.sea_apron_sides(m, ms) == [] for m in wet)
    with open(os.path.join(HERE, 'import_letsgo_field.py'), encoding='utf-8') as f:
        src = f.read()
    for call in [line for line in src.splitlines() if 'write_sea_apron(' in line]:
        assert 'sides_' in call or 'border_is_water(fm, world())' in call, call
