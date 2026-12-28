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


def test_the_leaving_ship_s_water_sheets_lie_on_the_sea_and_not_on_her_hull():
    """BUG-5e1a7bb5: the file's three sheets (21 m by 5 m, `own`) stood upright, a net over her hull up to the deck windows and across
    the pier. They lie flat on the water; the ring of the wave (a mesh) and the puffs stay as the file says."""
    sheet, wave, puff = {'draw': 'own'}, {'draw': 'own', 'mesh': {}}, {}
    for e in (sheet, wave, puff):
        made_effects.lie_on_the_sea('ev0440_WaterSplash', e)
    assert (sheet, wave, puff) == ({'draw': 'flat'}, {'draw': 'own', 'mesh': {}}, {})
    other = {'draw': 'own'}
    made_effects.lie_on_the_sea('yuge01', other)
    assert other == {'draw': 'own'}
