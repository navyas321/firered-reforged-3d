"""A waterfall is Let's Go's own: its cave water's falling sheet, laid over FireRed's fall cells."""
import glob
import json
import os

import pytest
from PIL import Image

from world import made_effects
import made_ice
import make_zone
import import_letsgo_world
import bdsp_unity
from moves import bd_particles


def _zone():
    """Cape Brink's fall in small: three cells wide and three long, from water at 3.0 down to water at 1.5."""
    return dict(zone='isle', kind='town', cells=['~~~~~', '.....', '.....', '.....', '~~~~~'], floor=['ggggg', ' aaa ', ' aaa ', ' aaa ', 'ggggg'],
                floor_kinds={'g': 'grass', 'a': 'waterfall'}, heights=[[300] * 5, [331, 275, 275, 275, 331], [225] * 5, [175] * 5, [150] * 5])


def test_a_fall_s_row_says_where_it_tops_and_lands():
    """The block's two lines, from the water above (north edge) to the water below (south edge); nothing of the file is stretched."""
    rows = made_effects.falls_rows(_zone())
    assert [(r['name'], r['file'], r['at'], r['turn']) for r in rows] == [(made_effects.FALL, made_effects.FALL_FILE, [2.5, round(1.5 + made_effects.LIFT, 4), 2.5], 0.0)]
    assert (rows[0]['top'], rows[0]['foot'], rows[0]['wide'], rows[0]['scale']) == ([round(3.0 + made_effects.LIFT, 4), 1.0], [round(1.5 + made_effects.LIFT, 4), 4.0], 3, [1, 1, 1])
    assert made_effects.falls_rows(dict(_zone(), floor=['ggggg'] * 5)) == []


def test_a_fall_block_with_no_drop_gets_no_water_and_stops_nothing():
    """Icefall Cave's entrance: its fall lies on water level above and below, and the maker stopped every world run and Setup."""
    flat = dict(_zone(), heights=[[150] * 5 for _ in range(5)])
    assert made_effects.falls_rows(flat) == []


def test_a_zone_s_fall_is_added_once_and_its_other_effects_stay(tmp_path):
    os.makedirs(tmp_path / 'zones')
    zone = dict(_zone(), effects=[dict(name='ef_env_torch', file='t.ptcl', at=[0, 0, 0], turn=0.0, scale=[1, 1, 1])])
    (tmp_path / 'zones' / 'isle.json').write_text(json.dumps(zone))
    for _ in range(2):
        made_effects.add_falls(str(tmp_path))
    got = json.loads((tmp_path / 'zones' / 'isle.json').read_text())
    assert [e['name'] for e in got['effects']] == ['ef_env_torch', made_effects.FALL]
    assert made_effects.named(str(tmp_path))[made_effects.FALL] == made_effects.FALL_FILE


def test_the_slope_under_a_fall_is_dressed_as_a_pool_s_bed():
    # the ground under a fall was the wall's rock: seen as the fall itself. It is a bed under the water now, dressed as a pool's.
    chosen = {'ground': 'grass', 'wall': 'rock', 'lid': 'top'}
    assert make_zone.wear_of(chosen, 'waterfall') == 'grass'
    assert [make_zone.wear_of(chosen, role) for role in ('wall', 'pit', 'path', 'shore', 'pier')] == ['rock', 'rock', 'grass', None, 'grass']
    assert not hasattr(made_ice, 'falls'), 'no blue of ours'


def test_the_made_fall_holds_every_emitter_of_let_s_go_s_file():
    """The sheets, the foam, the floating rings and the ripple: the maker keeps what the file has."""
    names = ['basecolor', 'center', 'waterfall', 'float_tubu', 'hamon']
    got = made_effects.effect_of(made_effects.FALL, [dict(name=n) for n in names], [dict(set='ef_env_cave_water')] * len(names))
    assert [e['name'] for e in got['emitters']] == names and all(e['set'] == 'ef_env_cave_water' for e in got['emitters'])


