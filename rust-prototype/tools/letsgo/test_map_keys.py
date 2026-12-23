"""A map's made files are kept in the install with a key (maps.keys.json), and Setup remakes a map only when its key changed (SETUP-MAP-CACHE).
Three guards, run from rust-prototype/tools/letsgo:  python -I -m pytest -q test_map_keys.py
1. static: every way the importer makes a map is traced, and every data file a map's make can open is named (a new one fails here, naming it);
2. change one thing: exactly the maps that must move, move (a rule's text, a map's own sources, the global inputs, a function that is gone);
3. the promise: the same key is the same files, byte for byte (a fake importer in a temp folder, made twice)."""
import ast
import json
import os
import sys
import types

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import map_keys  # noqa: E402
import step_reach  # noqa: E402

RULES = '''\
def a(x):
    return x + 1


def b(x):
    return x * 2


def c(x):
    return x - 3


def d(x):
    return x ^ 5
'''
USES = {'m1': 'ab', 'm2': 'bc', 'm3': 'a', 'm4': 'cd', 'm5': 'd', 'm6': ''}


@pytest.fixture
def folder(tmp_path):
    f = tmp_path / 'rules_folder'
    f.mkdir()
    (f / 'rules.py').write_text(RULES)
    return str(f)


def fake_make(folder, mid, source):
    """A fake importer: the map's file is its source run through the rules it uses, in a module loaded from `folder`."""
    path = os.path.join(folder, 'rules.py')
    mod = types.ModuleType('rules_fake')
    exec(compile(open(path).read(), path, 'exec'), mod.__dict__)      # from the text: no cached bytecode of an earlier edit
    value = source
    for r in USES[mid]:
        value = getattr(mod, r)(value)
    return str(value).encode()


def make_all(folder, sources):
    """{map: (made bytes, entry)}: each map made under a trace, its key written from what ran."""
    out = {}
    for mid, src in sources.items():
        sink = []
        data = map_keys.traced(mid, lambda mid=mid, src=src: fake_make(folder, mid, src), folder=folder, sink=sink)
        out[mid] = (data, map_keys.entry(str(src), sink[0], folder=folder))
    return out


SOURCES = {m: 10 + i for i, m in enumerate(USES)}


# ---- 1. static -------------------------------------------------------------------------------------------------------------------------

def test_every_import_map_call_is_traced():
    tree = ast.parse(open(os.path.join(HERE, 'import_letsgo_field.py'), encoding='utf-8').read())
    parents = {}
    for p in ast.walk(tree):
        for c in ast.iter_child_nodes(p):
            parents[c] = p
    calls = [n for n in ast.walk(tree) if isinstance(n, ast.Call) and isinstance(n.func, ast.Name) and n.func.id == 'import_map']
    assert calls, 'no call of import_map found: the test reads the wrong file'
    bad = []
    for n in calls:
        p, traced = n, False
        while p in parents:
            p = parents[p]
            if isinstance(p, ast.Call) and isinstance(p.func, ast.Attribute) and p.func.attr == 'traced':
                traced = True
                break
        if not traced:
            bad.append(n.lineno)
    assert not bad, 'import_map is called without map_keys.traced at line(s) %s: the map would be kept by a key that ignores the rules that made it' % bad


def test_every_data_file_a_map_make_can_open_is_named():
    data = os.path.join(HERE, '..', '..', 'data')
    opened = {n for n in step_reach.literals([('import_letsgo_field', 'import_map')]) if os.sep not in n and '/' not in n and '%' not in n and (os.path.isfile(os.path.join(HERE, n)) or os.path.isfile(os.path.join(data, n)))}
    named = set(map_keys.GLOBAL_DATA) | set(map_keys.PER_MAP_DATA)
    missing = sorted(opened - named)
    assert not missing, 'import_map can open %s: name each in map_keys.GLOBAL_DATA (changes every map) or map_keys.PER_MAP_DATA (the map\'s own sources)' % missing


