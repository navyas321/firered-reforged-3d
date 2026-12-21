"""A map's made files are kept in the install with a key (maps.keys.json), and Setup remakes a map only when its key changed (SETUP-MAP-CACHE).
Three guards, run from rust-prototype/tools/letsgo:  python -I -m pytest -q test_map_keys.py
1. static: every way the importer makes a map is traced, and every data file a map's make can open is named (a new one fails here, naming it);
2. change one thing: exactly the maps that must move, move (a rule's text, a map's own sources, the global inputs, a function that is gone);
3. the promise: the same key is the same files, byte for byte (a fake importer in a temp folder, made twice)."""
import ast
import hashlib
import importlib
import json
import os
import sys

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
    name = 'rules_%s' % hashlib.sha1(folder.encode()).hexdigest()[:8]
    sys.modules.pop(name, None)
    spec = importlib.util.spec_from_file_location(name, os.path.join(folder, 'rules.py'))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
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
    opened = set(step_reach.literals([('import_letsgo_field', 'import_map')]))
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


def test_a_row_names_a_map_it_is_a_floor_until_a_row_may_be_overruled(folder):
    before = make_all(folder, SOURCES)
    entries = {m: e for m, (_, e) in before.items()}
    now = {m: {'sources': str(s)} for m, s in SOURCES.items()}
    assert map_keys.plan(entries, now, folder=folder, forced=['m5'])['remake'] == ['m5']
    assert map_keys.plan(entries, now, folder=folder, forced=['m5'], floor=False)['remake'] == []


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
    open(path, 'w').write(open(path).read().replace(old, new))
    after = make_all(folder, SOURCES)
    for m in SOURCES:
        same_key = before[m][1]['key'] == after[m][1]['key']
        same_files = before[m][0] == after[m][0]
        assert not same_key or same_files, '%s: the key did not move and the files differ: a stale map' % m
    # and a key that moved because of a change that reached the map is real: at least the maps that ran the rule differ in their files
    changed = [m for m in SOURCES if before[m][0] != after[m][0]]
    assert all(after[m][1]['key'] != before[m][1]['key'] for m in changed)