def _sheet(name):
    """A sheet of the cave fall as the file gives it: its top (y 38.8) reads the picture's row 0, its foot row 1."""
    pos = [[-5.3, 38.8, -13.9], [5.3, 38.8, -13.9], [-5.3, 0.0, 13.9], [5.3, 0.0, 13.9]]
    uv = [[0.07, 0.0], [0.96, 0.0], [0.07, 1.0], [0.96, 1.0]]
    return dict(name=name, slide=[[0.7, 1.0, 0.0, 0.002]], mesh=dict(pos=pos, uv=uv, tris=[0, 2, 1, 1, 2, 3], alpha=[1.0, 0.0, 1.0, 0.0]))


def test_the_cave_fall_s_three_foot_emitters_stand_once_per_foot_cell():
    row = made_effects.falls_rows(_zone())[0]
    got = made_effects.foot_rows(row)
    assert [r['at'] for r in got] == [[x, round(1.5 + made_effects.LIFT, 4), 4.0] for x in (1.5, 2.5, 3.5)]
    assert {(r['name'], r['file']) for r in got} == {(made_effects.FALL_FOOT, made_effects.FALL_FILE)}
    records = [_sheet('basecolor'), dict(name='waterfall'), dict(name='float_tubu'), dict(name='hamon')]
    assert [e['name'] for e in made_effects.foot_of(records)] == ['waterfall', 'float_tubu', 'hamon']


class _Object:
    def __init__(self, path_id, tree):
        self.path_id, self.tree = path_id, tree


def _field_bundle(monkeypatch):
    """Diamond's outdoor fall in small: a root, its sheet and its splash (0.4 out from it), the sheet with its scroll."""
    go = lambda n: {'m_PathID': n}
    spot = lambda g, father, z: dict(m_GameObject=go(g), m_Father={'m_PathID': father}, m_LocalPosition=dict(x=0.0, y=0.0, z=z),
                                     m_LocalRotation=dict(x=0.0, y=0.0, z=0.0, w=1.0), m_LocalScale=dict(x=1.0, y=1.0, z=1.0))
    held = {'GameObject': [_Object(1, dict(m_Name='root')), _Object(2, dict(m_Name='base')), _Object(3, dict(m_Name='splash'))],
            'Transform': [_Object(11, spot(1, 0, 0.0)), _Object(12, spot(2, 11, 0.0)), _Object(13, spot(3, 11, -0.4))],
            'MonoBehaviour': [_Object(21, dict(m_GameObject=go(2), _UvScroll0=[dict(x=0.0, y=1.5), dict(x=0.0, y=-0.5)],
                                               _UvScroll1=[dict(x=0.1, y=0.0), dict(x=0.0, y=-3.0)]))]}

    class Bundles:
        def __init__(self, files):
            pass

        def of_type(self, name):
            return held.get(name, [])

        def typetree(self, o):
            return o.tree

    monkeypatch.setattr(bdsp_unity, 'Bundles', Bundles)
    mesh = dict(pos=[[-1.5, -2.375, 0.0], [1.5, 2.375, 0.0]])
    monkeypatch.setattr(bd_particles, 'read', lambda data, shared=(), images=None, grids=None, colour=False: [dict(name='base', blend='over', mesh=mesh), dict(name='splash', blend='over')])


def test_a_field_prefab_s_parts_say_their_mesh_their_place_their_blend_and_their_scroll(monkeypatch):
    _field_bundle(monkeypatch)
    base, splash = bd_particles.field(b'prefab')
    assert (base['name'], base['blend'], base['at']) == ('base', 'over', [0.0, 0.0, 0.0])
    assert [(min(c), max(c)) for c in zip(*base['mesh']['pos'])] == [(-1.5, 1.5), (-2.375, 2.375), (0.0, 0.0)]
    assert base['scroll'] == [[[0.0, 1.5], [0.0, -0.5]], [[0.1, 0.0], [0.0, -3.0]]]
    assert splash['at'] == [0.0, 0.0, -0.4] and 'scroll' not in splash