# ---- 2. change one thing ---------------------------------------------------------------------------------------------------------------

def moved(folder, before, sources, **kw):
    entries = {m: e for m, (_, e) in before.items()}
    now = {m: {'sources': str(s)} for m, s in sources.items()}
    return sorted(map_keys.plan(entries, now, folder=folder, **kw)['remake'])


def test_nothing_changed_remakes_nothing(folder):
    before = make_all(folder, SOURCES)
    assert moved(folder, before, SOURCES) == []


def test_a_rule_changed_moves_exactly_the_maps_that_ran_it(folder):
    before = make_all(folder, SOURCES)
    text = open(os.path.join(folder, 'rules.py')).read().replace('return x * 2', 'return x * 3')
    open(os.path.join(folder, 'rules.py'), 'w').write(text)
    assert moved(folder, before, SOURCES) == ['m1', 'm2']      # b ran for m1 and m2 only
    # a rule no map ran moves nothing, a rule gone moves the maps that ran it
    text = text + '\n\ndef unused(x):\n    return x\n'
    open(os.path.join(folder, 'rules.py'), 'w').write(text)
    assert moved(folder, before, SOURCES) == ['m1', 'm2']
    open(os.path.join(folder, 'rules.py'), 'w').write(text.replace('def d(x):\n    return x ^ 5\n', ''))
    assert moved(folder, before, SOURCES) == ['m1', 'm2', 'm4', 'm5']


def test_a_maps_own_sources_move_that_map_only(folder):
    before = make_all(folder, SOURCES)
    assert moved(folder, before, dict(SOURCES, m3=999)) == ['m3']


def test_the_global_inputs_move_every_map_and_a_map_with_no_key_is_made(folder):
    before = make_all(folder, SOURCES)
    assert moved(folder, before, SOURCES, global_digest='another') == sorted(SOURCES)
    entries = {m: e for m, (_, e) in before.items() if m != 'm2'}
    now = {m: {'sources': str(s)} for m, s in SOURCES.items()}
    assert map_keys.plan(entries, now, folder=folder)['remake'] == ['m2']


def test_an_uncomputable_key_remakes_the_map(folder):
    before = make_all(folder, SOURCES)
    entries = {m: e for m, (_, e) in before.items()}
    entries['m1'] = dict(entries['m1'], refs=['no_such_module:f'])
    now = {m: {'sources': str(s)} for m, s in SOURCES.items()}
    assert map_keys.plan(entries, now, folder=folder)['remake'] == ['m1']


def test_a_row_is_a_floor_unless_it_is_keyed_and_the_reach_is_the_same(folder):
    before = make_all(folder, SOURCES)
    entries = {m: dict(e, reach='r1') for m, (_, e) in before.items()}
    now = {m: {'sources': str(s)} for m, s in SOURCES.items()}
    plan = lambda **kw: map_keys.plan(entries, now, folder=folder, **kw)['remake']      # noqa: E731
    assert plan(forced=['m5'], reach='r1') == ['m5'], 'an old row (not keyed) is a floor'
    assert plan(forced=['m5'], keyed=['m5'], reach='r1') == [], 'a keyed row is overruled by an equal key'
    assert plan(forced=['m5'], keyed=['m5'], reach='r2') == ['m5'], 'a function added to what the make reaches (a new rule): the keyed row stands'
    assert plan(forced=['m5'], keyed=['m5'], reach='r1', floor=True) == []
    assert plan(forced=['m5', 'm3'], keyed=['m5'], reach='r1') == ['m3'], 'one row keyed and one not'


def test_keys_are_written_and_read_whole(folder, tmp_path):
    before = make_all(folder, SOURCES)
    entries = {m: e for m, (_, e) in before.items()}
    map_keys.save(str(tmp_path), entries)
    assert map_keys.load(str(tmp_path)) == entries
    assert map_keys.load(str(tmp_path / 'none')) == {}


