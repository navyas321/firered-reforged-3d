"""The effects a scene plays (no zone places them): made into effects.json with the zones' own."""
import json
import os

import pytest
from PIL import Image

import game_files
from moves import made
from world import made_effects

ROMFS = game_files.named('FIRERED_LG_ROMFS')


def test_the_leaving_ship_s_smoke_and_water_are_made_with_the_zones_effects(tmp_path):
    zones = tmp_path / 'zones'
    zones.mkdir()
    (zones / 'a.json').write_text(json.dumps({'effects': [{'name': 'fx', 'file': 'bin/a.ptcl'}]}), encoding='utf-8')
    got = made_effects.all_effects(str(tmp_path))
    # a scene effect of its own joined the list: Let's Go's walking dust (test_field_walk_dust_made.py)
    assert got == {'fx': 'bin/a.ptcl', 'ef_chara_walk_soil_smoke': 'bin/field/effect/particle/chara_walk_soil/ef_chara_walk_soil_smoke.ptcl',
                   'ev0440_ShipSmoke': 'bin/demo/res/effect/ev0440_ship/particle/ev0440_ShipSmoke.ptcl',
                   'ev0440_TickerTape01': 'bin/demo/res/effect/ev0440_ship/particle/ev0440_TickerTape01.ptcl',
                   'ev0440_WaterSplash': 'bin/demo/res/effect/ev0440_ship/particle/ev0440_WaterSplash.ptcl'}


@pytest.mark.skipif(not os.path.isdir(os.path.join(ROMFS, 'bin', 'demo')), reason="Let's Go's files are not on this machine (set FIRERED_LG_ROMFS)")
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
        # (the gradient its program multiplies in, BUG-5e1a7bb5: whole at the card's lower edge, nothing at its upper)
        third = e['picture']['third']
        assert 'fxpt_0_mask003_sml_m' in third['file'] and e['places'][2]['turn'] == pytest.approx([0, 3.1416, 0], abs=1e-3), name
        assert e['rotation'] == pytest.approx(3.1416, abs=1e-3), name
        with Image.open(tmp_path / 'effects' / third['file']) as img:
            alpha = img.convert('RGBA').getchannel('A')
            w, h = alpha.size
            assert alpha.getpixel((w // 2, 0)) == 0 and alpha.getpixel((w // 2, h - 1)) > 250 and alpha.getpixel((w // 2, h // 4)) < 8, name
        assert made.edges(e, str(tmp_path / 'effects'))[3] == 0.0, name      # nothing at the border where v is 1
    assert by['water_R__Copy1']['direction'] == pytest.approx([1.0, 0.3, -0.2], abs=0.01) and by['water_R__Copy1']['tilt'] == pytest.approx([0, 1.5708, 0], abs=1e-3)
    assert by['water_L_']['direction'] == pytest.approx([1.0, 0.2, 0.5], abs=0.01)
    assert by['water_back']['direction'] == [1.0, 0.3, 0.0]
    assert 'mesh' in by['wave'] and by['wave']['loop'] is True and 'endless' not in by['wave'] and 'turn3' in by['wave']


def test_a_card_whose_program_adds_its_second_cover_is_kept_apart_though_nothing_slides(monkeypatch):
    """BUG-5e1a7bb5 (design/anne-mist-design-1231.md, 6): the S.S. ANNE's mist and splashes add their pictures' covers, and wore
    the first alone, a quarter of Let's Go's. Only whole pictures whose first two tile: a mist drawn mirrored and a sheet of cells
    are baked as they were."""
    asked = []
    monkeypatch.setattr(made, '_apart_one', lambda name, e, told, infos, out_dir: asked.append(name) or {'apart': True})
    slot = lambda k, **more: {'slot': k, 'file': 'p%d' % k, 'picture': k, 'cells': 1, 'wrap': ['repeat', 'repeat'], 'repeat': [1, 1], **more}
    read = {'said': {'_AlphaTexture1BlendType': 1}}
    apart = lambda slots, read=read: made_effects.laid_apart(made, 'a', {'picture': {}}, read, slots, {}, 'out')
    assert apart([slot(0), slot(1)]) == {'apart': True}
    assert apart([slot(0), slot(1), slot(2, wrap=['clamp', 'clamp'])]) == {'apart': True}
    assert apart([slot(0, wrap=['mirror', 'mirror']), slot(1, wrap=['mirror', 'mirror'])]) is None
    assert apart([slot(0, cells=8), slot(1)]) is None
    assert apart([slot(0), slot(1)], {'said': {}}) is None and len(asked) == 2


@pytest.mark.skipif(not os.path.isdir(os.path.join(ROMFS, 'bin', 'demo')), reason="Let's Go's files are not on this machine (set FIRERED_LG_ROMFS)")
def test_the_leaving_ship_s_mist_and_splashes_wear_all_their_pictures(tmp_path):
    (tmp_path / 'zones').mkdir()
    made_effects.make(ROMFS, str(tmp_path), log=lambda line: None)
    told = json.loads((tmp_path / 'effects.json').read_text(encoding='utf-8'))
    assert not told['not_made']
    by = {e['name']: e for e in told['effects']['ev0440_WaterSplash']['emitters']}
    for name, second in (('water_moya', 'smoke005'), ('water_R__Copy1', 'smoke005'), ('water_back', 'smoke005'), ('water_L_', 'smoke005')):
        picture = by[name]['picture']
        assert second in picture['second']['file'] and picture['second']['join'] == 'add', name
    assert 'third' in by['water_back']['picture'] and 'third' in by['water_L_']['picture']
    assert told['effects']['ev0440_TickerTape01']['emitters']


def test_no_step_of_the_maker_turns_a_part_by_its_effects_name():
    assert not hasattr(made_effects, 'lie_on_the_sea')
