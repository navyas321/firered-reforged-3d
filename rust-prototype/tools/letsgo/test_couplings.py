"""R1 (design SETUP-BY-AREA section 5): what a map reads of another map is that map's files, by the table's order, never what a
process holds. These run anywhere (no game file): the rules themselves. That a whole import, an import in parts of one map and
an import of one map alone write the same files is measured on the real game files by tools/letsgo/couplings_proof.py.

Run: python -m pytest tools/letsgo/test_couplings.py -q
"""
import json
import os
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import area_rules  # noqa: E402
import import_letsgo_field as imp  # noqa: E402


def fm_of(mid, connections=(), warps=()):
    return dict(id=mid, tiles=['..'], connections=[dict(direction='up', map=m, offset=0) for m in connections],
                warps=[dict(at=[0, 0], map=m) for m in warps])


def test_a_map_is_levelled_only_to_the_maps_before_it_in_the_table():
    order = ['a', 'b', 'c', 'd']
    assert imp.later_in_table('b', order) == {'c', 'd'}
    assert imp.later_in_table('d', order) == set()
    assert imp.later_in_table('not_in_the_table', order) == set()
    # The same answer whatever a run makes: it takes the table, not the run.
    real = imp.table_order()
    assert real.index('cerulean') < real.index('route5') < real.index('saffron_connection')
    assert 'saffron_connection' in imp.later_in_table('route5') and 'cerulean' not in imp.later_in_table('route5')
    # edge_level leaves the edge with a later map alone (that map is levelled to this one), made or not.
    a = dict(fm_of('a', connections=['b']), tiles=['..', '..'])
    b = dict(fm_of('b'), tiles=['..', '..'], connections=[dict(direction='down', map='a', offset=0)])
    stale = {'b': dict(res=1, width=2, height=2, grid=[[5.0, 5.0], [5.0, 5.0]])}
    sloped = [[1.0, 3.0], [1.0, 3.0]]
    assert imp.edge_level(a, sloped, 1, {'a': a, 'b': b}, {}, log=lambda *x: None, later={'b'}) == (0.0, [])
    offset, _ = imp.edge_level(a, sloped, 1, {'a': a, 'b': b}, stale, log=lambda *x: None, later=())
    assert offset != 0.0, 'a map before it in the table, made, is what it is levelled to'


def test_fills_come_from_the_neighbours_before_it_in_the_table():
    order = ['a', 'b', 'c', 'd', 'e']
    maps = {'a': fm_of('a', connections=['b']), 'b': fm_of('b', connections=['a', 'c'], warps=['house', 'd']),
            'c': fm_of('c', connections=['b']), 'd': fm_of('d', warps=['b', 'a']), 'e': fm_of('e'), 'house': fm_of('house', warps=['b'])}
    assert imp.fill_sources('a', maps, order) == []
    assert imp.fill_sources('b', maps, order) == ['a'], 'c and d come after b: never read, in any run'
    assert imp.fill_sources('c', maps, order) == ['b']
    assert imp.fill_sources('d', maps, order) == ['a', 'b'], 'a warp makes a neighbour too; the answer is in the table order'
    assert imp.fill_sources('e', maps, order) == []
    assert imp.fill_sources('house', maps, order) == [], 'a map the table does not hold takes from none'
    # A cave keeps nothing for another map, so the cave floor beside it takes what it takes (and so on down its floors); a map
    # that is no cave takes nothing through a cave.
    cave = dict(maps, c=dict(maps['c'], map_type='MAP_TYPE_UNDERGROUND'), e=dict(maps['e'], warps=[dict(map='c')], map_type='MAP_TYPE_UNDERGROUND'))
    assert imp.fill_sources('e', cave, order) == imp.fill_sources('c', cave, order) + ['c'] == ['b', 'c']
    assert imp.fill_sources('e', dict(cave, c=dict(cave['c'], map_type='MAP_TYPE_ROUTE')), order) == ['c']
    assert imp.fill_sources('e', dict(cave, e=dict(cave['e'], map_type='MAP_TYPE_ROUTE')), order) == ['c'], 'no outdoor map takes through a cave'
    # The real table: every floor of a cave has a map that is no cave to take boulders from.
    world, table = imp.world(), imp.table_order()
    for mid in table:
        if world[mid].get('map_type') == 'MAP_TYPE_UNDERGROUND' and not imp.MAPS.get(mid, {}).get('released'):
            assert any(world[k].get('map_type') != 'MAP_TYPE_UNDERGROUND' for k in imp.fill_sources(mid, world, table)), mid
    # ... and every map that is no cave takes from its own neighbours and the maps its row names, nothing more (the whole-import
    # proof's fills sheet was made so: no outdoor fill may differ from it).
    for mid in table:
        if world[mid].get('map_type') != 'MAP_TYPE_UNDERGROUND':
            direct = {c['map'] for c in world[mid]['connections']} | {wp['map'] for wp in world[mid].get('warps', [])} | set(imp.MAPS.get(mid, {}).get('fills_from', ()))
            assert imp.fill_sources(mid, world, table) == [k for k in table[:table.index(mid)] if k in direct], mid
    # A map's MAPS row may name more (`fills_from`), also only from before it.
    old = imp.MAPS.get('e')
    try:
        imp.MAPS['e'] = dict(fills_from=['c'])
        assert imp.fill_sources('e', maps, order) == ['c']
        imp.MAPS['a'] = dict(fills_from=['c'])
        try:
            imp.fill_sources('a', maps, order)
            raise AssertionError('a map named that comes after it must stop the import')
        except SystemExit as e:
            assert 'not before it in the table' in str(e)
    finally:
        imp.MAPS.pop('a', None)
        if old is None:
            imp.MAPS.pop('e', None)
        else:
            imp.MAPS['e'] = old
    # The shipped table: every fills_from names a map before its own.
    real = imp.table_order()
    for mid, row in imp.MAPS.items():
        for src in row.get('fills_from', ()):
            assert mid in real and src in real and real.index(src) < real.index(mid), (mid, src)


