"""A name no code sets is found before a player's Setup finds it: import_letsgo_kit.main() read `area` at seven places and nothing set it, and
every Setup that made the kit from the start stopped there. Plain Python (symtable), since the tools' own Python holds no linter.
usage: python -m pytest test_no_name_is_undefined.py
"""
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


def test_no_importer_reads_a_name_no_code_sets():
    found = {}
    for folder, dirs, files in os.walk(HERE):
        dirs[:] = [d for d in dirs if d not in ('work', '__pycache__')]
        for f in files:
            if f.endswith('.py'):
                path = os.path.join(folder, f)
                with open(path, encoding='utf-8-sig') as fh:
                    names = undefined(fh.read(), path)
                if names:
                    found[os.path.relpath(path, HERE)] = names
    assert not found, found
