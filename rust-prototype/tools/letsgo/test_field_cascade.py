"""An update's readers are made only when what they read of a map made again changed (Cascade; speed review 0.20.3, opportunity 2).

with_dependents adds every map that reads a file of a map an update makes. A reader is made again only when what its import reads of a
map made again in the run (R1, pinned in import_letsgo_field: HEIGHT_READS along `edge_band`, and the kept file) differs from what the
folder held before the run. The tests run anywhere on made-up maps; the census of every connection runs where data/world.json exists.
usage: python -I tools/letsgo/test_field_cascade.py   (or pytest)
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_field as f  # noqa: E402
import field_parts  # noqa: E402

# Made-up maps: n above r1 above r2 (FireRed connections), w warps to n (it takes fills from n's kept file, reads none of its heights), x reads
# nothing of them. The table's order is ORDER.
TW, TH, RES = 3, 4, 2       # tiles wide and high, samples a tile
ROWS, COLS = TH * RES, TW * RES
ORDER = ['n', 'r1', 'r2', 'w', 'x']


def made_up_world():
    def fm(mid, conns=(), warps=()):
        return dict(id=mid, tiles=['...'] * TH, connections=[dict(map=m, direction=d, offset=0) for m, d in conns], warps=[dict(map=m) for m in warps])
    return {'n': fm('n', [('r1', 'down')], ['w']), 'r1': fm('r1', [('n', 'up'), ('r2', 'down')]), 'r2': fm('r2', [('r1', 'up')]),
            'w': fm('w', warps=['n']), 'x': fm('x')}


class MadeUpTable:
    """f.plan (the table's order) is ORDER while the test runs."""

    def __enter__(self):
        self.saved = f.plan
        f.plan = lambda: {m: [] for m in ORDER}
        return made_up_world()

    def __exit__(self, *a):
        f.plan = self.saved


SOURCE = {m: dict(top=1.0, bottom=2.0, kept='k-' + m, hole=False) for m in ORDER}


def make(mid, out, source, maps):
    """A made-up import of one map into `out`, R1's way: it reads the height file of each map above it made before it (only the bottom
    sample row, inside `edge_band`) and is raised by its mean; it reads the kept file of each map it takes fills from (they go into its
    scene). Its grid's top half is `top`, its bottom half `bottom` (the half a map below it reads), raised; a hole at (0, 0) when `hole`."""
    s = source[mid]
    raise_by = 0.0
    for c in maps[mid]['connections']:
        p = os.path.join(out, c['map'] + '_height.json')
        if c['direction'] == 'up' and ORDER.index(c['map']) < ORDER.index(mid) and os.path.exists(p):
            raise_by = sum(json.load(open(p))['grid'][-1]) / COLS
    fills = {}
    for src in f.fill_sources(mid, maps):
        p = os.path.join(out, src + '_kept.json')
        if os.path.exists(p):
            fills[src] = json.load(open(p))
    grid = [[round((s['top'] if j < ROWS // 2 else s['bottom']) + raise_by, 3)] * COLS for j in range(ROWS)]
    holes = ['0' * COLS for _ in range(ROWS)]
    if s['hole']:
        holes[0] = '1' + holes[0][1:]
    json.dump(dict(res=RES, grid=grid, holes=holes, fill=['made', mid]), open(os.path.join(out, mid + '_height.json'), 'w'))
    json.dump(dict(models=[dict(model=s['kept'])]), open(os.path.join(out, mid + '_kept.json'), 'w'))
    open(os.path.join(out, mid + '_0.glb'), 'wb').write(('glb %s %s' % (mid, json.dumps(fills, sort_keys=True))).encode())
    path = os.path.join(out, 'scenery.json')
    manifest = json.load(open(path)) if os.path.exists(path) else {}
    manifest[mid] = dict(scenes=[dict(path='letsgo/%s_0.glb' % mid)], heights='letsgo/%s_height.json' % mid, kept='letsgo/%s_kept.json' % mid)
    json.dump(manifest, open(path, 'w'), indent=1)


def base_folder(d, maps, wet=()):
    """What a whole import leaves: every map made in the table's order from SOURCE (maps in `wet` had cells raised by the wet rules)."""
    for m in ORDER:
        make(m, d, SOURCE, maps)
    manifest = json.load(open(os.path.join(d, 'scenery.json')))
    for m in wet:
        open(os.path.join(d, m + '_wet.glb'), 'wb').write(b'wet')
        manifest[m]['scenes'].append(dict(path='letsgo/%s_wet.glb' % m))
    json.dump(manifest, open(os.path.join(d, 'scenery.json'), 'w'), indent=1)


def folder(d):
    return {n: open(os.path.join(d, n), 'rb').read() for n in sorted(os.listdir(d))}


def update(base, named, source, maps, cascade):
    """An update of the folder `base` (a copy) naming `named`, one map after another as the one-process loop makes them: every reader made
    (cascade False: before this change) or a reader made only when what it reads changed. Returns (the folder's files, the maps made)."""
    root = tempfile.mkdtemp()
    try:
        out, work = os.path.join(root, 'out'), os.path.join(root, 'work')
        shutil.copytree(base, out)
        os.makedirs(work)
        named, readers = f.update_plan(out, named, ORDER, maps)
        run = f.with_dependents(named, ORDER, maps)
        made, lines = [], []
        c = f.Cascade(out, work, maps, named, readers, ORDER, log=lines.append) if cascade else None
        if c:
            c.keep_before()
        f.clear_maps(out, named if c else run)
        if c:
            c.hold()
        for m in run:
            if c and c.keep([m], set(made)) is not None:
                continue
            make(m, out, source, maps)
            made.append(m)
        if c:
            c.finish()
            assert lines[-1] == 'field cascade: %d map(s) named, %d made again for what they read changed, %d kept for nothing they read changed' % (
                len(named), len([m for m in made if m not in named]), len(run) - len(made))
            assert not os.path.exists(c.before) and not os.path.exists(c.held), 'the copies are let go'
        return folder(out), made
    finally:
        shutil.rmtree(root)


def a_and_b(changes, wet=()):
    """The same update (n named, SOURCE with `changes` to n's) before this change (A) and with it (B), on copies of one base folder:
    (A's files, A's maps made, B's files, B's maps made)."""
    with MadeUpTable() as maps, tempfile.TemporaryDirectory() as base:
        base_folder(base, maps, wet)
        source = dict(SOURCE, n=dict(SOURCE['n'], **changes))
        a, made_a = update(base, ['n'], source, maps, cascade=False)
        b, made_b = update(base, ['n'], source, maps, cascade=True)
    assert made_a == ['n', 'r1', 'r2', 'w'], 'before this change every reader is made'
    assert a == b, 'every file the same whatever the cascade keeps: %s' % sorted(k for k in set(a) | set(b) if a.get(k) != b.get(k))
    return made_b


def test_a_change_at_the_border_a_neighbour_is_levelled_to_makes_it_again_and_its_readers_are_asked_in_turn():
    # n's bottom half is what r1 is levelled to: r1 is made again; r1 is then raised, so r2 (levelled to r1) is made again too. w reads only
    # n's kept file, which is the same: kept.
    assert a_and_b(dict(bottom=2.5)) == ['n', 'r1', 'r2']


def test_a_kept_file_change_makes_the_maps_that_take_fills_from_it_again_and_a_reader_whose_files_stay_keeps_its_readers():
    # r1 and w take fills from n's kept file: both made again. r1's own height and kept files come out the same, so r2 is kept.
    assert a_and_b(dict(kept='k-n-new')) == ['n', 'r1', 'w']


def test_no_change_in_what_they_read_makes_no_reader_again():
    assert a_and_b({}) == ['n'], 'n made as it was: nothing made again'
    assert a_and_b(dict(top=9.0)) == ['n'], "n's top half is no neighbour's border: no reader reads it"


def test_a_hole_anywhere_is_read():
    # neighbour_ground_squares reads every cell's holes: r1 is made again (and comes out the same, so r2 is kept)
    assert a_and_b(dict(hole=True)) == ['n', 'r1']


def test_a_map_the_wet_rules_raised_has_its_connected_readers_made_again():
    # its height file in the folder is not the one its readers read (the wet rules raised cells after): r1 made again; w reads only its kept file
    assert a_and_b({}, wet=['n']) == ['n', 'r1']


def test_no_folder_before_makes_every_map():
    with MadeUpTable() as maps, tempfile.TemporaryDirectory() as empty:
        named, readers = f.update_plan(empty, ['n'], ORDER, maps)
        assert named == ['n', 'r1', 'r2', 'w', 'x'] and readers == [], 'with no folder before, every map is made: there is no reader to keep'
        with tempfile.TemporaryDirectory() as base:
            base_folder(base, maps)
            assert f.update_plan(base, ['n'], ORDER, maps) == (['n'], ['r1', 'r2', 'w'])


def test_parts_of_several_maps_make_every_reader_as_before():
    os.environ['FR3D_LETSGO_FIELD_PART_SIZE'] = '4'
    try:
        assert not f.cascade_wanted()
    finally:
        del os.environ['FR3D_LETSGO_FIELD_PART_SIZE']
    assert f.cascade_wanted()


def test_what_a_reader_reads_is_only_the_edge_band_the_holes_and_the_res():
    with MadeUpTable() as maps:
        heights = dict(res=RES, grid=[[float(j * COLS + i) for i in range(COLS)] for j in range(ROWS)], holes=['0' * COLS] * ROWS, fill=[1])
        view = f.height_view('r1', 'n', maps, heights)
        # n's bottom cells, their samples and one more row above: rows 5 to 7, every column
        assert [(j, i) for j, i, _ in view['grid']] == [(j, i) for j in range(5, 8) for i in range(COLS)]
        assert view['res'] == RES and view['shape'] == (ROWS, COLS) and view['holes'] == heights['holes'] and set(view) == {'res', 'shape', 'grid', 'holes', 'deck_edge'}
        assert f.reads_of('r1', 'n', maps) == ('height', 'kept') and f.reads_of('w', 'n', maps) == ('kept',) and f.reads_of('x', 'n', maps) == ()
        assert f.height_view('r1', 'n', maps, dict(heights, fill=[2], trees=[1])) == view, 'a key no reader reads changes nothing'
        assert f.height_view('r1', 'n', maps, dict(heights, res=4)) != view


FAKE_PART = '''
import json, os, sys
sys.path.insert(0, os.environ['FAKE_HERE'])
import test_field_cascade as t, import_letsgo_field as f
f.plan = lambda: {m: [] for m in t.ORDER}
out, maps = sys.argv[2], t.made_up_world()
source = json.loads(os.environ['FAKE_SOURCE'])
for m in sys.argv[3:]:
    print('field: %s (1 of 1)' % m, flush=True)
    t.make(m, out, source, maps)
    print('field memory: %s 1000 bytes at most' % m, flush=True)
'''


def parts_update(base, root, named, source, maps, cascade):
    """The update of `update` with run_parts making the parts, several at once (Setup's way)."""
    out, work = os.path.join(root, 'out'), os.path.join(root, 'work')
    shutil.copytree(base, out)
    os.makedirs(work)
    script = os.path.join(root, 'fake_part.py')
    open(script, 'w').write(FAKE_PART)
    named, readers = f.update_plan(out, named, ORDER, maps)
    run = f.with_dependents(named, ORDER, maps)
    c = f.Cascade(out, work, maps, named, readers, ORDER, log=lambda line: None) if cascade else None
    if c:
        c.keep_before()
    f.clear_maps(out, named if c else run)
    if c:
        c.hold()
    lines = []

    def launch(index, part, part_out, part_work, base_):
        return subprocess.Popen([sys.executable, '-I', '-u', script, 'romfs', part_out] + part, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                                env=dict(os.environ, FAKE_HERE=HERE, FAKE_SOURCE=json.dumps(source)))
    parts = [[m] for m in run]
    field_parts.run_parts(parts, {m: f.neighbours_of(m, maps) for m in run}, out, work, launch, say=lines.append, workers=3,
                          keep=c.keep if c else None)
    if c:
        c.finish()
    return folder(out), lines


def test_run_parts_asks_each_reader_when_what_it_reads_is_done_and_the_files_are_those_of_every_reader_made():
    with MadeUpTable() as maps, tempfile.TemporaryDirectory() as base, tempfile.TemporaryDirectory() as ra, tempfile.TemporaryDirectory() as rb:
        base_folder(base, maps)
        source = dict(SOURCE, n=dict(SOURCE['n'], kept='k-n-new'))
        a, lines_a = parts_update(base, ra, ['n'], source, maps, cascade=False)
        b, lines_b = parts_update(base, rb, ['n'], source, maps, cascade=True)
    assert a == b, sorted(k for k in set(a) | set(b) if a.get(k) != b.get(k))
    begun = [l for l in lines_b if l.startswith('field: ')]
    assert 'field: r2 kept, nothing it reads of r1 changed (4 of 4)' in begun or 'field: r2 kept, nothing it reads of r1 changed (3 of 4)' in begun, begun
    assert sorted(l.split(' ')[1] for l in begun if l.endswith(' of 4)') and ' kept, ' not in l) == ['n', 'r1', 'w'], 'n, r1 and w made; r2 kept'
    assert sorted(int(l.rsplit('(', 1)[1].split(' ')[0]) for l in begun) == [1, 2, 3, 4], "Setup's count runs to its end, the kept map counted"
    assert len([l for l in lines_a if l.startswith('field: ') and ' kept, ' not in l]) == 4


def real_world_or_skip():
    import pytest
    import game_data
    path = game_data.data_file('world.json', os.path.join(HERE, '..', '..'))
    if not os.path.exists(path):
        pytest.skip('data/world.json is made by the import; not in a clean tree')


class Seen:
    """A neighbour's height file whose every read is noted: the keys asked, and each grid sample (row, column)."""

    def __init__(self, res, rows, cols):
        self.keys, self.cells = set(), set()
        seen = self

        class Row:
            def __init__(self, j):
                self.j = j

            def __getitem__(self, i):
                seen.cells.add((self.j, i))
                return 0.0

            def __len__(self):
                return cols

        class Grid:
            def __getitem__(self, j):
                return Row(j)

            def __len__(self):
                return rows

        class Heights(dict):
            def __getitem__(self, k):
                seen.keys.add(k)
                return dict.__getitem__(self, k)

            def get(self, k, d=None):
                seen.keys.add(k)
                return dict.get(self, k, d)

        self.heights = Heights(res=res, grid=Grid(), holes=['0' * cols] * rows)


def test_census_every_connection_reads_only_what_the_view_holds():
    """Every connection of world.json, with the readers' own functions (edge_level, soften_edges, neighbour_ground_squares) given a height
    file of the neighbour that notes each read: every key read is one of HEIGHT_READS and every grid sample read lies in `edge_band`."""
    real_world_or_skip()
    import area_rules
    maps = f.world()
    checked = 0
    total = sum(1 for m in maps.values() for c in m['connections'] if c['map'] in maps)
    for mid in sorted(maps):
        fm = maps[mid]
        variants = [fm] + ([area_rules.with_closed_ledges_as_wall(fm)[0]] if fm.get('map_type') == 'MAP_TYPE_UNDERGROUND' else [])
        h, w = len(fm['tiles']), len(fm['tiles'][0])
        for c in fm['connections']:
            nb = c['map']
            if nb not in maps:
                continue
            hb, wb = len(maps[nb]['tiles']), len(maps[nb]['tiles'][0])
            for nb_res in (4, 8):
                band = set()
                for c2 in fm['connections']:
                    if c2['map'] == nb:
                        band |= f.edge_band(mid, nb, c2, maps, nb_res, (hb * nb_res, wb * nb_res))
                for own_res in (1, 8):
                    for v in variants:
                        seen = Seen(nb_res, hb * nb_res, wb * nb_res)
                        own = [[0.0] * (w * own_res) for _ in range(h * own_res)]
                        f.edge_level(v, own, own_res, maps, {nb: seen.heights}, log=lambda line: None, later=set())
                        f.soften_edges(v, own, own_res, maps, {nb: seen.heights}, log=lambda line: None)
                        f.neighbour_ground_squares(v, maps, {nb: seen.heights})
                        assert seen.keys <= set(f.HEIGHT_READS), (mid, nb, seen.keys)
                        assert seen.cells and seen.cells <= band, (mid, nb, sorted(seen.cells - band)[:5])
            checked += 1
    assert checked == total and checked >= 100, (checked, total)
    print('census: %d connections of world.json, every read in the view' % checked)


if __name__ == '__main__':
    for name, fn in sorted(globals().items()):
        if name.startswith('test_') and callable(fn):
            fn()
            print('ok', name)


# ---- the read signatures (a wet map's readers kept when what they read of it did not change; the cache folder holds them) ----

def signature_update(base, named, source, maps, cache_env, mp, wet=('n',)):
    """update() with the cache on: returns (files, maps made, the folder after the wet rules were simulated: the wet marker back on the made map)."""
    mp.setenv('FR3D_LETSGO_CACHE', cache_env)
    root = tempfile.mkdtemp()
    out, work = os.path.join(root, 'out'), os.path.join(root, 'work')
    shutil.copytree(base, out)
    os.makedirs(work)
    named, readers = f.update_plan(out, named, ORDER, maps)
    run = f.with_dependents(named, ORDER, maps)
    made, lines = [], []
    c = f.Cascade(out, work, maps, named, readers, ORDER, log=lines.append)
    c.keep_before()
    f.clear_maps(out, named)
    c.hold()
    for m in run:
        if c.keep([m], set(made)) is not None:
            continue
        make(m, out, source, maps)
        made.append(m)
    c.finish()
    manifest = json.load(open(os.path.join(out, 'scenery.json')))      # the wet rules: a wet file named again, cells of the height raised
    for m in wet:
        open(os.path.join(out, m + '_wet.glb'), 'wb').write(b'wet')
        if not any(s['path'].endswith('_wet.glb') for s in manifest[m]['scenes']):
            manifest[m]['scenes'].append(dict(path='letsgo/%s_wet.glb' % m))
        h = json.load(open(os.path.join(out, m + '_height.json')))
        h['grid'][0][0] += 0.5      # a cell the readers did not read, raised after them
        json.dump(h, open(os.path.join(out, m + '_height.json'), 'w'))
    json.dump(manifest, open(os.path.join(out, 'scenery.json'), 'w'), indent=1)
    c.record()
    return root, out, made


def test_a_wet_maps_readers_are_kept_when_what_they_read_is_what_a_run_with_the_cache_recorded(monkeypatch, tmp_path):
    cache = str(tmp_path / 'cache')
    os.makedirs(cache)
    with MadeUpTable() as maps, tempfile.TemporaryDirectory() as base:
        base_folder(base, maps, ['n'])
        # run 1 (no record yet: as today the reader r1 of the wet map n is made again) and its output is run 2's folder
        root1, out1, made1 = signature_update(base, ['n'], dict(SOURCE, n=dict(SOURCE['n'], top=1.5)), maps, cache, monkeypatch)
        assert made1 == ['n', 'r1'], 'the first run has no signature: behaves as without the cache'
        assert os.path.exists(os.path.join(cache, 'read-signatures.json'))
        # run 2 on run 1's folder: n changes outside the strip r1 reads (its top half): r1 is kept, and the files equal a run that makes it
        source2 = dict(SOURCE, n=dict(SOURCE['n'], top=1.7))
        root2, out2, made2 = signature_update(out1, ['n'], source2, maps, cache, monkeypatch)
        assert made2 == ['n'], 'r1 was made again though what it reads of n did not change: %s' % made2
        monkeypatch.delenv('FR3D_LETSGO_CACHE')
        everything, made_all = update(out1, ['n'], source2, maps, cascade=False)
        assert made_all == ['n', 'r1', 'r2', 'w']
        mine = folder(out2)
        for name in ('r1_height.json', 'r2_height.json', 'r1_0.glb', 'w_0.glb', 'w_height.json'):
            if name in everything:
                assert mine[name] == everything[name], name
        # run 3: n's bottom row (the strip r1 reads) changes: r1 and r2 are made
        source3 = dict(SOURCE, n=dict(SOURCE['n'], bottom=5.0))
        root3, out3, made3 = signature_update(out2, ['n'], source3, maps, cache, monkeypatch)
        assert made3[:2] == ['n', 'r1'] and 'r2' in made3, made3
        for r in (root1, root2, root3):
            shutil.rmtree(r, ignore_errors=True)


def decision_for_r1(changes, snapshot, wet=(), cached=False):
    """Cascade.keep for the reader r1 once n is made with `changes`: from n's files in the folder (as when its part has ended) or from n's edge
    snapshot (its part running, the files not in the folder yet). None when r1 is made again, else why it is kept."""
    with MadeUpTable() as maps, tempfile.TemporaryDirectory() as base, tempfile.TemporaryDirectory() as root:
        base_folder(base, maps, wet)
        source = dict(SOURCE, n=dict(SOURCE['n'], **changes))
        out, work, snap = os.path.join(root, 'out'), os.path.join(root, 'work'), os.path.join(root, 'snap')
        shutil.copytree(base, out)
        os.makedirs(work)
        os.makedirs(snap)
        named, readers = f.update_plan(out, ['n'], ORDER, maps)
        c = f.Cascade(out, work, maps, named, readers, ORDER, log=lambda line: None)
        c.keep_before()
        if cached:      # a developer's trial run with the cache, which says the reader took the same view of the wet map before
            c.signatures = object()
            c.same_signature = lambda reader, nb: True
        f.clear_maps(out, named)
        c.hold()
        make('n', out, source, maps)
        if not snapshot:
            return c.keep(['r1'], {'n'})
        height = json.load(open(os.path.join(out, 'n_height.json')))
        json.dump({k: height[k] for k in f.HEIGHT_READS if k in height}, open(os.path.join(snap, 'n_edge.json'), 'w'))
        shutil.move(os.path.join(out, 'n_kept.json'), os.path.join(snap, 'n_kept.json'))
        os.remove(os.path.join(out, 'n_height.json'))
        return c.keep(['r1'], {'n'}, {'n': snap})


def test_a_reader_is_decided_from_the_running_map_s_edge_snapshot_as_from_its_final_files():
    for changes in ({}, {'bottom': 2.5}, {'hole': True}, {'kept': 'k-n-new'}, {'top': 1.5}):
        assert decision_for_r1(changes, True) == decision_for_r1(changes, False), changes
    assert decision_for_r1({'bottom': 2.5}, True) is None, 'what r1 reads changed: made again'
    assert decision_for_r1({}, True) is not None, 'nothing changed: kept'


def test_a_wet_map_s_reader_is_made_again_from_a_snapshot():
    assert decision_for_r1({}, True, wet=('n',)) is None


def test_case4_a_wet_dependency_is_made_again_from_a_snapshot_even_when_the_cache_says_the_view_is_the_same():
    """Case 4: the wet rules raise a map's cells after its readers read it, so a snapshot (taken before them) stands for no view the cache could have
    kept. From the final files the cache's word is taken (the reader is kept); from a snapshot the reader is made again, never fewer files."""
    assert decision_for_r1({}, False, wet=('n',), cached=True) is not None, 'final files and a same signature: kept, as before this change'
    assert decision_for_r1({}, True, wet=('n',), cached=True) is None, 'a snapshot of a wet map: made again'
