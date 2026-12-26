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
