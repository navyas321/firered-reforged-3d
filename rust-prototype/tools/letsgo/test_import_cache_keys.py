"""The import cache keys read what their step reads (BUG cache-keys): a change in an unrelated importer file keeps the key; a change in a function
the step is computed by changes it; a new dependency of the step that is on no named list fails here, naming it. Run from rust-prototype/tools/letsgo:
python -I -m pytest -q test_import_cache_keys.py"""
import os
import shutil
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_cache  # noqa: E402
import step_reach  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
F = 'import_letsgo_field'
DOOR_ROOTS = [(F, 'door_table'), (F, 'plan')]
RELEASED_ROOTS = [(F, 'released_tree_cut'), (F, 'add_roof_heights'), (F, 'released_door_panels'), (F, 'world'), ('mips', 'rewrite_glb'), ('mips', 'rehash_manifest'),
                  (F, 'released_cache_restore'), (F, 'released_cache_store'), (F, 'released_cache_snapshot'), (F, 'keep_entries')]


@pytest.fixture
def copy(tmp_path):
    """A copy of tools/letsgo and tools/letsgo_released (and the data files) to edit: {'letsgo': path}."""
    root = tmp_path / 'tools'
    shutil.copytree(HERE, root / 'letsgo', ignore=shutil.ignore_patterns('__pycache__', 'test_*.py', '*.pyc'))
    shutil.copytree(os.path.join(HERE, '..', 'letsgo_released'), root / 'letsgo_released', ignore=shutil.ignore_patterns('__pycache__', '*.pyc'))
    return str(root / 'letsgo')


def _edit(folder, module, old, new):
    path = os.path.join(folder, module + '.py')
    with open(path, encoding='utf-8') as f:
        s = f.read()
    assert old in s, (module, old)
    with open(path, 'w', encoding='utf-8') as f:
        f.write(s.replace(old, new, 1))


@pytest.mark.parametrize('digest, names', [(import_cache.door_table_digest, import_cache.DOOR_TABLE_FUNCTIONS),
                                           (import_cache.released_digest, import_cache.RELEASED_FUNCTIONS)])
def test_an_unrelated_importer_change_keeps_the_key_and_a_named_one_changes_it(copy, digest, names):
    base = digest(copy)
    # an unrelated function of a module the step reads (a rule the step does not call), and a whole unrelated file
    with open(os.path.join(copy, 'area_rules.py'), 'a', encoding='utf-8') as f:
        f.write('\n\ndef _unrelated_new_rule():\n    return 1\n')
    with open(os.path.join(copy, 'a_new_rule_file.py'), 'w', encoding='utf-8') as f:
        f.write('X = 1\n')
    assert digest(copy) == base, 'an unrelated change moved the key'
    # a function the step is computed by: its first statement gains a line
    m, q = next((m, q) for m, q in names if '.' not in q and m == 'world_fit')
    import ast
    path = os.path.join(copy, m + '.py')
    src = open(path, encoding='utf-8').read()
    node = next(n for n in ast.parse(src).body if isinstance(n, ast.FunctionDef) and n.name == q)
    last = node.body[-1]
    assert last.lineno > node.lineno, 'pick a function with a body on its own lines'
    lines = src.split('\n')
    lines.insert(last.lineno - 1, ' ' * last.col_offset + '_changed = 1')
    open(path, 'w', encoding='utf-8').write('\n'.join(lines))
    assert digest(copy) != base, 'a change in %s.%s did not move the key' % (m, q)


def test_the_version_constants_move_the_keys(monkeypatch):
    a, b = import_cache.door_table_digest(), import_cache.released_digest()
    monkeypatch.setattr(import_cache, 'DOOR_TABLE_CACHE_VERSION', 99)
    monkeypatch.setattr(import_cache, 'RELEASED_CACHE_VERSION', 99)
    assert import_cache.door_table_digest() != a and import_cache.released_digest() != b


def test_a_data_file_the_step_reads_moves_the_key(copy):
    base = import_cache.door_table_digest(copy)
    with open(os.path.join(copy, import_cache.DOOR_TABLE_DATA[0]), 'a', encoding='utf-8') as f:
        f.write(' ')
    assert import_cache.door_table_digest(copy) != base


def test_a_pinned_released_file_moves_only_the_released_key(copy):
    door, rel = import_cache.door_table_digest(copy), import_cache.released_digest(copy)
    pinned = os.path.join(copy, '..', 'letsgo_released', 'world_fit.py')
    with open(pinned, 'a', encoding='utf-8') as f:
        f.write('\n# changed\n')
    assert import_cache.door_table_digest(copy) == door and import_cache.released_digest(copy) != rel


@pytest.mark.parametrize('roots, names, what', [(DOOR_ROOTS, import_cache.DOOR_TABLE_FUNCTIONS, 'DOOR_TABLE_FUNCTIONS'),
                                                (RELEASED_ROOTS, import_cache.RELEASED_FUNCTIONS, 'RELEASED_FUNCTIONS')])
def test_every_function_the_step_calls_is_on_its_named_list(roots, names, what):
    """A new dependency is noticed: a function the call path reaches that the list lacks fails, named. Rule modules (wet, trees, stone, fence...) too."""
    missing = sorted(set(step_reach.call_path(roots, HERE)) - set(names) - {m for m in names if False})
    missing = [x for x in missing if x[0] != 'import_cache']
    assert not missing, 'import_cache.%s lacks %s (the step now calls them: add them, and bump the version if unsure)' % (what, missing)


def test_the_named_lists_name_only_functions_that_exist():
    for m, q in import_cache.DOOR_TABLE_FUNCTIONS + import_cache.RELEASED_FUNCTIONS:
        step_reach.source_of(m, q, HERE)


def test_prune_keeps_the_two_newest_of_a_name(tmp_path):
    for i in range(4):
        p = tmp_path / ('door-table-%d' % i)
        p.write_bytes(b'x')
        os.utime(p, (1000 + i, 1000 + i))
    (tmp_path / 'released-a').mkdir()
    (tmp_path / 'released-a' / 'f').write_bytes(b'y')
    other = tmp_path / 'file-hashes.json'
    other.write_bytes(b'{}')
    import_cache.prune(str(tmp_path), 'door-table')
    left = sorted(os.listdir(tmp_path))
    assert left == ['door-table-2', 'door-table-3', 'file-hashes.json', 'released-a'], left
