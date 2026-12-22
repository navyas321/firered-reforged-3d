"""step_reach reads, parses and walks each importer file once per run, and its function sources are the text ast.get_source_segment gives
(the released key's 14 s alone in the import's parent). Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_step_reach_once.py"""
import ast
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_cache  # noqa: E402
import step_reach  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))


def _reference_digest(names, folder):
    """named_digest as it was: each source cut by ast.get_source_segment from the whole text, a module built for every name."""
    import hashlib
    h = hashlib.sha256()
    for m, q in sorted(names):
        mod = step_reach._Mod(folder, m)
        node = mod.defs.get(q.split('.')[0])
        if '.' in q:
            node = next(n for n in node.body if isinstance(n, ast.FunctionDef) and n.name == q.split('.')[1])
        seg = lambda n: ast.get_source_segment(mod.src, n, padded=False) or ast.dump(n)      # noqa: E731
        h.update(('%s.%s\n%s\n' % (m, q, seg(node))).encode())
        used = sorted({n.id for n in ast.walk(node) if isinstance(n, ast.Name) and isinstance(mod.defs.get(n.id), list)})
        for u in used:
            for a in mod.defs[u]:
                h.update(('%s:%s=%s\n' % (m, u, seg(a))).encode())
    return h.hexdigest()


def test_the_digests_are_those_of_the_whole_text_cut():
    for names in (import_cache.DOOR_TABLE_FUNCTIONS, import_cache.RELEASED_FUNCTIONS):
        assert step_reach.named_digest(names, HERE) == _reference_digest(names, HERE)


def test_every_node_of_a_module_is_cut_as_ast_cuts_it():
    mod = step_reach._Mod(HERE, 'step_reach')
    nodes = [n for n in ast.walk(mod.tree) if hasattr(n, 'end_lineno') and hasattr(n, 'lineno')]
    assert len(nodes) > 500
    for n in nodes:
        assert step_reach._source_segment(mod, n) == ast.get_source_segment(mod.src, n, padded=False)


def test_a_module_is_built_once_and_a_changed_file_is_read_again(tmp_path):
    folder = str(tmp_path)
    path = tmp_path / 'm.py'
    path.write_text('def f():\n    return 1\n', encoding='utf-8')
    first = step_reach.source_of('m', 'f', folder)
    assert step_reach.source_of('m', 'f', folder)[2] is first[2]
    assert first[0].endswith('return 1')
    path.write_text('def f():\n    return 22\n', encoding='utf-8')
    again = step_reach.source_of('m', 'f', folder)
    assert again[2] is not first[2] and again[0].endswith('return 22')


def test_the_whole_reach_is_walked_once_for_all_maps_and_again_when_a_file_changed(tmp_path, monkeypatch):
    folder = str(tmp_path)
    (tmp_path / 'm.py').write_text('def f():\n    return 1\n', encoding='utf-8')
    walks = []
    reach = step_reach.reach
    monkeypatch.setattr(step_reach, 'reach', lambda *a: walks.append(1) or reach(*a))
    first = step_reach.digest([('m', 'f')], folder)
    assert [step_reach.digest([('m', 'f')], folder) for _ in range(160)] == [first] * 160 and len(walks) == 1
    (tmp_path / 'm.py').write_text('def f():\n    return 22\n', encoding='utf-8')
    assert step_reach.digest([('m', 'f')], folder) != first and len(walks) == 2
