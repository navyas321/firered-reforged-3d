"""The harbour's own hole marks stay the harbour's. 12-21: the cells the donor sea has no sheet on were kept under the name of the pier's hole marks (`holes`), so the walkway's
plan read a list of cells as the marks, and the S.S. Anne's dock ended with "'tuple' object does not support item assignment": the map was not made. No test makes the
dock (it needs the Let's Go files), so this reads the function: a grid one step fills and a later step reads is bound once."""
import ast
import os

HERE = os.path.dirname(os.path.abspath(__file__))


def bindings(func, name):
    """The lines of `func`'s own body (functions inside it have their own names) that bind `name`."""
    out, todo = [], list(func.body)
    while todo:
        node = todo.pop()
        if isinstance(node, (ast.FunctionDef, ast.Lambda, ast.ListComp, ast.SetComp, ast.DictComp, ast.GeneratorExp)):
            continue
        if isinstance(node, ast.Name) and node.id == name and isinstance(node.ctx, ast.Store):
            out.append(node.lineno)
        todo.extend(ast.iter_child_nodes(node))
    return sorted(out)


def test_the_harbours_height_grid_and_hole_marks_are_bound_once():
    src = open(os.path.join(HERE, 'import_letsgo_field.py'), encoding='utf-8').read()
    dock = next(f for f in ast.parse(src).body if isinstance(f, ast.FunctionDef) and f.name == 'make_exterior')
    for name in ('holes', 'grid', 'res'):
        assert len(bindings(dock, name)) == 1, (name, 'bound at', bindings(dock, name))
