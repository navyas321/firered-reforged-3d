"""A map's import depends on nothing a process kept from an earlier map (R1; row setup-areas-stage-chain, D-916).
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_map_state.py"""
import ast
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_field as f  # noqa: E402


class Models:
    """The one thing building_of asks of models: the boxes of a record's parts."""

    def boxes(self, rec):
        return rec['boxes']


def model():
    """One Let's Go model both maps use: two doors in one building (every part touches the next), each door standing nearer one half."""
    part = lambda key, x0, x1, kind='building': dict(key=key, kind=kind, bbox=(x0, x1, 0.0, 2.0), path='obj/b/%s' % key)
    boxes = [part(1, 0.0, 2.0), part(2, 2.0, 4.0), part(3, 4.0, 6.0), part(4, 0.5, 0.9, 'door'), part(5, 5.1, 5.5, 'door')]
    d1 = dict(node='d1', centre=(0.7, 2.0), bbox=(0.5, 0.9, 1.8, 2.0), parts=[4], kind='house')
    d2 = dict(node='d2', centre=(5.3, 2.0), bbox=(5.1, 5.5, 1.8, 2.0), parts=[5], kind='house')
    return dict(name='town_x', boxes=boxes, doors=[d1, d2]), d1, d2


def test_the_doors_a_process_kept_from_an_earlier_map_change_a_later_maps_building():
    # What the process held after map A (the doors paired to two DIFFERENT places) cuts the building between them for any later map using the model:
    rec, d1, d2 = model()
    f.reset_map_state()
    alone = set(f.building_of(Models(), rec, d1))
    f.reset_map_state()
    f._DOOR_MAPS[f.door_key(rec, d1)] = 'house_a'
    f._DOOR_MAPS[f.door_key(rec, d2)] = 'house_b'
    left_by_map_a = set(f.building_of(Models(), rec, d1))
    f.reset_map_state()
    assert left_by_map_a != alone, 'the state still acts (the test would prove nothing if it did not)'


def test_a_map_imported_after_another_in_one_process_is_made_as_it_is_alone():
    rec, d1, d2 = model()
    f.reset_map_state()
    alone = set(f.building_of(Models(), rec, d1))
    # map A runs: its pass 1 leaves its doors' places behind
    f.reset_map_state()
    f._DOOR_MAPS[f.door_key(rec, d1)] = 'house_a'
    f._DOOR_MAPS[f.door_key(rec, d2)] = 'house_b'
    f.building_of(Models(), rec, d1)
    # map B begins (import_map's first act), then asks the same model for the same door
    f.reset_map_state()
    assert set(f.building_of(Models(), rec, d1)) == alone
    assert not f._DOOR_MAPS


def test_import_map_empties_the_map_state_before_anything_else():
    tree = ast.parse(open(os.path.join(HERE, 'import_letsgo_field.py'), encoding='utf-8').read())
    fn = next(n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name == 'import_map')
    body = [n for n in fn.body if not (isinstance(n, ast.Expr) and isinstance(n.value, ast.Constant))]      # past the docstring
    first = body[0]
    assert isinstance(first, ast.Expr) and isinstance(first.value, ast.Call) and getattr(first.value.func, 'id', None) == 'reset_map_state', ast.dump(first)[:120]


# Every module-level dict, list or set of the scenery importer's modules that a function writes to, and why it is not state a map leaves for the next
# (found by reading each writer, row setup-areas-stage-chain, PR 2). A new one must be added here with its reason: a map must never depend on the
# maps a process made before it.
KNOWN = {
    ('import_letsgo_field.py', '_DOOR_MAPS'): 'reset when a map begins (reset_map_state)',
    ('import_letsgo_field.py', '_BUILDINGS'): 'reset when a map begins (reset_map_state) and after each model',
    ('import_letsgo_field.py', '_THING_TRIS'): 'keyed by the fill thing files of the map in its own work folder; cleared after each map (main)',
    ('import_letsgo_field.py', '_AREA_GROUND'): 'cache of an area file read: the same for every map',
    ('import_letsgo_field.py', '_AREA_THINGS'): 'cache of an area model read: the same for every map',
    ('import_letsgo_field.py', 'SHIPS'): 'a harbour adds its own entry from the fixed entry it is like; read only for that harbour',
    ('area_rules.py', '_STRICT_FILL'): 'set for one call of fill() and reset in its finally',
    ('world_fit.py', '_lattice'): 'cache of a pure function of its argument',
    ('world_fit.py', '_mean_cache'): 'cache of a model file read by its path',
    ('scenery_kinds.py', '_cache'): 'cache of a table file read',
    ('scenery_kinds.py', '_table'): 'a table file read once',
    ('gf2glb.py', '_OWNERS'): 'cache of tree_crowns.owners of a mesh object, kept with the mesh itself so its id cannot be reused: a pure function of the mesh',
}
MODULES = ['import_letsgo_field.py', 'area_rules.py', 'world_fit.py', 'stand_in.py', 'gf2glb.py', 'terrain.py', 'lane_fit.py', 'wall_faces.py',
           'glb_merge.py', 'scenery_kinds.py', 'register_areas.py', 'mips.py', 'gfbmdl.py', 'gfpak.py', 'bntx.py', 'ledge_rule.py']
MUTATORS = {'append', 'extend', 'update', 'add', 'setdefault', 'clear', 'pop', 'popitem', 'remove', 'discard', 'insert', 'sort', 'reverse'}


def written_module_state(path):
    tree = ast.parse(open(os.path.join(HERE, path), encoding='utf-8').read())
    names = set()
    for n in tree.body:
        if isinstance(n, ast.Assign):
            v, targets = n.value, [t.id for t in n.targets if isinstance(t, ast.Name)]
        elif isinstance(n, ast.AnnAssign) and isinstance(n.target, ast.Name) and n.value is not None:
            v, targets = n.value, [n.target.id]
        else:
            continue
        if isinstance(v, (ast.Dict, ast.List, ast.Set, ast.DictComp, ast.ListComp, ast.SetComp)) or \
           (isinstance(v, ast.Call) and getattr(v.func, 'id', getattr(v.func, 'attr', '')) in ('dict', 'list', 'set', 'defaultdict', 'OrderedDict', 'Counter')):
            names.update(targets)
    written = set()
    for fn in ast.walk(tree):
        if not isinstance(fn, (ast.FunctionDef, ast.Lambda)):
            continue
        for n in ast.walk(fn):
            if isinstance(n, ast.Global):
                written.update(n.names)
            if isinstance(n, ast.Call) and isinstance(n.func, ast.Attribute) and n.func.attr in MUTATORS and isinstance(n.func.value, ast.Name):
                written.add(n.func.value.id)
            if isinstance(n, (ast.Assign, ast.AugAssign)):
                for t in (n.targets if isinstance(n, ast.Assign) else [n.target]):
                    if isinstance(t, ast.Subscript) and isinstance(t.value, ast.Name):
                        written.add(t.value.id)
    return {n for n in written if n in names or n in {k[1] for k in KNOWN if k[0] == path}}


def test_every_module_level_container_a_function_writes_is_listed_with_why_it_is_no_leak():
    found = {(m, n) for m in MODULES for n in written_module_state(m)}
    assert found == set(KNOWN), 'new or gone: %s' % sorted(found ^ set(KNOWN))


if __name__ == '__main__':
    for name, fn in list(globals().items()):
        if name.startswith('test_'):
            fn()
    print('ok')