# ---- 3. the promise: the same key is the same files ------------------------------------------------------------------------------------

@pytest.mark.parametrize('edit', ['return x * 2|return x * 5', 'return x - 3|return x - 4', 'return x ^ 5|return x ^ 5  # a note', 'def a(x):|def a(x, y=0):'])
def test_the_same_key_is_the_same_files_and_a_new_key_may_differ(folder, edit):
    before = make_all(folder, SOURCES)
    old, new = edit.split('|')
    path = os.path.join(folder, 'rules.py')
    text = open(path).read()
    open(path, 'w').write(text.replace(old, new))
    after = make_all(folder, SOURCES)
    for m in SOURCES:
        same_key = before[m][1]['key'] == after[m][1]['key']
        same_files = before[m][0] == after[m][0]
        assert not same_key or same_files, '%s: the key did not move and the files differ: a stale map' % m
    # and a key that moved because of a change that reached the map is real: at least the maps that ran the rule differ in their files
    changed = [m for m in SOURCES if before[m][0] != after[m][0]]
    assert all(after[m][1]['key'] != before[m][1]['key'] for m in changed)


# ---- the whole-reach key of a map nobody traced ----------------------------------------------------------------------------------------

def test_a_map_with_no_trace_is_keyed_on_the_whole_reach_of_the_make(tmp_path):
    import shutil
    copy = str(tmp_path / 'letsgo')
    shutil.copytree(HERE, copy, ignore=shutil.ignore_patterns('__pycache__', 'test_*.py', '*.pyc'))
    base = map_keys.function_digest([map_keys.REACH_REF], copy)
    with open(os.path.join(copy, 'a_new_rule_file.py'), 'w') as f:
        f.write('X = 1\n')
    assert map_keys.function_digest([map_keys.REACH_REF], copy) == base, 'a file the make does not reach moved the key'
    m, q = next((m, q) for m, q in step_reach.call_path([('import_letsgo_field', 'import_map')], copy) if '.' not in q and m not in ('import_letsgo_field',) and not q.isupper())
    path = os.path.join(copy, m + '.py')
    src = open(path, encoding='utf-8').read()
    node = next(n for n in ast.parse(src).body if isinstance(n, ast.FunctionDef) and n.name == q)
    last = node.body[-1]
    lines = src.split('\n')
    lines.insert(last.lineno - 1, ' ' * last.col_offset + '_changed = 1')
    open(path, 'w', encoding='utf-8').write('\n'.join(lines))
    assert map_keys.function_digest([map_keys.REACH_REF], copy) != base, 'a change in %s.%s, which the make reaches, did not move the key' % (m, q)


def test_the_reach_digest_moves_when_a_function_is_added_to_the_reach(tmp_path):
    import shutil
    copy = str(tmp_path / 'letsgo')
    shutil.copytree(HERE, copy, ignore=shutil.ignore_patterns('__pycache__', 'test_*.py', '*.pyc'))
    base = map_keys.reach_digest(copy)
    m, q = next((m, q) for m, q in step_reach.call_path([('import_letsgo_field', 'import_map')], copy) if '.' not in q and m not in ('import_letsgo_field',) and not q.isupper())
    path = os.path.join(copy, m + '.py')
    src = open(path, encoding='utf-8').read()
    node = next(n for n in ast.parse(src).body if isinstance(n, ast.FunctionDef) and n.name == q)
    last = node.body[-1]
    lines = src.split('\n')
    lines.insert(last.lineno - 1, ' ' * last.col_offset + '_new_rule_for_the_test()')
    open(path, 'w', encoding='utf-8').write('\n'.join(lines) + '\n\n\ndef _new_rule_for_the_test():\n    return 1\n')
    assert map_keys.reach_digest(copy) != base, 'a function added to the reach (a new rule) did not move the reach digest'


