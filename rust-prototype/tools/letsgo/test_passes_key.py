"""passes-own-key: a change in the passes after the maps runs the passes again over the maps kept from before them, and makes no map again."""
import ast
import json
import os
import shutil

import goes_on
import import_letsgo_field as field
import map_keys
import step_reach

HERE = os.path.dirname(os.path.abspath(__file__))
MAPS = ['one', 'one_two']      # one's name heads the other's: each file has one owner
ON_THE_GAME = {m: {} for m in MAPS}


def read(path):
    with open(path, 'rb') as f:
        return f.read()


def write(path, data):
    with open(path, 'wb') as f:
        f.write(data)


def edit(folder, module, function_line, statement):
    """A line put into a function of the copy, as its first statement."""
    path = os.path.join(folder, module + '.py')
    text = read(path).decode('utf-8').replace('\r\n', '\n')
    at = text.index(function_line)
    end = text.index('\n', at) + 1
    write(path, (text[:end] + '    %s\n' % statement + text[end:]).encode('utf-8'))


def made_folder(tmp_path):
    out = str(tmp_path / 'out')
    os.makedirs(out)
    manifest = {}
    for m in MAPS:
        write(os.path.join(out, m + '_ground.glb'), b'parts ' + m.encode())
        write(os.path.join(out, m + '_height.json'), b'{}')
        manifest[m] = {'walls': []}
    with open(os.path.join(out, 'scenery.json'), 'w') as f:
        json.dump(manifest, f)
    return out


def passes(out, mids):
    """What the passes do to the files of the maps they run over."""
    with open(os.path.join(out, 'scenery.json')) as f:
        manifest = json.load(f)
    for m in mids:
        write(os.path.join(out, m + '_ground.glb'), read(os.path.join(out, m + '_ground.glb')) + b' passed')
        write(os.path.join(out, m + '_wall.glb'), b'walls')
        manifest[m] = {'walls': [1]}
    with open(os.path.join(out, 'scenery.json'), 'w') as f:
        json.dump(manifest, f)


def keyed(out):
    map_keys.save(out, {m: {'key': 'key of ' + m} for m in MAPS})
    return map_keys.load(out)


def test_a_map_is_put_back_as_it_was_before_the_passes(tmp_path):
    out = made_folder(tmp_path)
    entries = keyed(out)
    goes_on.snapshot(out)
    passes(out, MAPS)
    goes_on.keep_before(out, MAPS)
    goes_on.drop_snapshot(out)
    assert goes_on.put_before(out, ['one'], entries) == ['one']
    assert read(os.path.join(out, 'one_ground.glb')) == b'parts one' and not os.path.exists(os.path.join(out, 'one_wall.glb'))
    assert read(os.path.join(out, 'one_two_ground.glb')) == b'parts one_two passed' and os.path.exists(os.path.join(out, 'one_two_wall.glb'))
    with open(os.path.join(out, 'scenery.json')) as f:
        assert json.load(f) == {'one': {'walls': []}, 'one_two': {'walls': [1]}}


def test_a_copy_that_is_not_whole_puts_nothing_back(tmp_path):
    out = made_folder(tmp_path)
    entries = keyed(out)
    goes_on.snapshot(out)
    passes(out, MAPS)
    goes_on.keep_before(out, ['one'])
    write(os.path.join(out, goes_on.BEFORE, 'one', 'files', 'one_ground.glb'), b'p')
    assert goes_on.put_before(out, MAPS, entries) == []
    assert read(os.path.join(out, 'one_ground.glb')) == b'parts one passed'


