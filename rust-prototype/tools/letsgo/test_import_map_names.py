"""import_map draws a map's own models in a loop and its sea after it. A map with no model of its own (every Sevii island, the maps on a laid sea)
never enters that loop, so what the loop defines does not exist for it: 12-21 the sea's call asked for the loop's `tree_clip` and every such map failed."""
import ast
import builtins
import os

SOURCE = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py')


def loop_helpers_used_outside(source, function='import_map', helper='tree_clip'):
    """The names of the functions defined (def) inside the loop that defines `helper` which `function` also reads outside that loop, before or without
    binding them there."""
    tree = ast.parse(source)
    fn = next(n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name == function)
    loops = [n for n in ast.walk(fn) if isinstance(n, ast.For) and any(isinstance(b, ast.FunctionDef) and b.name == helper for b in ast.walk(n))]
    loop = max(loops, key=lambda n: n.end_lineno - n.lineno)
    helpers = {b.name for b in ast.walk(loop) if isinstance(b, ast.FunctionDef)}
    inside = {id(n) for n in ast.walk(loop)}
    outside = [n for n in ast.walk(fn) if id(n) not in inside]
    bound = {n.id for n in outside if isinstance(n, ast.Name) and isinstance(n.ctx, ast.Store)}
    bound |= {n.name for n in outside if isinstance(n, ast.FunctionDef)}
    bound |= {a.arg for n in outside if isinstance(n, (ast.FunctionDef, ast.Lambda)) for a in n.args.args + n.args.kwonlyargs}
    return sorted({n.id for n in outside if isinstance(n, ast.Name) and isinstance(n.ctx, ast.Load) and n.id in helpers} - bound)


def test_the_sea_of_a_map_without_a_model_asks_for_nothing_the_model_loop_defines():
    assert loop_helpers_used_outside(open(SOURCE, encoding='utf-8').read(), helper='drop') == []


def test_the_reader_sees_a_helper_of_the_loop_used_after_it():
    source = 'def import_map(mds):\n    for md in mds:\n        def tree_clip(n):\n            return n\n        use(tree_clip)\n    use(tree_clip)\n'
    assert loop_helpers_used_outside(source) == ['tree_clip']
    assert loop_helpers_used_outside(source.replace('    use(tree_clip)\n', '    use(None)\n', 2).replace('        use(None)', '        use(tree_clip)')) == []


def names_never_bound(source):
    """{name: line} of every name `source` reads that nothing in it binds: a merge that drops an import or a variable's first line leaves one."""
    tree = ast.parse(source)
    bound = set(dir(builtins)) | {'__file__', '__name__', '__doc__'}
    for n in ast.walk(tree):
        if isinstance(n, (ast.Import, ast.ImportFrom)):
            bound |= {(a.asname or a.name).split('.')[0] for a in n.names}
        elif isinstance(n, (ast.FunctionDef, ast.ClassDef, ast.AsyncFunctionDef)):
            bound.add(n.name)
        elif isinstance(n, ast.Name) and not isinstance(n.ctx, ast.Load):
            bound.add(n.id)
        elif isinstance(n, ast.arg):
            bound.add(n.arg)
        elif isinstance(n, ast.ExceptHandler) and n.name:
            bound.add(n.name)
        elif isinstance(n, ast.Global):
            bound |= set(n.names)
    return {n.id: n.lineno for n in ast.walk(tree) if isinstance(n, ast.Name) and isinstance(n.ctx, ast.Load) and n.id not in bound}


def test_the_importer_reads_no_name_that_nothing_binds():
    """12-22: a join dropped `block_fit`, `tile_colour` and three more from the import line, and a later merge read `forced_tree_cells` with no first line."""
    folder = os.path.dirname(SOURCE)
    for f in sorted(os.listdir(folder)):
        if f.endswith('.py') and not f.startswith('test_'):
            with open(os.path.join(folder, f), encoding='utf-8') as fh:
                assert names_never_bound(fh.read()) == {}, f