def _diamond():
    """Diamond's parts in small, as `bd_particles.field` says them (mesh units: a hundredth of a cell; its sheet stands upright)."""
    quad = lambda x0, x1, y0, y1, z0, z1: dict(pos=[[x0, y0, z0], [x1, y0, z0], [x0, y1, z1], [x1, y1, z1]], uv=[[0, 0]] * 4, tris=[0, 1, 2, 1, 3, 2], alpha=[1.0] * 4)
    scroll = [[[0.0, 0.0], [0.0, 1.5]], [[0.0, 0.1], [0.0, -3.0]]]
    return [dict(name='base', draw='mesh', at=[0, 0, 0], scroll=scroll, mesh=quad(-150, 150, -237.5, 237.5, 0, 0)),
            dict(name='edge', draw='mesh', at=[0, 0, 0], mesh=quad(-150, 150, -58, 0, 0, 68)),
            dict(name='wave', draw='mesh', at=[0, 0, 0], mesh=quad(-150, 150, 0, 0, 0, 227)),
            dict(name='splash', at=[0, 0, -0.4]), dict(name='mist', at=[0, 0, 0])]


def _box(e):
    return [(min(c), max(c)) for c in zip(*e['mesh']['pos'])]


def test_diamond_s_sheet_is_laid_from_the_top_line_to_the_foot_line_and_runs_down():
    base = made_effects.diamond_over(_diamond(), 3, 1.5, 3)[0]
    assert _box(base) == [(-150.0, 150.0), (0.0, 150.0), (-150.0, 150.0)]
    assert {(round(y), round(z)) for _, y, z in base['mesh']['pos']} == {(0, 150), (150, -150)}
    (across, down, u, v), = base['slide']
    assert (across, down, u) == (1.0, 1.0, 0.0) and v == round(3.0 / 60, 4), 'the fastest of its scrolls, toward the foot'


def test_diamond_s_lip_and_foot_wave_keep_their_own_size_and_go_to_their_lines():
    got = {e['name']: e for e in made_effects.diamond_over(_diamond(), 3, 1.5, 3)}
    assert _box(got['edge']) == [(-150.0, 150.0), (92.0, 150.0), (-150.0, -82.0)], 'on the top line, unscaled'
    assert _box(got['wave']) == [(-150.0, 150.0), (0.0, 0.0), (150.0, 377.0)], 'level on the lower water from the foot line'
    assert got['splash']['path'] == [[0, 0.0, 0.0, 190.0]] and got['mist']['path'] == [[0, 0.0, 0.0, 150.0]]


def test_a_wider_fall_is_diamond_s_sheet_more_than_once():
    got = [e for e in made_effects.diamond_over(_diamond(), 7, 1.5, 3) if e['name'] == 'base']
    assert [_box(e)[0] for e in got] == [(-350.0, 0.0), (0.0, 350.0)]


def test_diamond_s_particles_are_told_at_the_world_s_sixty_frames_a_second():
    """Its file counts 30 a second (moves/FORM.md `rate`): what counts frames is doubled, what moves by the frame halved, a fall by the
    frame each frame quartered, a share kept each frame rooted; sizes, shares over a life and counts stay."""
    e = dict(name='splash', delay=3, duration=30, every=4, life=30, more_bursts=[[10, 2.0]], path=[[0, 1.0, 2.0, 3.0], [6, 1.0, 2.0, 3.0]],
             speed=4.0, velocity=[2.0, 0.0, 0.0], spin=0.2, rate=1.0, fall=[0.0, -4.0, 0.0], drag=0.81, count=4.0, size=[200.0] * 3, alpha=[[0.0, 1.0]])
    got = made_effects.at_rate(e, 30)
    assert [got[k] for k in ('delay', 'duration', 'every', 'life', 'more_bursts')] == [6, 60, 8, 60, [[20, 2.0]]]
    assert got['path'] == [[0, 1.0, 2.0, 3.0], [12, 1.0, 2.0, 3.0]]
    assert (got['speed'], got['velocity'], got['spin'], got['rate'], got['fall'], got['drag']) == (2.0, [1.0, 0.0, 0.0], 0.1, 0.5, [0.0, -1.0, 0.0], 0.9)
    assert (got['count'], got['size'], got['alpha']) == (4.0, [200.0] * 3, [[0.0, 1.0]]) and e['life'] == 30
    assert made_effects.at_rate(e, 60) == e
    splash = next(p for p in made_effects.diamond_over([dict(e, at=[0, 0, 0])], 3, 1.5, 3) if p['name'] == 'splash')
    assert splash['life'] == 60


