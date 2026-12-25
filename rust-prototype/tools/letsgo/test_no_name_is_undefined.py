"""A name no code sets is found before a player's Setup finds it: import_letsgo_kit.main() read `area` at seven places and nothing set it, and
every Setup that made the kit from the start stopped there. Plain Python (symtable), since the tools' own Python holds no linter.
usage: python -m pytest test_no_name_is_undefined.py
"""
import ast
import builtins
import os
import symtable

HERE = os.path.dirname(os.path.abspath(__file__))
OF_EVERY_MODULE = set(dir(builtins)) | {'__file__', '__name__', '__doc__', '__package__', '__spec__', '__path__', '__builtins__',
                                        '__annotations__', '__loader__', '__cached__', '__class__', '__module__', '__qualname__'}


def undefined(source, path):
    """The names `source` reads that no scope of it can have set: not a local or an enclosing function's, not the module's, not built in."""
    top = symtable.symtable(source, path, 'exec')
    scopes, at = [top], 0
    while at < len(scopes):
        scopes += scopes[at].get_children()
        at += 1
    module = {s.get_name() for s in top.get_symbols() if s.is_assigned() or s.is_imported() or s.is_namespace()}
    module |= {s.get_name() for t in scopes for s in t.get_symbols() if s.is_declared_global() and s.is_assigned()}
    read = {s.get_name() for t in scopes for s in t.get_symbols() if s.is_referenced() and (t is top or s.is_global() and not s.is_local())}   # (a function named `top` reads as the module to symtable)
    return sorted(read - module - OF_EVERY_MODULE)


def test_the_check_finds_a_name_no_code_sets():
    source = 'import os\ndef beside():\n    area = 1\n    return area\ndef main():\n    beside()\n    return os.path.join(area, "x")\n'
    assert undefined(source, 'made-up.py') == ['area']
    assert undefined('def top(r):\n    r = r + 1\n    return r\n', 'made-up.py') == []


COMPREHENSIONS = (ast.ListComp, ast.SetComp, ast.GeneratorExp, ast.DictComp)
ASSIGNS = (ast.Assign, ast.AugAssign, ast.AnnAssign)


def read_before_set(source):
    """(function, name) of each local a function reads above the first line that can set it, outside a loop that sets it: UnboundLocalError
    at run time. (A name set in one branch only, or in a loop that may run no time, is not asked: 35 sound places here look the same.)"""
    out = []
    for f in ast.walk(ast.parse(source)):
        if not isinstance(f, (ast.FunctionDef, ast.AsyncFunctionDef)):
            continue
        reads, sets, outer = [], {}, {a.arg for a in ast.walk(f.args) if isinstance(a, ast.arg)}

        def go(n, loops, hidden, end, start=(0, 0)):
            if isinstance(n, ast.stmt):
                start = (n.lineno, n.col_offset)
            if isinstance(n, ast.NamedExpr):      # (set before anything of its statement reads it: `w if (w := a) else b`)
                sets.setdefault(n.target.id, []).append((start, loops))
                go(n.value, loops, hidden, None, start)
                return
            if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
                sets.setdefault(n.name, []).append(((n.lineno, 0), loops))
                return
            if isinstance(n, ast.Lambda):
                return
            if isinstance(n, (ast.Global, ast.Nonlocal)):
                outer.update(n.names)
            if isinstance(n, (ast.For, ast.AsyncFor, ast.While)):
                loops = loops + (n,)
            if isinstance(n, COMPREHENSIONS):
                hidden = hidden | {x.id for g in n.generators for x in ast.walk(g.target) if isinstance(x, ast.Name)}
            if isinstance(n, ASSIGNS):
                end = (n.end_lineno, n.end_col_offset)          # (set when the whole statement is done)
                if isinstance(n, ast.AugAssign) and isinstance(n.target, ast.Name):
                    reads.append((n.target.id, (n.lineno, n.col_offset), loops))
            stored = [n.id] if isinstance(n, ast.Name) and not isinstance(n.ctx, ast.Load) else []
            if isinstance(n, (ast.Import, ast.ImportFrom)):
                stored = [(a.asname or a.name).split('.')[0] for a in n.names]
            if isinstance(n, ast.ExceptHandler) and n.name:
                stored = [n.name]
            for name in stored:
                if name not in hidden:
                    sets.setdefault(name, []).append((end or (n.lineno, n.col_offset), loops))
            if isinstance(n, ast.Name) and isinstance(n.ctx, ast.Load) and n.id not in hidden:
                reads.append((n.id, (n.lineno, n.col_offset), loops))
            for child in ast.iter_child_nodes(n):
                go(child, loops, hidden, None if isinstance(child, ast.stmt) else end, start)

        for statement in f.body:
            go(statement, (), set(), None)
        for name, at, loops in reads:
            if name in sets and name not in outer and at < min(p for p, _ in sets[name]) and not any(set(loops) & set(l) for _, l in sets[name]):
                out.append((f.name, name))
    return sorted(set(out))


def test_the_check_finds_a_name_read_before_it_is_set():
    assert read_before_set('def f():\n    g(area)\n    area = 1\n') == [('f', 'area')]
    assert read_before_set('def f():\n    n += 1\n') == [('f', 'n')]
    assert read_before_set('def f():\n    x = x + 1\n') == [('f', 'x')]
    assert read_before_set('def f(a):\n    for i in a:\n        if i:\n            g(last)\n        last = i\n') == []
    assert read_before_set('def f(a):\n    return {"k": w} if (w := a) else [v for v in a]\n') == []
    assert undefined('def f():\n    import os\ndef g():\n    return os\n', 'made-up.py') == ['os']


def test_no_importer_reads_a_local_before_it_is_set():
    found = {path: got for path, source in sources() if (got := read_before_set(source))}
    assert not found, found


def sources():
    for folder, dirs, files in os.walk(HERE):
        dirs[:] = [d for d in dirs if d not in ('work', '__pycache__')]
        for f in files:
            if f.endswith('.py'):
                path = os.path.join(folder, f)
                with open(path, encoding='utf-8-sig') as fh:
                    yield os.path.relpath(path, HERE), fh.read()


def test_no_importer_reads_a_name_no_code_sets():
    found = {path: got for path, source in sources() if (got := undefined(source, path))}
    assert not found, found
