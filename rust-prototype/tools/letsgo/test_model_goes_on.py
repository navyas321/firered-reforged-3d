"""D-1454: a stopped Setup's models are taken up by the next run: a model whose record and files agree is not made again, a half-written one
is. Each importer is run whole (its main) on made-up files; only the converters that read Let's Go's formats are stood in for."""
import json
import os

import pytest

import import_letsgo_balls as balls
import import_letsgo_effects as effects
import import_letsgo_items as items
import import_letsgo_pokemon as pokemon
import import_letsgo_things as things
import import_letsgo_trainers as people


class Stop(BaseException):
    """The stopped run: not an Exception, so no importer takes it for one bad pack."""


class Converter:
    """Stands in for a converter: writes a file whose bytes follow from what it was asked, and stops the run at the `stop_at`th call."""

    def __init__(self, stop_at=None):
        self.made, self.stop_at = [], stop_at

    def write(self, path, data):
        if len(self.made) + 1 == self.stop_at:
            with open(path, 'wb') as f:
                f.write(data[:2])      # half written
            raise Stop()
        with open(path, 'wb') as f:
            f.write(data)
        self.made.append(os.path.basename(path))


@pytest.fixture(autouse=True)
def goes_on_one_core(monkeypatch):
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    monkeypatch.setenv('FR3D_IMPORT_WORKERS', '1')


def manifest(models):
    with open(os.path.join(models, 'slice-models.json'), encoding='utf-8') as f:
        return json.load(f)


def cut_short(path):
    with open(path, 'r+b') as f:
        f.truncate(1)


# ---------------------------------------------------------------- Pokemon

def pokemon_world(monkeypatch, root, stop_at=None):
    conv = Converter(stop_at)

    def convert(pack, out, shiny_out=None, **kw):
        conv.write(out, ('%s plain' % os.path.basename(pack)).encode())
        conv.write(shiny_out, ('%s shiny' % os.path.basename(pack)).encode())
        return dict(clips=['Idle', 'Walk', 'Run'], height=1.0, native_m=1.0, idle_s=1.0, lift_m=0.0, float_m=None, check_m=0.0,
                    hidden=[], unraised_m=0.0, walk_low_m=0.0, field_low_m=0.0, walk_touch_m=0.0, portrait=None, envelope=None,
                    native_speed={}, scale=0.01)

    monkeypatch.setattr(pokemon, '__file__', str(root / 'tools' / 'letsgo' / 'x.py'))
    monkeypatch.setattr(pokemon, 'kinds', lambda r: [dict(key=k, dex=i + 1, height_m=1.0, weight_kg=1.0, base_speed=50)
                                                     for i, k in enumerate(['aa', 'bb', 'cc'])])
    monkeypatch.setattr(pokemon, 'mega_kinds', lambda romfs, base: [])
    monkeypatch.setattr(pokemon, 'form_kinds', lambda romfs: [])
    monkeypatch.setattr(pokemon, 'clips_for', lambda pack, **kw: {'Idle': None})
    monkeypatch.setattr(pokemon, 'sleep_z', lambda romfs, models: False)
    monkeypatch.setattr(pokemon.gfpak, 'read', lambda pack: [])
    monkeypatch.setattr(pokemon.char2glb, 'convert', convert)
    monkeypatch.setattr(pokemon.stride_speed, 'import_fields', lambda dst, key, recorded=None: {})
    return conv


def test_an_updates_named_kinds_are_the_only_ones_made(tmp_path, monkeypatch):
    models = str(tmp_path / 'assets' / 'models')
    pokemon_world(monkeypatch, tmp_path)
    pokemon.main('romfs')
    for e in os.listdir(os.path.join(models, '.made')):      # Setup's copy of the game's models holds no records
        os.remove(os.path.join(models, '.made', e))
    again = pokemon_world(monkeypatch, tmp_path)
    monkeypatch.setenv('FR3D_LETSGO_POKEMON_KINDS', 'bb')
    pokemon.main('romfs')
    assert again.made == ['bb.glb.new', 'bb_shiny.glb.new']
    assert [e['key'] for e in manifest(models)] == ['aa', 'bb', 'cc'], 'the others keep their entries'


