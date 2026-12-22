"""setup-copy-rename rec 9 (speed review): the borders pass reserves each map's OWN kept peak, by name ("borders:<map>"), in a process of its own,
as the wet rules do (setup-memory-gate). Read from the importer's source (it needs the game's files to run); a pure speed-up: the files made are the same."""
import ast
import os

HERE = os.path.dirname(os.path.abspath(__file__))


def _tree():
    with open(os.path.join(HERE, 'import_letsgo_field.py'), encoding='utf-8') as f:
        return ast.parse(f.read())


def _function(tree, name):
    return next(n for n in ast.walk(tree) if isinstance(n, ast.FunctionDef) and n.name == name)


def _run_ordered_call(fn, gate):
    # changed on purpose: on the line a pass is found by its named gate (gate='borders', gate='wet'), no longer by the Guard its first argument had
    for n in ast.walk(fn):
        if isinstance(n, ast.Call) and getattr(n.func, 'attr', '') == 'run_ordered' and any(k.arg == 'gate' and getattr(k.value, 'value', None) == gate for k in n.keywords):
            return n
    raise AssertionError('no run_ordered call for the gate ' + gate)


def test_the_borders_pass_keeps_and_reserves_each_maps_own_figure_in_a_process_of_its_own():
    call = _run_ordered_call(_function(_tree(), 'over_neighbour_pass'), "borders")
    kw = {k.arg: k.value for k in call.keywords}
    assert 'unit_key' in kw, 'the borders pass names each unit for the gate'
    assert 'fresh' in kw and getattr(kw['fresh'], 'value', None) is True, 'a process for each map: its peak is its own'


def test_the_unit_key_of_a_map_is_borders_colon_its_name():
    tree = _tree()
    key = _function(tree, 'border_key')
    ns = {}
    exec(compile(ast.Module([key], []), 'k', 'exec'), ns)
    assert ns['border_key'](('out', 'Route7', [])) == 'borders:Route7'
    wet = _run_ordered_call(_function(tree, 'water_pass'), "wet")
    assert 'wet:' in ast.dump({k.arg: k.value for k in wet.keywords}['unit_key']), 'the wet rules keep theirs under another name: they never meet'