def part(key, x, z, kind='tree', name='tree_leaf', size=0.5):
    tri = ((x, 0.0, z), (x + size, 1.0, z), (x, 2.0, z + size))
    return dict(key=key, group=key[0], first=key[1], kind=kind, tris=[(name, tri)], bbox=(x, x + size, z, z + size),
                centre=(x + size / 2, z + size / 2), low=0.0)


class FakeModels:
    """The models as import_letsgo_field.Models hands them out: one record per (area, model, root), its parts made on demand."""

    def __init__(self, parts_of):
        self.parts_of = parts_of
        self.cache = {}
        self.asked = []

    def get(self, area, name, root):
        self.asked.append((area, name, root))
        return self.cache.setdefault((area, name, root), dict(area=area, name=name, root=root))

    def aparts(self, rec, trees=True):
        return [dict(p) for p in self.parts_of[rec['name']]]


def test_what_a_map_kept_is_read_back_from_its_file_as_it_was():
    trunk, crown, sign, rock = part((0, 0), 3.0, 4.0), part((0, 7), 3.2, 4.1), part((1, 0), 9.0, 2.0, 'sign', 'sign_wood'), part((2, 5), 6.0, 6.0, 'rock', 'rock_grey')
    fit = dict(cx=3.0, cz=4.0, kx=0.9, kz=0.9, dx=0.5, dz=-0.5)
    moved_trunk, moved_crown = area_rules.moved_part(trunk, fit), area_rules.moved_part(crown, fit)
    tree = dict(kind='tree', parts=[moved_trunk, moved_crown], centre=moved_trunk['centre'], bbox=(3.4, 4.2, 3.4, 4.3))
    post = dict(kind='sign', parts=[sign], centre=sign['centre'], bbox=sign['bbox'])
    kept = [dict(model='road001_00', area='area02', root=(12.5, -3.25, imp.SCALE), things=[tree, post], rocks=[rock])]
    models = FakeModels({'road001_00': [trunk, crown, sign, rock]})
    with tempfile.TemporaryDirectory() as out:
        assert imp.read_kept(out, 'route1', models) == [], 'a map with no kept file (a released one) gives nothing'
        imp.write_kept(out, 'route1', kept)
        doc = json.load(open(os.path.join(out, 'route1_kept.json'), encoding='utf-8'))
        assert 'tris' not in json.dumps(doc), 'the file names the parts; it holds no triangle'
        assert doc['models'][0]['things'][0]['parts'][0] == [0, 0, [[3.0, 4.0, 0.9, 0.9, 0.5, -0.5]]] and doc['models'][0]['rocks'] == [[2, 5]]
        (name, row, things, rocks), = imp.read_kept(out, 'route1', models)
        assert (name, row) == ('road001_00', dict(area='area02', model='road001_00', root=[12.5, -3.25]))
        assert models.asked == [('area02', 'road001_00', (12.5, -3.25, imp.SCALE))], 'the triangles come from the model at the root the file names'
        assert [t['kind'] for t in things] == ['tree', 'sign']
        # Exactly what the map held: the moved parts' triangles, boxes and middles, bit for bit.
        for got, want in zip(things[0]['parts'], [moved_trunk, moved_crown]):
            assert got['tris'] == want['tris'] and got['bbox'] == want['bbox'] and got['centre'] == want['centre'] and got['key'] == want['key']
        assert things[0]['centre'] == tree['centre'] and things[0]['bbox'] == tree['bbox']
        assert things[1]['parts'][0]['tris'] == sign['tris'] and rocks[0]['tris'] == rock['tris']
        # A cave's map writes its file too, with nothing in it (MC-8).
        imp.write_kept(out, 'mt_moon_1f', [])
        assert imp.read_kept(out, 'mt_moon_1f', models) == []
        # Written twice, the file is the same bytes (a neighbour's key will take its hash).
        first = open(os.path.join(out, 'route1_kept.json'), 'rb').read()
        imp.write_kept(out, 'route1', kept)
        assert open(os.path.join(out, 'route1_kept.json'), 'rb').read() == first


