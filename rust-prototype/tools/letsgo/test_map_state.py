"""A map's import depends on nothing a process kept from an earlier map (R1; row setup-areas-stage-chain, D-916).
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_map_state.py"""
import ast
import os
import sys

import pytest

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
    ('gf2glb.py', '_SOURCES'): 'the whole mesh\'s tables a kept sub-mesh reads, keyed by the mesh object and checked against it; emptied after every map (gf2glb.clear_caches)',
    ('gf2glb.py', '_KEPT'): 'the sub-mesh of the parts kept, keyed by the same and the parts taken; emptied after every map (gf2glb.clear_caches)',
    ('import_letsgo_field.py', '_DOOR_MAPS'): 'reset when a map begins (reset_map_state)',
    ('import_letsgo_field.py', '_BLOCK_TILES'): 'keyed by the world table it was read from: the same value for every map of a run, never a map\'s own',
    ('import_letsgo_field.py', '_BUILDINGS'): 'reset when a map begins (reset_map_state) and after each model',
    ('import_letsgo_field.py', '_SLIDE_MEMO'): 'a map\'s own placements, held with the map\'s fm and ground and dropped when either is another object; reset when a map begins (reset_map_state)',
    ('import_letsgo_field.py', '_KEY_GLOBALS'): 'the reach digest, read once per process from the tools and never changed by a map',
    ('import_letsgo_field.py', '_OWN_MAP'): 'set to the map at the start of its pass 1, before any building is read (OB-1); no map reads another maps value',
    ('import_letsgo_field.py', '_THING_TRIS'): 'keyed by the fill thing files of the map in its own work folder; emptied after every map (reset_process_state)',
    ('import_letsgo_field.py', '_AREA_GROUND'): 'cache of an area file read; emptied after every map (reset_process_state)',
    ('import_letsgo_field.py', '_AREA_THINGS'): 'cache of an area model read; emptied after every map (reset_process_state)',
    ('import_letsgo_field.py', '_SEA_ROCK'): 'Let\'s Go\'s one sea rock, the same for every map, kept per work folder and cut again if its file is gone',
    ('import_letsgo_field.py', 'SHIPS'): 'a harbour adds its own entry from the fixed entry it is like; read only for that harbour',
    ('area_rules.py', '_STRICT_FILL'): 'set for one call of fill() and reset in its finally',
    ('world_fit.py', '_lattice'): 'cache of a pure function of its argument',
    ('area_rules.py', '_TRI_ARRAYS'): 'a part\'s triangles as arrays (and their centres), a pure function of the list it is held WITH (so its id cannot be reused), per process; at most 400,000 triangles are held, past that the table is emptied',
    ('world_fit.py', '_mean_cache'): 'cache of a model file read by its path',
    ('scenery_kinds.py', '_cache'): 'cache of a table file read',
    ('scenery_kinds.py', '_table'): 'a table file read once',
    ('scenery_kinds.py', '_node_memo'): 'the answers of is_door_node/is_sign_node for a node path: a pure function of the path and the table file, so no map reads another map\'s state in it; dropped when the table\'s name list is another list',
    ('gf2glb.py', '_OWNERS'): 'cache of tree_crowns.owners of a mesh object, kept with the mesh itself so its id cannot be reused: a pure function of the mesh; emptied after every map (gf2glb.clear_caches)',
    ('gf2glb.py', '_PICTURES'): 'cache of the KTX2 bytes mips.picture made of a picture file, keyed by its path as read_file is: a pure function of those bytes; emptied after every map (gf2glb.clear_caches)',
    ('gf2glb.py', '_PENDING'): 'the crown searches a map gave its helpers (prefetch_owners), one per mesh of a model read, keyed by id(mesh), only the future (the mesh is not held): dropped after every map (gf2glb.clear_caches -> stop_prefetch)',
    ('gf2glb.py', '_POOL'): 'the helpers of this process, one pool made on first use: stopped and dropped after every map (gf2glb.clear_caches -> stop_prefetch)',
    ('gf2glb.py', 'SEATED'): 'a count for the import log only (C39b: the parts the last convert set down on the reshaped ground): import_map sets it to 0 before each scene and reads it after; no file or map reads it',
    ('gf2glb.py', 'FOLD_LINES'): 'the import log lines of the card fragments joined into one seat (C39c): the convert appends them, import_map writes them to the log and empties the list after each scene; no file or map reads it',
    ('scenery_kinds.py', 'FOLDED'): 'a count for the import log only (C39c: the card fragments the last standing_seats joined): the caller zeroes it before and reads it after; no file or map reads it',
    ('gf2glb.py', '_WHOLE'): 'the standing triangles of the ONE mesh last asked for (whole_standing): a pure function of the mesh; emptied after every map (gf2glb.clear_caches)',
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