# ---- the importer's use of the keys (keyed_plan, finish_keys) ---------------------------------------------------------------------------

@pytest.fixture
def importer(monkeypatch, tmp_path):
    import import_letsgo_field as ilf
    monkeypatch.setattr(ilf, 'plan', lambda: {'m1': ['r1'], 'm2': ['r2'], 'm3': ['r3']})
    monkeypatch.setattr(ilf, 'field_order', lambda wanted=None: (['m1', 'm2', 'm3'], ['m1', 'm2', 'm3']))
    monkeypatch.setattr(ilf, 'MAPS', {'m1': {}, 'm2': {}, 'm3': {}})
    monkeypatch.setattr(map_keys, 'function_digest', lambda refs, folder=HERE: 'f:' + ','.join(refs))
    monkeypatch.setattr(map_keys, 'global_digest', lambda folder=HERE, romfs=None, out=None: 'g')
    monkeypatch.setattr(map_keys, 'reach_digest', lambda *a, **k: 'reach1')
    monkeypatch.setitem(ilf._KEY_GLOBALS, 'r', 'reach1')
    monkeypatch.delenv('FR3D_LETSGO_KEYED_MAPS', raising=False)
    out = tmp_path / 'out'
    out.mkdir()
    (out / 'scenery.json').write_text(json.dumps({'m1': {}, 'm2': {}, 'm3': {}}))
    return ilf, str(out), {'m1': {'a': 1}, 'm2': {'a': 2}, 'm3': {'a': 3}}


def test_the_first_run_after_keys_begin_keys_every_map_on_the_whole_reach(importer):
    ilf, out, maps = importer
    ilf.finish_keys(out, 'romfs', maps)
    got = map_keys.load(out)
    assert sorted(got) == ['m1', 'm2', 'm3'] and all(e['refs'] == [map_keys.REACH_REF] for e in got.values())


def test_a_traced_map_takes_its_fragment_with_the_final_global_inputs(importer):
    ilf, out, maps = importer
    map_keys.RECORDED['m2'] = ['mod:f']
    ilf.record_key('m2', ['r2'], maps, out, 'romfs')
    assert os.path.exists(os.path.join(out, 'm2_key.json'))
    ilf.finish_keys(out, 'romfs', maps)
    got = map_keys.load(out)
    assert got['m2']['refs'] == ['mod:f'] and got['m1']['refs'] == [map_keys.REACH_REF], 'the traced map keeps its trace, the others the whole reach'
    assert not os.path.exists(os.path.join(out, 'm2_key.json')), 'the fragment is taken'
    assert got['m2']['key'] == map_keys.combine(got['m2']['sources'], got['m2']['funcs'], 'g')


def test_keyed_plan_follows_the_rows_with_no_keys_and_the_keys_with_them(importer, monkeypatch):
    ilf, out, maps = importer
    assert ilf.keyed_plan(out, 'romfs', ['m1', 'm3'], maps) == ['m1', 'm3'], 'no keys in the install: the rows'
    ilf.finish_keys(out, 'romfs', maps)
    assert ilf.keyed_plan(out, 'romfs', ['m1', 'm3'], maps) == ['m1', 'm3'], 'rows written before keys are a floor'
    monkeypatch.setenv('FR3D_LETSGO_KEYED_MAPS', 'm1,m3')
    assert ilf.keyed_plan(out, 'romfs', ['m1', 'm3'], maps) == [], 'keyed rows, every key equal: nothing is made'
    assert ilf.keyed_plan(out, 'romfs', ['m1', 'm3'], dict(maps, m3={'a': 99})) == ['m3'], 'a map whose sources moved is made'
    monkeypatch.setitem(ilf._KEY_GLOBALS, 'r', 'reach2')
    assert ilf.keyed_plan(out, 'romfs', ['m1', 'm3'], maps) == ['m1', 'm3'], 'a function added to the reach: the keyed rows stand'
    assert ilf.keyed_plan(out, 'romfs', ['m4'], maps) == ['m4'], 'a map the keys do not cover keeps the rows word'