def _world(tmp_path):
    os.makedirs(tmp_path / 'zones')
    (tmp_path / 'zones' / 'isle.json').write_text(json.dumps(dict(_zone(), effects=[])))
    made_effects.add_falls(str(tmp_path))
    records = [_sheet('basecolor'), _sheet('center'), dict(name='waterfall'), dict(name='float_tubu'), dict(name='hamon')]
    return {made_effects.FALL: dict(emitters=records)}


def _rows(tmp_path):
    return json.loads((tmp_path / 'zones' / 'isle.json').read_text())['effects']


def test_where_diamond_is_at_hand_the_fall_is_diamond_s_and_the_old_name_is_nowhere(tmp_path):
    effects = _world(tmp_path)
    for _ in range(2):
        made_effects.falls_table(str(tmp_path), effects, _diamond())
    name = 'ef_f_bg_waterfall_01_3_1.5_3'
    assert [r['name'] for r in _rows(tmp_path)] == [name] and list(effects) == [name]
    assert [e['name'] for e in effects[name]['emitters']] == ['base', 'edge', 'wave', 'splash', 'mist']


def test_let_s_go_s_branch_lays_no_thread_sheet_on_a_fall(tmp_path):
    effects = _world(tmp_path)
    made_effects.falls_table(str(tmp_path), effects, None)
    foot = made_effects.FALL_FOOT
    assert [r['name'] for r in _rows(tmp_path)] == [foot] * 3 and list(effects) == [foot]
    assert [e['name'] for e in effects[foot]['emitters']] == ['waterfall', 'float_tubu', 'hamon']


def test_the_fall_step_without_diamond_ends_with_foot_rows_alone_and_changes_nothing_the_second_time(tmp_path):
    first = _world(tmp_path)
    records = dict(first[made_effects.FALL])
    made_effects.falls_table(str(tmp_path), first, None)
    once, said = _rows(tmp_path), dict(first)
    made_effects.add_falls(str(tmp_path))
    assert [r['name'] for r in _rows(tmp_path)] == [made_effects.FALL], 'a second make starts from the fall cells again'
    again = {made_effects.FALL: records}
    made_effects.falls_table(str(tmp_path), again, None)
    assert _rows(tmp_path) == once and again == said
    assert all(r['scale'] == [1, 1, 1] for r in once)


def test_the_world_s_effects_take_diamond_s_fall_with_its_pictures(tmp_path, monkeypatch):
    effects = _world(tmp_path)
    (tmp_path / 'effects.json').write_text(json.dumps(dict(effects=effects, not_made=[])))
    part = dict(_diamond()[0], texture='sheet', linear=True)

    def field(data, shared=(), images=None):
        assert (data, shared) == (b'prefab', [b'common'])
        images['sheet'] = Image.new('RGBA', (4, 4))
        return [dict(part)]

    monkeypatch.setattr(bd_particles, 'field', field)
    made_effects.falls(str(tmp_path), (b'prefab', [b'common']))
    got = json.loads((tmp_path / 'effects.json').read_text())
    (name, effect), = got['effects'].items()
    assert name.startswith(made_effects.DIAMOND) and got['not_made'] == []
    assert effect['emitters'][0]['picture'] == dict(file='made/pictures/bd-sheet.png', across=1, down=1, frames=1, linear=True)
    assert (tmp_path / 'effects' / 'made' / 'pictures' / 'bd-sheet.png').is_file()


def test_diamond_s_fall_is_read_from_the_unpacked_files_where_the_player_has_them(tmp_path):
    at = tmp_path / 'Data' / 'StreamingAssets' / 'AssetAssistant' / 'Effects'
    os.makedirs(at / 'effect' / 'prefab' / 'field')
    (at / 'effect' / 'prefab' / 'field' / 'ef_f_bg_waterfall_01').write_bytes(b'prefab')
    (at / 'fxparticle').write_bytes(b'common')
    assert import_letsgo_world.diamond_fall(str(tmp_path), str(tmp_path / 'work'), print) == (b'prefab', [b'common'])
    assert import_letsgo_world.diamond_fall(str(tmp_path / 'none'), str(tmp_path / 'work'), print) is None