def test_the_rest_of_the_area_is_read_only_for_a_cell_nothing_nearer_fills(monkeypatch):
    from test_area_rules import made_map, part as tree_part, walk_blocked_above
    walk_blocked_above(monkeypatch)
    asked = []

    def more(things):
        def read():
            asked.append(1)
            return [('far', things)], []
        return read
    narrow = dict(kind='tree', parts=[tree_part('tree', (9, 9), size=0.4)], centre=(9, 9))     # stands on its own cell only
    lopsided = dict(kind='tree', parts=[tree_part('tree', (5, 5), size=0.4)], centre=(5, 5), clears=0.75)     # clears the path only at 0.75
    hopeless = dict(kind='tree', parts=[tree_part('tree', (5, 5), size=0.74)], centre=(5, 5), clears=0.0)     # clears the path at no scale
    fm = made_map(['X.'], tree_metatiles=[5])
    fm['cells'] = [5, 0]
    # A thing of the map fits: the further models are never read.
    out = area_rules.fill(fm, [[0.0, 0.0]], [('own', [narrow])], [], more=more([lopsided]))
    assert out[0]['source']['model'] == 'own' and not out[0]['shrunk'] and asked == []
    # No thing of the map fits at its own size: the further models are read, once, and theirs that fits is taken before anything is shrunk
    # (without them the map's own is shrunk, as it always was).
    out = area_rules.fill(fm, [[0.0, 0.0]], [('own', [lopsided])], [], more=more([narrow]))
    assert out[0]['source']['model'] == 'far' and out[0]['scale'] == 1.0 and not out[0]['shrunk'] and asked == [1]
    alone = area_rules.fill(fm, [[0.0, 0.0]], [('own', [lopsided])], [])
    assert alone[0]['source']['model'] == 'own' and alone[0]['shrunk']
    out = area_rules.fill(fm, [[0.0, 0.0]], [('own', [lopsided])], [], more=more([narrow]))
    assert out[0]['source']['model'] == 'far' and not out[0]['shrunk']
    # Neither fits at its own size: the map's own is the one shrunk. Nothing fits even shrunk: nothing is drawn (dropped).
    out = area_rules.fill(fm, [[0.0, 0.0]], [('own', [lopsided])], [], more=more([dict(lopsided)]))
    assert out[0]['source']['model'] == 'own' and out[0]['shrunk']
    out = area_rules.fill(fm, [[0.0, 0.0]], [('own', [hopeless])], [], more=more([dict(hopeless)]))
    assert out[0]['source'] is None and out[0]['dropped']
    # The map has no thing of the kind at all: the further models' is taken.
    del asked[:]
    out = area_rules.fill(fm, [[0.0, 0.0]], [], [], more=more([narrow]))
    assert out[0]['source']['model'] == 'far' and asked == [1]
    # Nothing anywhere: no source, and not counted as dropped; with no `more` it is as it always was.
    assert area_rules.fill(fm, [[0.0, 0.0]], [], [], more=more([])) == [dict(cell=[0, 0], kind='tree', source=None)]
    assert area_rules.fill(fm, [[0.0, 0.0]], [], []) == [dict(cell=[0, 0], kind='tree', source=None)]
    # Two bare cells, the first needing the further models: the second, far from the path, still takes the map's own (what a cell
    # gets does not depend on whether an earlier cell asked), and the further models are read once for the whole map.
    two = made_map(['X.XXXXX'], tree_metatiles=[5])
    two['cells'] = [5, 0, 5, 5, 5, 5, 5]
    del asked[:]
    out = area_rules.fill(two, [[0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 0.0]], [('own', [lopsided])], [], more=more([narrow]))
    assert [(f['cell'], f['source']['model'], f['shrunk']) for f in out] == [([0, 0], 'far', False), ([6, 0], 'own', False)] and asked == [1], out