# ---- map-cache review F1 to F5: what the traced functions cannot name, in the key of every map ------------------------------------------

def _copy(tmp_path):
    import shutil
    copy = str(tmp_path / 'letsgo')
    shutil.copytree(HERE, copy, ignore=shutil.ignore_patterns('__pycache__', 'test_*.py', '*.pyc'))
    return copy


def _edit(copy, module, old, new):
    path = os.path.join(copy, module + '.py')
    text = open(path, encoding='utf-8', newline='').read()
    assert text.count(old) == 1, '%s: %r is not in the file once' % (module, old)
    open(path, 'w', encoding='utf-8', newline='').write(text.replace(old, new))


def test_a_constant_of_another_module_moves_the_global_digest(tmp_path):
    """F1: ledge_rule.LEDGE_DROPS is read by functions of other modules; no traced function hashes it."""
    copy = _copy(tmp_path)
    base = map_keys.global_digest(copy)
    _edit(copy, 'ledge_rule', 'LEDGE_DROPS = {0x38: (1, 0)', 'LEDGE_DROPS = {0x38: (2, 0)')
    assert map_keys.global_digest(copy) != base, 'a constant of another module changed and no key moved: a stale map'


def test_a_top_level_statement_moves_the_global_digest(tmp_path):
    copy = _copy(tmp_path)
    base = map_keys.global_digest(copy)
    _edit(copy, 'world_fit', 'CLEARANCE_MARGIN = 0.5', 'CLEARANCE_MARGIN = 0.75')
    assert map_keys.global_digest(copy) != base


def test_a_pass_after_import_map_moves_the_pass_digest_and_not_the_make(tmp_path):
    """F2: water_then_walls runs over the made files after import_map: a map it is not run for would keep the old files."""
    copy = _copy(tmp_path)
    base, make = map_keys.pass_digest(copy), map_keys.global_digest(copy)
    # Changed 12-22 (keeping()): the passes run inside `with stopped.keeping(out)`, so the added line takes that block's indentation.
    _edit(copy, 'import_letsgo_field', "        step('water pass')\n", "        step('water pass')\n        _changed_for_the_test = 1\n")
    assert map_keys.pass_digest(copy) != base, 'water_then_walls changed and the pass digest stands: a stale map'
    assert map_keys.global_digest(copy) == make, 'a change in the passes alone moved the make key: every map would be made again'


def test_the_crown_search_moves_the_global_digest(tmp_path):
    """F2: tree_crowns.owners runs in helper processes or is read from a kept file, so no map's refs hold it."""
    copy = _copy(tmp_path)
    assert ('tree_crowns', 'owners') in step_reach.call_path([('gf2glb', '_search_and_keep')], copy)
    base = map_keys.global_digest(copy)
    path = os.path.join(copy, 'tree_crowns.py')
    src = open(path, encoding='utf-8').read()
    node = next(n for n in ast.parse(src).body if isinstance(n, ast.FunctionDef) and n.name == 'owners')
    lines = src.split('\n')
    lines.insert(node.body[-1].lineno - 1, ' ' * node.body[-1].col_offset + '_changed = 1')
    open(path, 'w', encoding='utf-8').write('\n'.join(lines))
    assert map_keys.global_digest(copy) != base, 'tree_crowns.owners changed and no key moved: a stale map'