def test_a_level_fall_block_is_said_and_every_zone_s_falls_are_still_written(tmp_path):
    """The step Setup runs, to its end: the level place first by name, so the places after it are reached only if it goes on."""
    (tmp_path / 'zones').mkdir()
    flat = dict(_zone(), zone='a_flat', heights=[[150] * 5 for _ in range(5)])
    for zone in (flat, dict(_zone(), zone='b_fall')):
        (tmp_path / 'zones' / (zone['zone'] + '.json')).write_text(json.dumps(zone))
    said = []
    made_effects.add_falls(str(tmp_path), said.append)
    read = lambda name: json.loads((tmp_path / 'zones' / (name + '.json')).read_text()).get('effects', [])
    assert read('a_flat') == [] and [r['name'] for r in read('b_fall')] == [made_effects.FALL]
    assert len(said) == 1 and 'a_flat' in said[0] and '(1, 1)' in said[0], said


@pytest.mark.skipif(not os.environ.get('FIRERED_MADE_WORLD'), reason='set FIRERED_MADE_WORLD to a made world')
def test_no_made_zone_stops_the_maker_at_its_falls():
    top = os.path.join(os.environ['FIRERED_MADE_WORLD'], 'zones')
    names = [f for f in sorted(os.listdir(top)) if f.endswith('.json')]
    assert names
    for f in names:
        with open(os.path.join(top, f), encoding='utf-8') as fh:
            made_effects.falls_rows(json.load(fh), lambda line: None)


def test_the_fall_step_runs_to_its_end_and_a_zone_with_no_water_material_keeps_its_ground(tmp_path, monkeypatch):
    """The water step and the effect step over a fall between two pools, a fall out of the rock and a fall whose kind of water cannot be
    had: sheet over the first two, one line for the third, and nothing stops the maker."""
    from world.test_made_water import sea
    (tmp_path / 'sea').mkdir()
    (tmp_path / 'bad').mkdir()
    good = sea(tmp_path / 'sea', [('sea_com2', 'FieldWaterShader01'), ('wave_com', 'FieldWaterShader02')])
    bad = sea(tmp_path / 'bad', [('rock', 'FieldRockShader')])
    kinds = {json.dumps({'pack': 'area02/sea_00'}, sort_keys=True): good, json.dumps({'room': 'f/r020d0104_1'}, sort_keys=True): bad}
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: kinds[json.dumps(source, sort_keys=True)])
    monkeypatch.setattr(make_zone, 'kind_dress', lambda *a: None)
    monkeypatch.setattr(make_zone.source_, 'locate', lambda romfs, name: ('f', {'room': 'f/' + name}))
    lifted = dict(kind='cave', origin=[0, 0], cells=['~~~', '...', '~~~'], floor=['ggg', 'aaa', 'ggg'], floor_kinds={'g': 'ground', 'a': 'waterfall'},
                  heights=[[300] * 3, [275] * 3, [250] * 3])
    rocked = dict(kind='cave', origin=[0, 0], cells=['###', '###', '...'], floor=['   ', '   ', 'ggg'], floor_kinds={'g': 'ground'}, fall_shut=[[1, 1]],
                  heights=[[200] * 3, [175] * 3, [150] * 3])
    (tmp_path / 'zones').mkdir()
    for name, zone in (('lifted', lifted), ('rocked', rocked), ('dry', dict(lifted, water_kind='poolice'))):
        (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(dict(zone, zone=name, width=3, height=3)))
    said = []
    make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=said.append)
    made_effects.add_falls(str(tmp_path), said.append)
    for name, over in (('lifted', (0.0, 3.0)), ('rocked', None)):
        model = json.loads((tmp_path / 'models' / (name + '.json')).read_text())
        assert model['water'] == 1, (name, said)
    assert 'water' not in json.loads((tmp_path / 'models' / 'dry.json').read_text())
    assert len([line for line in said if 'the water of dry is not made' in line]) == 1, said
    assert json.loads((tmp_path / 'zones' / 'rocked.json').read_text())['effects'], 'the effect step ran too'


def test_diamond_s_cards_stand_at_their_own_place_across_and_over_the_foot():
    part = dict(name='splash', at=[1.2, 0.3, -0.5])
    for wide, across in ((3, 1.0), (4, 4 / 3)):
        got, = made_effects.diamond_over([part], wide, 1.5, 3)
        assert got['path'] == [[0, round(120 * across, 4), 30.0, round(150 + 50 * across, 4)]]