def test_a_stop_among_the_pokemon_makes_only_what_was_not_whole(tmp_path, monkeypatch):
    models = str(tmp_path / 'assets' / 'models')
    pokemon_world(monkeypatch, tmp_path, stop_at=4)      # aa and its shiny, bb; stopped in bb's shiny
    with pytest.raises(Stop):
        pokemon.main('romfs')
    again = pokemon_world(monkeypatch, tmp_path)
    pokemon.main('romfs')
    assert again.made == ['bb.glb.new', 'bb_shiny.glb.new', 'cc.glb.new', 'cc_shiny.glb.new']
    assert all(f.startswith('lg-') for f in os.listdir(os.path.join(models, '.made'))), "Setup tells Let's Go's records by their lg- (bd- is Brilliant Diamond's)"
    assert [(e['key'], e['shiny_file']) for e in manifest(models)] == [(k, 'models/%s/%s_shiny.glb' % (k, k)) for k in ('aa', 'bb', 'cc')]

    cut_short(os.path.join(models, 'aa', 'aa_shiny.glb'))      # a half-written file of a recorded kind: that kind is made again
    third = pokemon_world(monkeypatch, tmp_path)
    pokemon.main('romfs')
    assert third.made == ['aa.glb.new', 'aa_shiny.glb.new']


def test_without_the_word_to_go_on_every_pokemon_is_made(tmp_path, monkeypatch):
    monkeypatch.delenv('FR3D_LETSGO_GOES_ON')
    pokemon_world(monkeypatch, tmp_path)
    pokemon.main('romfs')
    again = pokemon_world(monkeypatch, tmp_path)
    pokemon.main('romfs')
    assert len(again.made) == 6 and not (tmp_path / 'assets' / 'models' / '.made').exists()


# ---------------------------------------------------------------- people, balls, things

def people_world(monkeypatch, root, stop_at=None):
    conv = Converter(stop_at)

    def convert(src, out, **kw):
        conv.write(out, os.path.basename(src).encode())
        return dict(clips=['Idle'], lift_m=0.0, native_speed={})

    table = root / 'people-models.json'
    table.write_text(json.dumps(dict(player=dict(key='red', pack='tr0001_00'), kinds={'a': {'pack': 'tr0002_00'}, 'b': {'pack': 'tr0003_00'}})))
    os.makedirs(root / 'assets' / 'models', exist_ok=True)
    listed = root / 'assets' / 'models' / 'slice-models.json'
    if not listed.exists():
        listed.write_text('[]')
    monkeypatch.setattr(people, 'ROOT', str(root))
    monkeypatch.setattr(people, 'TABLE', str(table))
    monkeypatch.setattr(people.gfpak, 'read', lambda pack: [])
    monkeypatch.setattr(people, 'battle_clips', lambda src, files=None: {})
    monkeypatch.setattr(people.char2glb, 'convert', convert)
    monkeypatch.setattr(people.stride_speed, 'import_fields', lambda dst, key, recorded=None: {})
    monkeypatch.setattr(balls, 'main', lambda romfs: 0)
    monkeypatch.setattr(things, 'main', lambda romfs: 0)
    return conv


def test_a_stop_among_the_people_makes_only_what_was_not_whole(tmp_path, monkeypatch):
    models = tmp_path / 'assets' / 'models'
    first = people_world(monkeypatch, tmp_path, stop_at=3)
    with pytest.raises(Stop):
        people.main('romfs')
    again = people_world(monkeypatch, tmp_path)
    people.main('romfs')
    assert len(first.made) == 2 and len(again.made) == 1 and not set(first.made) & set(again.made)
    assert sorted(e['key'] for e in manifest(str(models))) == ['red', 'tr0002_00', 'tr0003_00']

    cut_short(str(models / 'tr0002_00' / 'tr0002_00.glb'))
    third = people_world(monkeypatch, tmp_path)
    people.main('romfs')
    assert third.made == ['tr0002_00.glb.new']


def ball_world(monkeypatch, root, stop_at=None):
    conv = Converter(stop_at)

    def convert(src, out, **kw):
        conv.write(out, os.path.basename(src).encode())
        return dict(clips=['Idle'])

    romfs = root / 'romfs'
    os.makedirs(romfs / 'bin' / 'archive' / 'chara' / 'data' / 'ob', exist_ok=True)
    for _, pack in balls.BALLS[:3]:
        open(balls.pack_path(str(romfs), pack), 'wb').close()
    monkeypatch.setattr(balls, 'ROOT', str(root))
    monkeypatch.setattr(balls, 'BALLS', balls.BALLS[:3])
    monkeypatch.setattr(balls, 'ball_clips', lambda poke: {})
    monkeypatch.setattr(balls, 'own_balls', lambda *a: [])
    monkeypatch.setattr(balls.char2glb, 'convert', convert)
    os.makedirs(root / 'assets' / 'models', exist_ok=True)
    return conv, str(romfs)