def test_a_pass_change_runs_the_passes_again_and_a_make_change_makes_the_maps_again(tmp_path, monkeypatch, capsys):
    copy = str(tmp_path / 'letsgo')
    shutil.copytree(HERE, copy, ignore=shutil.ignore_patterns('__pycache__', 'test_*.py', '*.pyc'))
    out = made_folder(tmp_path)
    real_pass = map_keys.pass_digest
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    monkeypatch.delenv('FR3D_LETSGO_KEYED_MAPS', raising=False)
    monkeypatch.setattr(field, 'MAPS', {m: {} for m in MAPS})
    monkeypatch.setattr(field, 'plan', lambda: {m: [] for m in MAPS})
    monkeypatch.setattr(field, 'field_order', lambda named: (list(MAPS), None))
    monkeypatch.setattr(field, 'map_sources', lambda mid, rows, maps: 'sources of ' + mid)
    monkeypatch.setattr(field, 'key_globals', lambda romfs, o: (map_keys.global_digest(copy), 'reach'))
    monkeypatch.setattr(map_keys, 'pass_digest', lambda folder=copy: real_pass(copy))
    for name in ('map_key', 'entry'):      # the functions a map ran are read in the copy
        real = getattr(map_keys, name)
        monkeypatch.setattr(map_keys, name, lambda sources, refs, folder=None, *rest, _real=real, **kw: _real(sources, refs, copy, *rest, **kw))

    def made():
        for m in MAPS:
            map_keys.write_fragment(out, m, map_keys.entry('sources of ' + m, ['import_letsgo_field:import_map'], reach='reach'))
        field.keep_made(out, 'romfs')

    def run_to_the_end(mids):
        passes(out, field.passes_over(out, mids))
        field.finish_keys(out, 'romfs', ON_THE_GAME, mids)

    made()
    run_to_the_end(MAPS)
    assert field.keyed_plan(out, 'romfs', [], ON_THE_GAME) == []
    assert map_keys.unpassed(out)['maps'] == [], 'nothing changed: no passes'

    edit(copy, 'import_letsgo_field', 'def water_then_walls(', '_a_pass_changed = 1')
    capsys.readouterr()
    assert field.keyed_plan(out, 'romfs', [], ON_THE_GAME) == [], 'a pass changed and a map is made again'
    assert 'field key: 2 maps keep their make, the passes run again' in capsys.readouterr().out
    assert read(os.path.join(out, 'one_ground.glb')) == b'parts one'
    assert sorted(map_keys.unpassed(out)['maps']) == MAPS
    run_to_the_end([])
    assert read(os.path.join(out, 'one_ground.glb')) == b'parts one passed'
    assert field.keyed_plan(out, 'romfs', [], ON_THE_GAME) == [] and map_keys.unpassed(out)['maps'] == []

    edit(copy, 'import_letsgo_field', 'def import_map(', '_the_make_changed = 1')
    assert sorted(field.keyed_plan(out, 'romfs', [], ON_THE_GAME)) == MAPS


def test_every_function_the_passes_hand_to_the_pool_is_a_pass_root():
    """The pool is handed a function by its name, which the walk over the calls does not follow: each such function is a root of the pass key itself."""
    handed = set()
    for module, name in step_reach.call_path(list(map_keys.PASS_ROOTS), HERE):
        tree = ast.parse(read(os.path.join(HERE, module + '.py')))
        top = {n.name: n for n in tree.body if isinstance(n, ast.FunctionDef)}
        for call in ast.walk(top[name]) if name in top else ():
            if not (isinstance(call, ast.Call) and isinstance(call.func, ast.Attribute)):
                continue
            at = {'run_ordered': 0, 'Guard': 1}.get(call.func.attr)
            if at is not None and isinstance(call.args[at], ast.Name) and call.args[at].id in top:
                handed.add((module, call.args[at].id))
    assert {('import_letsgo_field', 'wet_unit'), ('late_bare', 'unit'), ('far_reach', 'unit')} <= handed
    assert handed - set(map_keys.PASS_ROOTS) == set()


def test_an_edit_in_a_wet_rule_moves_the_pass_key(tmp_path):
    copy = str(tmp_path / 'letsgo')
    shutil.copytree(HERE, copy, ignore=shutil.ignore_patterns('__pycache__', 'test_*.py', '*.pyc'))
    was = map_keys.pass_digest(copy)
    edit(copy, 'wet_rules', 'def apply(', '_a_rule_changed = 1')
    assert map_keys.pass_digest(copy) != was


def importer(tmp_path, monkeypatch):
    """The importer over a copy of its own folder, with a game of two made maps, run to its end once."""
    copy = str(tmp_path / 'letsgo')
    shutil.copytree(HERE, copy, ignore=shutil.ignore_patterns('__pycache__', 'test_*.py', '*.pyc'))
    out = made_folder(tmp_path)
    real_pass = map_keys.pass_digest
    monkeypatch.setattr(os, 'environ', os.environ.copy())      # main sets some of its own
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    monkeypatch.delenv('FR3D_LETSGO_KEYED_MAPS', raising=False)
    monkeypatch.setattr(field, 'MAPS', {m: {} for m in MAPS})
    monkeypatch.setattr(field, 'plan', lambda: {m: [] for m in MAPS})
    monkeypatch.setattr(field, 'field_order', lambda named: (list(MAPS), list(MAPS)))
    monkeypatch.setattr(field, 'map_sources', lambda mid, rows, maps: 'sources of ' + mid)
    monkeypatch.setattr(field, 'key_globals', lambda romfs, o: (map_keys.global_digest(copy), 'reach'))
    monkeypatch.setattr(map_keys, 'pass_digest', lambda folder=copy: real_pass(copy))
    for name in ('map_key', 'entry'):
        real = getattr(map_keys, name)
        monkeypatch.setattr(map_keys, name, lambda sources, refs, folder=None, *rest, _real=real, **kw: _real(sources, refs, copy, *rest, **kw))
    for m in MAPS:
        map_keys.write_fragment(out, m, map_keys.entry('sources of ' + m, ['import_letsgo_field:import_map'], reach='reach'))
    field.keep_made(out, 'romfs')
    passes(out, field.passes_over(out, MAPS))
    field.finish_keys(out, 'romfs', ON_THE_GAME, MAPS)
    return copy, out