def test_the_fall_step_with_diamond_ends_with_cards_alone_over_the_running_water(tmp_path, monkeypatch, capsys):
    """Through `falls`, the function the maker calls, over made-up bundles: two masked meshes and two cards."""
    from types import SimpleNamespace
    obj = lambda i, tree: SimpleNamespace(path_id=i, tree=tree)
    names = ('base', 'edge', 'splash', 'mist')
    envs = [['_Texture0', dict(m_Texture=dict(m_PathID=1, name='ef_wavemask_05'))]]
    held = {'GameObject': [obj(i, dict(m_Name=n)) for i, n in enumerate(names, 2)], 'Transform': [],
            'ParticleSystemRenderer': [obj(10 + i, dict(m_GameObject={'m_PathID': i}, m_RenderMode=4 if i < 4 else 0, m_Materials=['worn'] if i < 4 else []))
                                       for i in range(2, 6)],
            'ParticleSystem': [obj(20 + i, dict(m_GameObject={'m_PathID': i})) for i in range(2, 6)]}
    worn = obj(30, dict(m_SavedProperties=dict(m_TexEnvs=envs)))

    class Bundles:
        def __init__(self, files):
            pass

        def of_type(self, kind):
            return held.get(kind, [])

        def typetree(self, o):
            return o.tree

        def ref(self, holder, pointer):
            return worn if pointer == 'worn' else SimpleNamespace(read=lambda: SimpleNamespace(m_Name=pointer['name']))

    monkeypatch.setattr(bdsp_unity, 'Bundles', Bundles)
    monkeypatch.setattr(bd_particles, 'emitter', lambda name, t, *rest: {'name': name})
    monkeypatch.setattr(bd_particles, 'fires', lambda made: True)
    monkeypatch.setattr(bd_particles, 'children', lambda systems: [made for _i, _t, made in systems])
    (tmp_path / 'effects.json').write_text(json.dumps(dict(effects=_world(tmp_path), not_made=[])))
    made_effects.falls(str(tmp_path), (b'prefab', []))
    name = 'ef_f_bg_waterfall_01_3_1.5_3'
    assert [r['name'] for r in _rows(tmp_path)] == [name]
    effects = json.loads((tmp_path / 'effects.json').read_text())['effects']
    assert list(effects) == [name] and [e['name'] for e in effects[name]['emitters']] == ['splash', 'mist']
    assert capsys.readouterr().out.count('left out') == 2
    before = {p: p.read_bytes() for p in (tmp_path / 'effects.json', tmp_path / 'zones' / 'isle.json')}
    made_effects.falls(str(tmp_path), (b'prefab', []))
    assert {p: p.read_bytes() for p in before} == before


def test_a_diamond_card_flies_the_way_it_is_placed():
    """Its place was mirrored south of the foot and its flight was not: the Spa's mist flew out over the walker (BUG-5e1a7bcc)."""
    got, = made_effects.diamond_over([dict(name='mist', at=[0, 0, -0.4], velocity=[0.0, 1.0, 2.0], fall=[0.0, 0.4, 0.8])], 3, 1.5, 3)
    assert got['path'][0][3] == 190
    assert got['velocity'] == [0.0, 0.5, -1.0] and got['fall'] == [0.0, 0.1, -0.2]


def test_a_fall_s_cards_take_the_fall_s_own_measure():
    """A 3-wide fall's splash stood on the Spa's 2-wide falls, two cells high and out into the rock (BUG-5e1a7bcc)."""
    part = dict(name='splash', at=[0, 0, -0.4], size=[200.0] * 3, radius=[60.0] * 3, position_random=20.0, speed=2.0, velocity=[0.0, 10.0, 0.0],
                radial=4.0, fall=[0.0, -4.0, 0.0], soft=0.25, pivot=[0, 0, -0.3], life=60, count=4, alpha=[[0, 1.0]])
    three, = made_effects.diamond_over([part], 3, 1.5, 3)
    two, = made_effects.diamond_over([part], 2, 1.5, 3)
    lengths = ('size', 'radius', 'position_random', 'speed', 'velocity', 'radial', 'fall', 'soft')
    for key in lengths:
        want = [x * 2 / 3 for x in three[key]] if isinstance(three[key], list) else three[key] * 2 / 3
        assert two[key] == pytest.approx(want, abs=1e-3), key
    assert two['path'][0][3] == pytest.approx(150 + 26.6667, abs=1e-3)
    assert [two[k] for k in ('pivot', 'life', 'count', 'alpha')] == [three[k] for k in ('pivot', 'life', 'count', 'alpha')]