def test_the_door_table_code_moves_the_global_digest(tmp_path):
    copy = _copy(tmp_path)
    base = map_keys.global_digest(copy)
    import import_cache
    name = import_cache.DOOR_TABLE_FUNCTIONS[0]
    module, qual = name if isinstance(name, tuple) else (name.split(':')[0], name.split(':')[-1])
    path = os.path.join(copy, module + '.py')
    src = open(path, encoding='utf-8').read()
    node = next(n for n in ast.parse(src).body if isinstance(n, ast.FunctionDef) and n.name == qual)
    lines = src.split('\n')
    lines.insert(node.body[-1].lineno - 1, ' ' * node.body[-1].col_offset + '_changed = 1')
    open(path, 'w', encoding='utf-8').write('\n'.join(lines))
    assert map_keys.global_digest(copy) != base


def test_a_named_data_file_that_is_missing_is_uncomputable(tmp_path):
    """F3: a named file that is not there was skipped in silence: the key then ignored it."""
    copy = _copy(tmp_path)
    os.remove(os.path.join(copy, map_keys.GLOBAL_DATA[0]))
    with pytest.raises(map_keys.Uncomputable):
        map_keys.global_digest(copy)


def test_forget_takes_the_old_keys_and_the_left_over_fragments(tmp_path):
    """F4: a map made again keeps no key of its old files, and a stopped run's key files are not taken by the next run."""
    out = str(tmp_path)
    map_keys.save(out, {'a': {'key': '1'}, 'b': {'key': '2'}})
    map_keys.write_fragment(out, 'a', {'key': 'left over'})
    map_keys.forget(out, ['a'])
    assert map_keys.load(out) == {'b': {'key': '2'}}
    assert not os.path.exists(os.path.join(out, 'a_key.json'))
    map_keys.write_fragment(out, 'b', {'key': 'a part just made'})
    map_keys.forget(out, ['b'], fragments=False)
    assert map_keys.load(out) == {} and os.path.exists(os.path.join(out, 'b_key.json')), 'a running part\'s key file stays'
    map_keys.forget(str(tmp_path / 'none'), ['a']) if os.path.isdir(str(tmp_path / 'none')) else None


def test_a_map_made_again_with_no_key_of_its_own_is_keyed_afresh(importer):
    """F4 (c): a part that wrote no key (Python before 3.12) leaves the map's old entry: finish_keys drops it and keys the map on the whole reach."""
    ilf, out, maps = importer
    ilf.finish_keys(out, 'romfs', maps)
    old = map_keys.load(out)['m2']
    ilf.finish_keys(out, 'romfs', dict(maps, m2={'a': 99}), remade=['m2'])
    got = map_keys.load(out)['m2']
    assert got['sources'] != old['sources'], 'the old key stood for a map made again'
    assert got['refs'] == [map_keys.REACH_REF]


def test_a_whole_run_drops_every_old_key_so_a_map_whose_part_wrote_none_is_keyed_afresh(importer):
    """F4 (c) for a whole run (`remade` None: every map was made): no old key stands, so a map whose part raised or wrote no key does not keep the key of its old files."""
    ilf, out, maps = importer
    ilf.finish_keys(out, 'romfs', maps)
    old = map_keys.load(out)['m2']
    map_keys.RECORDED['m1'] = ['mod:f']
    ilf.record_key('m1', ['r1'], maps, out, 'romfs')      # m1's part wrote its key; m2's and m3's wrote none
    ilf.finish_keys(out, 'romfs', dict(maps, m2={'a': 99}), remade=None)
    got = map_keys.load(out)
    assert got['m1']['refs'] == ['mod:f']
    assert got['m2']['sources'] != old['sources'], 'the old key of a map made again stood'
    assert got['m2']['refs'] == [map_keys.REACH_REF], 'keyed on the whole reach, as a map with no key is'
    assert sorted(got) == ['m1', 'm2', 'm3']


def test_global_inputs_that_cannot_be_told_make_every_map(importer, monkeypatch):
    ilf, out, maps = importer
    ilf.finish_keys(out, 'romfs', maps)

    def raises(*a, **k):
        raise map_keys.Uncomputable('a file is gone')
    monkeypatch.setattr(map_keys, 'global_digest', raises)
    monkeypatch.setenv('FR3D_LETSGO_KEYED_MAPS', 'm1,m3')
    assert sorted(ilf.keyed_plan(out, 'romfs', ['m1', 'm3'], maps)) == ['m1', 'm2', 'm3']


