"""Every function one import tool calls in another is there. 12-22: the join of two half gates was taken out with `scene_ground.mirror_glb`, which the Safari
Zone's gate house still called: no test ran that line, and the map stopped in the import."""
import ast
import os

HERE = os.path.dirname(os.path.abspath(__file__))


def missing(sources):
    """(module, line, name) of each `module.name` in `sources` (module -> text) whose module, one of the sources, does not hold the name."""
    trees = {m: ast.parse(text) for m, text in sources.items()}
    held, open_ended = {}, set()
    for m, tree in trees.items():
        names = held[m] = set()
        for n in ast.walk(tree):
            if isinstance(n, (ast.FunctionDef, ast.ClassDef)):
                names.add(n.name)
            elif isinstance(n, ast.Name) and isinstance(n.ctx, ast.Store):
                names.add(n.id)
            elif isinstance(n, (ast.Import, ast.ImportFrom)):
                names.update((a.asname or a.name).split('.')[0] for a in n.names)
                if any(a.name == '*' for a in n.names):
                    open_ended.add(m)
    out = []
    for m, tree in trees.items():
        known = {a.asname or a.name: a.name for n in ast.walk(tree) if isinstance(n, ast.Import) for a in n.names if a.name in sources}
        own = {n.id for n in ast.walk(tree) if isinstance(n, ast.Name) and isinstance(n.ctx, ast.Store)}
        own |= {a.arg for n in ast.walk(tree) if isinstance(n, ast.arguments) for a in n.args + n.kwonlyargs}
        for n in ast.walk(tree):
            if isinstance(n, ast.Attribute) and isinstance(n.value, ast.Name) and n.value.id in known and n.value.id not in own:
                target = known[n.value.id]
                if target not in open_ended and n.attr not in held[target] and not n.attr.startswith('__'):
                    out.append((m, n.lineno, '%s.%s' % (target, n.attr)))
    return out


def test_a_call_to_a_function_that_is_gone_is_found():
    assert missing({'a': 'def here():\n    pass\n', 'b': 'import a\na.here()\na.gone()\n'}) == [('b', 3, 'a.gone')]


def test_every_name_one_import_tool_takes_from_another_is_there():
    sources = {}
    for f in sorted(os.listdir(HERE)):
        if f.endswith('.py') and not f.startswith('test_'):
            with open(os.path.join(HERE, f), encoding='utf-8') as fh:
                sources[f[:-3]] = fh.read()
    assert not missing(sources)