def test_a_fall_s_card_is_not_drawn_through():
    """Drawn with no depth test it lay over RED; the rim share keeps the banks from cutting it (BUG-5e1a7bcc)."""
    card, mesh = made_effects.diamond_over([dict(name='mist', at=[0, 0, 0], through=True),
                                            dict(name='edge', through=True, mesh=dict(pos=[[0, 0, 0]]))], 3, 1.5, 3)
    assert 'through' not in card and mesh['through'] is True


def test_a_fall_s_row_says_the_water_it_lands_in(tmp_path):
    """The foam is held to the fall's own water (BUG-5e1a7bcc)."""
    cells = ['########', '........', '........', '........', '#......#', '#......#', '#......#', '########']
    floor = ['        ', '   aa   ', '   aa   ', '   aa   ', '        ', '        ', '        ', '        ']
    spa = dict(zone='spa', kind='cave', cells=cells, floor=floor, floor_kinds={'a': 'waterfall'}, pools=[[x, z] for x in (2, 3, 4) for z in (4, 5)],
               heights=[[0] * 8, [125] * 8, [75] * 8, [25] * 8, [0] * 8, [0] * 8, [0] * 8, [0] * 8])
    row, = made_effects.falls_rows(spa)
    assert row['water'] == dict(fall=[3, 5], pool=[2, 5], z=[3.0, 4, 6], level=row['foot'][0] - made_effects.LIFT, high=1.0)
    wide, = made_effects.falls_rows(_zone())
    assert wide['water']['pool'] == [0, 5] and wide['water']['z'] == [2.5, 4, 5] and wide['water']['high'] == 1.5
    dry, = made_effects.falls_rows(dict(_zone(), cells=['~~~~~', '.....', '.....', '.....', '.....']))
    assert 'water' not in dry
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'dry.json').write_text(json.dumps(dict(zone='dry', effects=[dry])))
    effects = {}
    made_effects.falls_table(str(tmp_path), effects, [dict(name='mist', at=[0, 0, 0]), dict(name='edge', mesh=dict(pos=[[0, 0, 0]]))])
    had, = json.loads((tmp_path / 'zones' / 'dry.json').read_text())['effects']
    assert [e['name'] for e in effects[had['name']]['emitters']] == ['edge']


def test_the_fall_step_with_diamond_keeps_the_water_on_its_row_and_changes_nothing_twice(tmp_path):
    os.makedirs(tmp_path / 'zones')
    path = tmp_path / 'zones' / 'isle.json'
    path.write_text(json.dumps(_zone()))
    made_effects.add_falls(str(tmp_path))
    effects = {}
    made_effects.falls_table(str(tmp_path), effects, [dict(name='mist', at=[0, 0, -0.4], through=True)])
    had = path.read_text()
    row, = json.loads(had)['effects']
    assert row['water']['pool'] == [0, 5] and not any('through' in e for rows in effects.values() for e in rows['emitters'])
    made_effects.falls_table(str(tmp_path), effects, [dict(name='mist', at=[0, 0, -0.4])])
    assert path.read_text() == had


@pytest.mark.skipif(not os.environ.get('FIRERED_MADE_WORLD'), reason='no made world named')
def test_every_made_fall_s_water_box_holds_its_own_water_alone():
    for f in glob.glob(os.path.join(os.environ['FIRERED_MADE_WORLD'], 'zones', '*.json')):
        with open(f, encoding='utf-8') as fh:
            zone = json.load(fh)
        cells, pools = zone.get('cells', []), {tuple(c) for c in zone.get('pools', ())}
        for row in made_effects.falls_rows(zone, log=lambda m: None):
            w = row.get('water')
            if not w:
                continue
            for x in range(*w['pool']):
                for z in range(w['z'][1], w['z'][2]):
                    assert (x, z) in pools or cells[z][x] == '~', (f, x, z)
