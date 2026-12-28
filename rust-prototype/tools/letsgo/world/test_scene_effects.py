"""The effects a scene plays (no zone places them): made into effects.json with the zones' own."""
import json

from world import made_effects


def test_the_leaving_ship_s_smoke_and_water_are_made_with_the_zones_effects(tmp_path):
    zones = tmp_path / 'zones'
    zones.mkdir()
    (zones / 'a.json').write_text(json.dumps({'effects': [{'name': 'fx', 'file': 'bin/a.ptcl'}]}), encoding='utf-8')
    got = made_effects.all_effects(str(tmp_path))
    assert got == {'fx': 'bin/a.ptcl', 'ev0440_ShipSmoke': 'bin/demo/res/effect/ev0440_ship/particle/ev0440_ShipSmoke.ptcl',
                   'ev0440_WaterSplash': 'bin/demo/res/effect/ev0440_ship/particle/ev0440_WaterSplash.ptcl'}


def test_the_leaving_ship_s_water_sheets_stay_in_her_hull_and_her_wave_lies_on_the_sea():
    """BUG-5e1a7bb5: the file's three sheets (21 m by 5 m, `own`) stand inside her hull, which hides them; widened out of it they were a
    net up to her deck windows, and laid flat they would be a net on the sea Let's Go does not show. The wave's flat ring stood half a
    cell over the sea, its streaks across the pier's paving: it lies at the water's height, as the puffs do."""
    sheet, wave, puff = {'draw': 'own'}, {'draw': 'own', 'mesh': {}, 'path': [[0, 1000.0, -40.0, 0.0]]}, {'path': [[0, 2100.0, -90.0, 0.0]]}
    for e in (sheet, wave, puff):
        made_effects.hid_in_her_hull('ev0440_WaterSplash', e)
    assert sheet == {'draw': 'none'}
    assert wave['path'] == [[0, 1000.0, -90.0, 0.0]] and puff['path'] == [[0, 2100.0, -90.0, 0.0]]
    other = {'draw': 'own'}
    made_effects.hid_in_her_hull('yuge01', other)
    assert other == {'draw': 'own'}