def change_a_pass(copy):
    edit(copy, 'import_letsgo_field', 'def water_then_walls(', '_a_pass_changed = 1')


def test_a_map_keyed_late_never_gets_its_older_make_back(tmp_path, monkeypatch, capsys):
    copy, out = importer(tmp_path, monkeypatch)
    map_keys.forget(out, ['one'])      # as main does before it makes a named map
    write(os.path.join(out, 'one_ground.glb'), b'parts one, made again')
    # its part's key was not kept at once (keep_made raised): write_keys takes the fragment when the passes have run
    map_keys.write_fragment(out, 'one', map_keys.entry('sources of one', ['import_letsgo_field:import_map'], reach='reach'))
    passes(out, field.passes_over(out, ['one']))
    field.finish_keys(out, 'romfs', ON_THE_GAME, ['one'])
    change_a_pass(copy)
    capsys.readouterr()
    assert field.keyed_plan(out, 'romfs', [], ON_THE_GAME) == ['one']
    assert 'one made again: the passes changed and there is no copy from before them' in capsys.readouterr().out
    assert read(os.path.join(out, 'one_ground.glb')) == b'parts one, made again passed', 'the older make was laid over the new one'


def test_a_copy_of_another_make_is_not_taken(tmp_path, monkeypatch):
    copy, out = importer(tmp_path, monkeypatch)
    entries = map_keys.load(out)
    entries['one'] = dict(entries['one'], key='the key of a later make')
    assert goes_on.put_before(out, MAPS, entries) == ['one_two']
    assert read(os.path.join(out, 'one_ground.glb')) == b'parts one passed'


def test_a_map_with_no_copy_is_made_again_when_a_pass_changed(tmp_path, monkeypatch, capsys):
    copy, out = importer(tmp_path, monkeypatch)
    shutil.rmtree(os.path.join(out, goes_on.BEFORE, 'one'))
    change_a_pass(copy)
    capsys.readouterr()
    assert field.keyed_plan(out, 'romfs', [], ON_THE_GAME) == ['one']
    assert 'one made again: the passes changed and there is no copy from before them' in capsys.readouterr().out
    assert map_keys.unpassed(out)['maps'] == ['one_two']


def test_a_map_a_row_names_is_made_again_beside_a_pass_change(tmp_path, monkeypatch):
    copy, out = importer(tmp_path, monkeypatch)
    change_a_pass(copy)
    assert field.keyed_plan(out, 'romfs', ['one'], ON_THE_GAME) == ['one']
    assert read(os.path.join(out, 'one_ground.glb')) == b'parts one passed', 'a map that is made again is not put back'
    assert read(os.path.join(out, 'one_two_ground.glb')) == b'parts one_two'
    assert map_keys.unpassed(out)['maps'] == ['one_two']


def test_main_runs_the_passes_again_and_makes_no_map_for_a_pass_change(tmp_path, monkeypatch, capsys):
    copy, out = importer(tmp_path, monkeypatch)
    change_a_pass(copy)
    monkeypatch.setenv('FR3D_LETSGO_FIELD_MAPS', 'one')
    monkeypatch.setenv('FR3D_LETSGO_KEYED_MAPS', 'one')
    monkeypatch.setattr(field, 'export_door_pictures', lambda *a, **kw: None)
    monkeypatch.setattr(field, 'released_without_entries', lambda o: [])
    monkeypatch.setattr(field, 'world', lambda: ON_THE_GAME)
    monkeypatch.setattr(field, 'water_then_walls', lambda o, mids, **kw: passes(o, mids))
    capsys.readouterr()
    field.main('romfs', out, str(tmp_path / 'work'))
    said = capsys.readouterr().out
    assert 'no map to make again' in said and '2 maps keep their make' in said, said
    for m in MAPS:
        assert read(os.path.join(out, m + '_ground.glb')) == b'parts %s passed' % m.encode()
    assert map_keys.unpassed(out)['maps'] == []
    assert sorted(os.listdir(os.path.join(out, goes_on.BEFORE))) == MAPS