def test_the_reset_after_a_map_leaves_nothing_a_lone_run_of_the_next_map_would_not_have(tmp_path):
    import json
    import gf2glb
    models = type('M', (), {'cache': {}})()
    f._DOOR_MAPS['d'] = 'route16'
    f._BUILDINGS['b'] = (None, [])
    f._AREA_THINGS[('area05', 'road017_00', (0, 0))] = ([], [])
    f._AREA_GROUND['area05'] = (1, 2)
    f._THING_TRIS['t'] = []
    models.cache[('area05', 'road017_00', (0, 0, 1.0), None)] = {}
    gf2glb._FITTED['x.lane-route17.gfbmdl'] = {}
    for cache in (gf2glb._FILES, gf2glb._MODELS, gf2glb._DECODED, gf2glb._COMPS, gf2glb._CANOPY, gf2glb._PICTURES):
        cache['k'] = 1
    gf2glb._OWNERS['k'] = 1
    gf2glb._WHOLE.append(('mesh', [], []))
    # the height file a finished map wrote, and the object the process made: the next map reads the file (its numbers are lists, its keys strings)
    written = {'res': 4, 'cells': {'1': [(1, 2)]}}
    (tmp_path / 'route16_height.json').write_text(json.dumps(written), encoding='utf-8')
    made = {'route16': {'res': 4, 'cells': {1: [(1, 2)]}}}
    f.reset_process_state(models, made, 'route16', str(tmp_path))
    for holder in (f._DOOR_MAPS, f._BUILDINGS, f._AREA_THINGS, f._AREA_GROUND, f._THING_TRIS, models.cache, gf2glb._FITTED,
                   gf2glb._FILES, gf2glb._MODELS, gf2glb._DECODED, gf2glb._COMPS, gf2glb._CANOPY, gf2glb._OWNERS, gf2glb._WHOLE, gf2glb._PICTURES):
        assert not holder
    assert made == {'route16': json.loads(json.dumps(written))}


def test_main_resets_the_process_after_every_map():
    tree = ast.parse(open(os.path.join(HERE, 'import_letsgo_field.py'), encoding='utf-8').read())
    main = next(n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name == 'main')
    def makes(n):
        return any(isinstance(c, ast.Call) and getattr(c.func, 'id', None) == 'import_map' for c in ast.walk(n))
    fors = [n for n in ast.walk(main) if isinstance(n, ast.For) and makes(n)]
    loops = [n for n in fors if not any(m is not n and isinstance(m, ast.For) and makes(m) for m in ast.walk(n))]
    assert len(loops) == 2, 'the plan loop and the Sevii islands loop'
    for loop in loops:
        # In the order the source has them (ast.walk goes level by level, so a call inside a lambda came after a later statement's call).
        found = sorted(((c.lineno, c.col_offset), getattr(c.func, 'id', None)) for st in loop.body for c in ast.walk(st) if isinstance(c, ast.Call))
        calls = [name for _, name in found]
        assert 'reset_process_state' in calls and calls.index('import_map') < calls.index('reset_process_state')


def test_the_reset_stops_by_name_when_the_height_file_is_missing(tmp_path):
    models = type('M', (), {'cache': {}})()
    with pytest.raises(FileNotFoundError, match='route16_height.json'):
        f.reset_process_state(models, {'route16': {}}, 'route16', str(tmp_path))


if __name__ == '__main__':
    for name, fn in list(globals().items()):
        if name.startswith('test_'):
            fn()
    print('ok')
