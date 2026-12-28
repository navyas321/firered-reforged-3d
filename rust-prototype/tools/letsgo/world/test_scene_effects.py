"""The effects a scene plays (no zone places them): made into effects.json with the zones' own."""
import json
import os

import pytest

from world import made_effects

ROMFS = os.environ.get('LETSGO_ROMFS') or r'C:\Users\navya\Downloads\workspace\firered-build\lg-work\romfs'


def test_the_leaving_ship_s_smoke_and_water_are_made_with_the_zones_effects(tmp_path):
    zones = tmp_path / 'zones'
    zones.mkdir()
    (zones / 'a.json').write_text(json.dumps({'effects': [{'name': 'fx', 'file': 'bin/a.ptcl'}]}), encoding='utf-8')
    got = made_effects.all_effects(str(tmp_path))
    assert got == {'fx': 'bin/a.ptcl', 'ev0440_ShipSmoke': 'bin/demo/res/effect/ev0440_ship/particle/ev0440_ShipSmoke.ptcl',
                   'ev0440_WaterSplash': 'bin/demo/res/effect/ev0440_ship/particle/ev0440_WaterSplash.ptcl'}


@pytest.mark.skipif(not os.path.isdir(os.path.join(ROMFS, 'bin', 'demo')), reason="Let's Go's files are not on this machine (set LETSGO_ROMFS)")
def test_the_leaving_ship_s_water_is_made_as_its_file_stands_it(tmp_path):
    """The whole step on the real file: her three sheets lean and never die, her spray flies astern, the ring goes on as before."""
    (tmp_path / 'zones').mkdir()
    made_effects.make(ROMFS, str(tmp_path), log=lambda line: None)
    told = json.loads((tmp_path / 'effects.json').read_text(encoding='utf-8'))
    assert not told['not_made']
    by = {e['name']: e for e in told['effects']['ev0440_WaterSplash']['emitters']}
    for name, plane in (('teri_R', [-0.6109, 0, 0]), ('teri_L', [0.6109, 0, 0]), ('teri_Back', [0.6632, 1.5708, 0])):
        e = by[name]
        assert (e['draw'], e['endless'], 'loop' in e) == ('own', True, False), name
        assert e['plane'] == pytest.approx(plane, abs=1e-3), name
        assert 'turn3' not in e, name      # her emitter's turn is said once, by `plane`
    assert by['water_R__Copy1']['direction'] == pytest.approx([1.0, 0.3, -0.2], abs=0.01) and by['water_R__Copy1']['tilt'] == pytest.approx([0, 1.5708, 0], abs=1e-3)
    assert by['water_L_']['direction'] == pytest.approx([1.0, 0.2, 0.5], abs=0.01)
    assert by['water_back']['direction'] == [1.0, 0.3, 0.0]
    assert 'mesh' in by['wave'] and by['wave']['loop'] is True and 'endless' not in by['wave'] and 'turn3' in by['wave']


def test_no_step_of_the_maker_turns_a_part_by_its_effects_name():
    assert not hasattr(made_effects, 'lie_on_the_sea')