def test_the_one_part_run_keys_its_maps():
    main = open(os.path.join(HERE, 'import_letsgo_field.py'), encoding='utf-8').read()
    one = main[main.index('if count <= 1:'):main.index('# Several parts at once')]
    assert 'finish_keys(' in one, 'a run of one part returned without writing the keys (F4a)'


# ---- map-cache review S1 to S5 -----------------------------------------------------------------------------------------------------------

def test_a_code_object_the_trace_cannot_name_makes_the_whole_reach_key(folder):
    """S1: a def under a top-level `if` (or a method of a class in a class) was dropped from the refs in silence."""
    path = os.path.join(folder, 'nested.py')
    open(path, 'w').write('if True:\n    def hidden(x):\n        return x + 1\n\n\ndef shown(x):\n    return hidden(x)\n')
    mod = types.ModuleType('nested_fake')
    exec(compile(open(path).read(), path, 'exec'), mod.__dict__)
    sink = []
    map_keys.traced('m', lambda: mod.shown(1), folder=folder, sink=sink)
    assert map_keys.REACH_REF in sink[0] and 'nested:shown' in sink[0]


def test_a_module_level_lambda_or_body_does_not_spoil_the_trace(folder):
    path = os.path.join(folder, 'plain.py')
    open(path, 'w').write('TABLE = [(lambda v: v)(i) for i in range(3)]\n\n\ndef shown(x):\n    return x\n')
    sink = []

    def make():
        mod = types.ModuleType('plain_fake')
        exec(compile(open(path).read(), path, 'exec'), mod.__dict__)
        return mod.shown(1)
    map_keys.traced('m', make, folder=folder, sink=sink)
    assert map_keys.REACH_REF not in sink[0]


def test_a_map_whose_trace_is_empty_is_keyed_on_the_whole_reach(importer):
    ilf, out, maps = importer
    map_keys.RECORDED['m2'] = []
    ilf.record_key('m2', ['r2'], maps, out, 'romfs')
    assert map_keys.take_fragments(out)['m2']['refs'] == [map_keys.REACH_REF]


@pytest.mark.parametrize('text', ['[1, 2]', '{"version": 1, "maps": [1]}', '{"version": 1, "maps": {"a": 3, "b": {"key": "k"}}}', 'null'])
def test_a_keys_file_that_is_not_an_object_stops_nothing(tmp_path, text):
    """S2: a file or entry that is not an object raised AttributeError and stopped every update."""
    (tmp_path / map_keys.FILE).write_text(text)
    got = map_keys.load(str(tmp_path))
    assert got in ({}, {'b': {'key': 'k'}})


def test_a_keys_file_of_another_version_or_damaged_makes_every_covered_map(importer):
    """S3: the keys cannot be read: the rows' word was kept; now every map the keys cover is made again."""
    ilf, out, maps = importer
    assert not map_keys.format_changed(out)
    assert ilf.keyed_plan(out, 'romfs', ['m1'], maps) == ['m1'], 'no keys file at all: the rows'
    open(os.path.join(out, map_keys.FILE), 'w').write(json.dumps({'version': map_keys.VERSION + 1, 'maps': {}}))
    assert map_keys.format_changed(out)
    assert sorted(ilf.keyed_plan(out, 'romfs', ['m1'], maps)) == ['m1', 'm2', 'm3']
    open(os.path.join(out, map_keys.FILE), 'w').write('{"version": 1, "ma')
    assert sorted(ilf.keyed_plan(out, 'romfs', ['m1'], maps)) == ['m1', 'm2', 'm3']