def test_a_stop_among_the_balls_makes_only_what_was_not_whole(tmp_path, monkeypatch):
    _, romfs = ball_world(monkeypatch, tmp_path, stop_at=2)
    with pytest.raises(Stop):
        balls.main(romfs)
    again, romfs = ball_world(monkeypatch, tmp_path)
    assert balls.main(romfs) == 3 and len(again.made) == 2
    assert len(manifest(str(tmp_path / 'assets' / 'models'))) == 3


def test_a_list_of_models_cut_short_is_never_left(tmp_path, monkeypatch):
    """slice-models.json is written by several importers: each by a temporary name and a rename, so a stop inside a write leaves the list whole."""
    models = tmp_path / 'assets' / 'models'
    _, romfs = ball_world(monkeypatch, tmp_path)
    balls.main(romfs)
    before = manifest(str(models))

    def stopped(value, f, **kw):
        f.write('[{')
        raise Stop()

    monkeypatch.setattr(balls.json, 'dump', stopped)
    with pytest.raises(Stop):
        balls.main(romfs)
    monkeypatch.undo()
    assert manifest(str(models)) == before


# ---------------------------------------------------------------- move effects

def effects_world(monkeypatch, root, stop_at=None):
    conv = Converter(stop_at)
    timelines = {n: {'hit': dict(first=0, last=1, hit=0, cameras=[], skipped={}, particles=[],
                                 models=[dict(file='m/%s.gfbmdl' % name, animation=None)])}
                 for n, name in ((1, 'aa'), (2, 'bb'), (3, 'cc'))}

    def convert(romfs, model, anim, out):
        conv.write(out, os.path.basename(model).encode())
        return {}, []

    monkeypatch.setattr(effects, 'shipped_moves', lambda: {1: 'NORMAL', 2: 'NORMAL', 3: 'NORMAL'})
    monkeypatch.setattr(effects, 'read_timelines', lambda romfs: (timelines, []))
    monkeypatch.setattr(effects, 'convert_model', convert)
    return conv


def test_a_stop_among_the_move_effects_makes_only_what_was_not_whole(tmp_path, monkeypatch):
    out = str(tmp_path / 'letsgo_effects')
    effects_world(monkeypatch, tmp_path, stop_at=3)
    with pytest.raises(Stop):
        effects.build('romfs', out)
    again = effects_world(monkeypatch, tmp_path)
    made, _, _ = effects.build('romfs', out)
    assert again.made == ['cc.glb'] and sorted(made['models']) == ['aa', 'bb', 'cc'] and made['models_not_made'] == []
    cut_short(os.path.join(out, 'models', 'aa.glb'))
    third = effects_world(monkeypatch, tmp_path)
    effects.build('romfs', out)
    assert third.made == ['aa.glb']


def test_a_run_that_goes_on_keeps_the_effects_already_made(tmp_path, monkeypatch):
    """The script empties its pictures and models before it builds; a run that goes on must not."""
    out = tmp_path / 'letsgo_effects'
    os.makedirs(out / 'models')
    (out / 'models' / 'aa.glb').write_bytes(b'whole')
    effects.clear(str(out))
    assert (out / 'models' / 'aa.glb').exists()
    monkeypatch.delenv('FR3D_LETSGO_GOES_ON')
    effects.clear(str(out))
    assert not (out / 'models').exists()


# ---------------------------------------------------------------- items

class Picture:
    def __init__(self, conv, name):
        self.conv, self.name = conv, name

    def convert(self, mode):
        return self

    def resize(self, size, how):
        return self

    def save(self, path, **kw):
        self.conv.write(path, self.name.encode())


def items_world(monkeypatch, root, stop_at=None):
    import bntx
    import import_letsgo_masters
    conv = Converter(stop_at)
    os.makedirs(root / 'romfs' / 'bin' / 'app' / 'icon_item', exist_ok=True)
    (root / 'romfs' / 'bin' / 'app' / 'icon_item' / 'itemdummy.arc').write_bytes(b'x')
    names = ['one', 'two', 'three']
    monkeypatch.setattr(import_letsgo_masters, 'messages', lambda path: {})
    monkeypatch.setattr(items, 'sarc_files', lambda d: {'a.bntx': b''})
    monkeypatch.setattr(bntx, 'textures', lambda blob: [dict(name=n) for n in names])
    monkeypatch.setattr(bntx, 'to_image', lambda t: Picture(conv, t['name']))
    monkeypatch.setattr(items, 'plan', lambda *a: {n: (dict(firered=n, letsgo=1, letsgo_name=n), n) for n in names})
    monkeypatch.setattr(items, 'twins', lambda: [])
    monkeypatch.setattr(items, 'ball_view', lambda romfs, textures: {})
    return conv


