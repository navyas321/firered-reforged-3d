"""A name assigned anywhere in a Python function is local in the whole function: `turned = sorted(...)` in import_letsgo_rooms.make_rooms made every
call of the module's turned(...) earlier in make_rooms raise UnboundLocalError (the rooms import would have stopped at the first room). The check: no function
of a module assigns a name that is also a module-level function the same function calls. No game files: reads the module's source."""
import ast
import glob
import os

HERE = os.path.dirname(os.path.abspath(__file__))


def shadowed(path):
    """[(function, name, line of the first call, line of the first assignment)] for each function that assigns (binds in its own scope) a name that is also a
    module-level function and calls it on an earlier line than the first assignment."""
    tree = ast.parse(open(path, encoding='utf-8').read(), path)
    top = {n.name for n in tree.body if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef))}
    out = []
    for fn in ast.walk(tree):
        if not isinstance(fn, (ast.FunctionDef, ast.AsyncFunctionDef)):
            continue
        bound, calls, own = {}, {}, set()
        stack = list(ast.iter_child_nodes(fn))
        while stack:                      # this function's own scope: not into nested functions or classes (they bind their own)
            n = stack.pop()
            if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef, ast.Lambda, ast.ClassDef)):
                if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
                    bound.setdefault(n.name, n.lineno)
                continue
            if isinstance(n, ast.Name) and isinstance(n.ctx, (ast.Store, ast.Del)):
                bound[n.id] = min(bound.get(n.id, n.lineno), n.lineno)
            elif isinstance(n, ast.Call) and isinstance(n.func, ast.Name):
                calls[n.func.id] = min(calls.get(n.func.id, n.lineno), n.lineno)
            elif isinstance(n, (ast.Global, ast.Nonlocal)):
                own.update(n.names)
            stack.extend(ast.iter_child_nodes(n))
        for name in sorted(top & set(bound) & set(calls) - own - {fn.name}):
            if calls[name] < bound[name]:       # a call that comes before the first binding reads the unbound local
                out.append((fn.name, name, calls[name], bound[name]))
    return out


def test_import_letsgo_rooms_assigns_no_name_of_a_function_it_calls():
    assert shadowed(os.path.join(HERE, 'import_letsgo_rooms.py')) == []


def test_the_check_sees_the_turned_case():
    src = "def turned(a):\n    return a\n\ndef make(x):\n    y = turned(x)\n    if y:\n        turned = sorted(x)\n    return turned\n"
    p = os.path.join(os.environ.get('TEMP', HERE), 'shadow_probe_34.py')
    open(p, 'w').write(src)
    try:
        assert shadowed(p) == [('make', 'turned', 5, 7)]
    finally:
        os.remove(p)


if __name__ == '__main__':
    for f in sorted(glob.glob(os.path.join(HERE, '*.py'))):
        for row in shadowed(f):
            print(os.path.basename(f), *row)