def test_a_run_writes_the_walls_of_the_maps_it_makes_and_of_no_other(tmp_path=None, monkeypatch=None):
    """The dock's walls file was written by a whole import in one process and by a run of the dock alone (which wrote every map's),
    but not by the part of a whole import that makes the dock: the same map, three answers. Now a run writes the walls of the maps
    it makes, the harbours among them, and an empty list is no map."""
    import tempfile
    harbour = next(iter(imp.HARBOURS))
    order = imp.table_order()
    assert imp.made_here(order, [harbour]) == [harbour]
    assert imp.made_here(order, [order[3], harbour, order[1]]) == [order[1], order[3], harbour]
    assert imp.made_here(order, None) == list(order) + list(imp.HARBOURS)
    out = str(tmp_path) if tmp_path is not None else tempfile.mkdtemp()
    json.dump({'a': {}, 'b': {}}, open(os.path.join(out, 'scenery.json'), 'w'))
    for mid in 'ab':
        json.dump(dict(res=1, grid=[[0.0]]), open(os.path.join(out, mid + '_height.json'), 'w'))
    asked, blocked = [], []
    kept = imp.world, imp.wall_faces.write_walls, imp.prop_blocks.write_blocks
    kept_workers, imp.par.workers = imp.par.workers, (lambda units=None, memory_each=0: 1)      # the pool runs its units in this process: the stand-ins below live here
    imp.world, imp.wall_faces.write_walls = (lambda: {'a': {}, 'b': {}}), (lambda out, mid, *rest: asked.append(mid) or [])
    imp.prop_blocks.write_blocks = lambda out, mid, *rest: blocked.append(mid) or []   # D-1020: the prop blocks file is asked for the same maps
    try:
        imp.write_walls(out, [], log=lambda line: None)
        assert asked == []
        imp.write_walls(out, ['b'], log=lambda line: None)
        assert asked == ['b']
        imp.write_walls(out, log=lambda line: None)
        assert asked == ['b', 'a', 'b'] and blocked == asked
    finally:
        imp.world, imp.wall_faces.write_walls, imp.prop_blocks.write_blocks = kept
        imp.par.workers = kept_workers


def test_no_process_state_is_left_between_maps():
    """The two couplings were arguments and switches: what the maps before it in the PROCESS kept (kept_by_model, the plan pass's
    pickles) and which maps the RUN makes after it (`later` from the run's list). Neither exists any more."""
    import inspect
    src = inspect.getsource(imp)
    for gone in ('kept_by_model', 'FR3D_FIELD_KEPT', 'FR3D_FIELD_LATER', 'FR3D_FIELD_PLAN'):
        assert gone not in src, gone
    # Changed 12-21 (setup-speed): the run's area share pickles what a Let's Go area's own files hold (decoded textures, ground sums). It depends on the area
    # alone, never on which maps the process made before (test_area_things_shared.py), so it is no coupling between maps. Pickle stays forbidden everywhere else.
    for share in (imp._shared_things_path, imp.shared_things, imp.share_things):
        src = src.replace(inspect.getsource(share), '')
    assert 'pickle' not in src.replace('\nimport pickle\n', '\n'), 'pickle'
    # `donor` (SV-B) is the map's own stand-in model, an argument of the map and not of the process: a Sevii island map with no row of its own.
    assert list(inspect.signature(imp.import_map).parameters) == ['mid', 'rows', 'maps', 'models', 'out', 'made', 'log', 'later', 'donor']


if __name__ == '__main__':
    for name, fn in sorted(globals().items()):
        if name.startswith('test_'):
            fn()
            print('ok', name)