def test_a_neighbours_rows_are_in_a_maps_sources(monkeypatch):
    """S4: the passes read the neighbours' tiles from the table; their change must move the map's key."""
    import import_letsgo_field as ilf
    monkeypatch.setattr(ilf, 'neighbours_of', lambda mid, maps: {'b'} if mid == 'a' else set())
    one = {'a': {'t': 1}, 'b': {'t': 1}}
    two = {'a': {'t': 1}, 'b': {'t': 2}}
    assert ilf.map_sources('a', ['r'], one) != ilf.map_sources('a', ['r'], two)
    assert ilf.map_sources('b', ['r'], one) == ilf.map_sources('b', ['r'], dict(one, a={'t': 9}))


def test_a_file_inside_an_area_folder_and_the_python_are_in_the_keys(tmp_path):
    """S5."""
    import import_cache
    romfs = tmp_path / 'romfs'
    area = romfs / 'bin' / 'archive' / 'field' / 'area_x'
    area.mkdir(parents=True)
    (area / 'm.bin').write_bytes(b'1')
    base = import_cache.romfs_identity(str(romfs))
    (area / 'm.bin').write_bytes(b'12')
    assert import_cache.romfs_identity(str(romfs)) != base, 'a file inside an area folder changed and the identity stood'
    src = open(os.path.join(HERE, 'map_keys.py'), encoding='utf-8').read()
    assert 'sys.version_info' in src and 'requirements.txt' in src


def _has_pair_key(v):
    if isinstance(v, dict):
        return any(isinstance(k, tuple) or _has_pair_key(x) for k, x in v.items())
    return isinstance(v, (list, tuple)) and any(_has_pair_key(x) for x in v)


def test_every_row_of_the_real_table_has_sources_and_only_pair_keyed_text_is_new():
    """key-pair-stop (BUG: 1.3.2's install test stopped at Route 16): Route 17's row keys dicts by cell pairs, which json refuses; every map beside it stopped too."""
    import game_data
    import import_letsgo_field as ilf
    with open(game_data.data_file('world.json', os.path.join(HERE, '..', '..')), encoding='utf-8') as f:
        maps = {m['id']: m for m in json.load(f)['maps']}
    paired = 0
    for mid in ilf.MAPS:
        text = ilf.map_sources(mid, ['row'], maps)
        assert text == ilf.map_sources(mid, ['row'], maps), mid
        near = [[n, maps.get(n), ilf.MAPS.get(n)] for n in sorted(ilf.neighbours_of(mid, maps))] if mid in maps else []
        whole = [['row'], maps.get(mid), ilf.MAPS.get(mid), near]
        if _has_pair_key(whole):
            paired += 1
        elif mid in maps:
            assert text == json.dumps(whole, sort_keys=True, default=str), f'{mid}: its key would move'
    assert paired, 'the table has a row keyed by cell pairs (route17): this test reads it'


def test_a_neighbour_with_pair_keys_stops_nothing_and_an_unwritable_key_is_no_key(importer, monkeypatch, capsys):
    ilf, out, maps = importer
    monkeypatch.setattr(ilf, 'neighbours_of', lambda mid, maps: {'m2'} if mid == 'm1' else set())
    monkeypatch.setattr(ilf, 'MAPS', {'m1': {}, 'm2': {'lane_no_ground': {(2, 0): 'why', (6, 137): 'why'}}, 'm3': {}})
    map_keys.RECORDED['m1'] = ['mod:f']
    ilf.record_key('m1', ['r1'], maps, out, 'romfs')
    assert os.path.exists(os.path.join(out, 'm1_key.json'))
    monkeypatch.setattr(ilf, 'MAPS', {'m1': {}, 'm2': {object(): 1}, 'm3': {}})
    map_keys.RECORDED['m2'] = ['mod:f']
    ilf.record_key('m2', ['r2'], maps, out, 'romfs')
    assert 'no key for m2' in capsys.readouterr().out and not os.path.exists(os.path.join(out, 'm2_key.json'))