def test_a_stop_among_the_items_makes_only_what_was_not_whole(tmp_path, monkeypatch):
    romfs, assets = str(tmp_path / 'romfs'), str(tmp_path / 'assets')
    items_world(monkeypatch, tmp_path, stop_at=2)
    with pytest.raises(Stop):
        items.run(romfs, assets)
    again = items_world(monkeypatch, tmp_path)
    assert sorted(items.run(romfs, assets)) == ['one', 'three', 'two']
    assert sorted(again.made) == ['three.png', 'two.png']


# ---------------------------------------------------------------- the fossil and the amber; the seven own-coloured balls; effect pictures

def things_world(monkeypatch, root, stop_at=None):
    conv = Converter(stop_at)
    os.makedirs(root / 'romfs' / 'bin' / 'archive' / 'field', exist_ok=True)
    (root / 'romfs' / 'bin' / 'archive' / 'field' / 'buildmodel.gfpak').write_bytes(b'x')
    monkeypatch.setattr(things, 'ROOT', str(root))
    monkeypatch.setattr(things, 'exhibits', lambda: [])
    monkeypatch.setattr(things, 'bicycle', lambda *a: 0)
    monkeypatch.setattr(things.gfpak, 'read', lambda path: [(0, b'\x20\x00\x00\x00' + bone.encode()) for _, bone in things.THINGS])
    monkeypatch.setattr(things.gfbmdl, 'load', lambda d: dict(bones=[dict(name=d[4:].decode())]))

    def whole(d, tex, out):
        conv.write(out, d)
        return dict(size=[1, 1, 1])

    monkeypatch.setattr(things.import_letsgo_kit, 'whole_model', whole)
    os.makedirs(root / 'assets' / 'models', exist_ok=True)
    return conv, str(root / 'romfs')


def test_a_stop_among_the_things_makes_only_what_was_not_whole(tmp_path, monkeypatch):
    _, romfs = things_world(monkeypatch, tmp_path, stop_at=len(things.THINGS))
    with pytest.raises(Stop):
        things.main(romfs)
    again, romfs = things_world(monkeypatch, tmp_path)
    assert things.main(romfs) == len(things.THINGS) and len(again.made) == 1


def test_an_own_coloured_ball_already_made_is_not_made_again(tmp_path, monkeypatch):
    conv, romfs = ball_world(monkeypatch, tmp_path)
    monkeypatch.undo()
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    models = str(tmp_path / 'assets' / 'models')
    import numpy as np
    from PIL import Image

    def textures(romfs, pack, folder):
        os.makedirs(folder, exist_ok=True)
        Image.new('RGB', (2, 2)).save(os.path.join(folder, balls.colour_name(pack) + '.png'))
        return folder

    made = []

    def convert(src, out, **kw):
        with open(out, 'wb') as f:
            f.write(b'ball')
        made.append(out)
        return dict(clips=['Idle'])

    for _, pack in balls.BALLS:
        open(balls.pack_path(romfs, pack), 'wb').close()
    monkeypatch.setattr(balls, 'exported_textures', textures)
    monkeypatch.setattr(balls, 'own_picture', lambda *a: np.zeros((2, 2, 3)))
    monkeypatch.setattr(balls, 'places', lambda *a: None)
    monkeypatch.setattr(balls.char2glb, 'convert', convert)
    entries = {}
    assert len(balls.own_balls(romfs, models, entries, {}, [])) == len(balls.OWN_BALLS)
    made.clear()
    again = {}
    assert len(balls.own_balls(romfs, models, again, {}, [])) == len(balls.OWN_BALLS)
    assert made == [] and again == entries


def test_an_effect_picture_already_made_is_not_decoded_again(tmp_path, monkeypatch):
    import bntx
    conv = Converter()
    monkeypatch.setattr(bntx, 'to_image', lambda t: Picture(conv, t['name']))
    out = str(tmp_path / 'pictures')
    os.makedirs(out)
    r = dict(bntx=(0, 1), pictures={'p': dict(w=1, h=1, fmt=1, size=1, mip0=0, block_h=1)})
    first = effects.export_pictures(b'x', r, {('p', '')}, out, {}, {})
    saved = {}
    assert effects.export_pictures(b'x', r, {('p', '')}, out, {}, saved) == first
    assert conv.made == ['p.png'] and saved == {'p': dict(w=1, h=1)}
    assert os.listdir(tmp_path / '.made') == ['lg-picture-p.json'], "the folder's top .made: Setup carries and removes that one only"
