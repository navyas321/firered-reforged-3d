"""EDGE-EARLY (field_parts.run_parts, import_letsgo_field.write_edge): a map beside an earlier one starts when that map's edge data is final (its
`<map>_edge.done`), not when the whole map ends. Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_edge_early.py"""
import json
import os
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import field_parts  # noqa: E402
import import_letsgo_field as field  # noqa: E402
import par  # noqa: E402

# part script: argv = romfs, out, map; behaviour by FAKE_<map> = "signal_after,end_after,exit_code" (seconds; 'a' signals its edge, then runs on)
PART = r'''
import json, os, sys, time
out, m = sys.argv[2], sys.argv[3]
spec = os.environ.get('FAKE_' + m, '0,0,0').split(',')
signal_after, end_after, code = float(spec[0]), float(spec[1]), int(spec[2])
print('field memory: %s 1000 bytes at most' % m, flush=True)
t0 = time.time()
with open(os.path.join(os.environ['FAKE_LOG'], m + '.began'), 'w') as f:
    f.write(repr(time.time()))
seeded = {n[:-12]: open(os.path.join(out, n), encoding='utf-8').read() for n in os.listdir(out) if n.endswith('_height.json')}
with open(os.path.join(os.environ['FAKE_LOG'], m + '.seeded'), 'w') as f:
    json.dump(seeded, f)
time.sleep(signal_after)
edge = {'res': 4, 'grid': [[1.5, 2.5], [3.5, 4.5]], 'holes': ['01', '10']}
if os.environ.get('FAKE_SIGNAL') == '1':
    json.dump({'models': []}, open(os.path.join(out, m + '_kept.json'), 'w'))
    json.dump(edge, open(os.path.join(out, m + '_edge.json'), 'w'))
    open(os.path.join(out, m + '_edge.done'), 'w').close()
time.sleep(end_after)
if os.environ.get('FAKE_ORPHAN') == '1':      # a pool worker: holds this part's output pipe, carries the parent id on its command line
    import subprocess; subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(120)', 'parent_pid=%d' % os.getpid()])
if code:
    # FAKE_WAIT_BEGAN: fail only once that map has begun (the ORDER the test pins, not a clock: a loaded machine starts it late)
    waited = os.environ.get('FAKE_WAIT_BEGAN')
    stop = time.time() + 120
    while waited and not os.path.exists(os.path.join(os.environ['FAKE_LOG'], waited + '.began')) and time.time() < stop:
        time.sleep(0.05)
    sys.exit(code)
json.dump(dict(edge, extra='final'), open(os.path.join(out, m + '_height.json'), 'w'))
json.dump({m: {'heights': m + '_height.json'}}, open(os.path.join(out, 'scenery.json'), 'w'))
with open(os.path.join(os.environ['FAKE_LOG'], m + '.ended'), 'w') as f:
    f.write(repr(time.time()))
'''


def run(parts, neighbours, env=None, workers=3, signal=True, setup=None, keep=None):
    root = tempfile.mkdtemp()
    out, work, log = os.path.join(root, 'out'), os.path.join(root, 'work'), os.path.join(root, 'log')
    for d in (out, work, log):
        os.makedirs(d)
    script = os.path.join(root, 'part.py')
    open(script, 'w').write(PART)
    lines = []
    e = dict(os.environ, FAKE_LOG=log, FAKE_SIGNAL='1' if signal else '0', **(env or {}))

    def launch(index, part, part_out, part_work, base):
        return subprocess.Popen([sys.executable, '-I', '-u', script, 'romfs', part_out, part[0]], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, env=e)
    err = None
    try:
        if setup:
            setup(out)
        field_parts.run_parts(parts, neighbours, out, work, launch, say=lines.append, workers=workers, keep=keep)
    except subprocess.CalledProcessError as ex:
        err = ex

    def stamp(m, what):
        p = os.path.join(log, m + '.' + what)
        return float(open(p).read()) if os.path.exists(p) else None
    return dict(out=out, lines=lines, err=err, began=lambda m: stamp(m, 'began'), ended=lambda m: stamp(m, 'ended'),
                seeded=lambda m: json.load(open(os.path.join(log, m + '.seeded'))))


def test_a_map_beside_an_earlier_one_starts_after_its_edge_signal_and_before_the_earlier_part_ends():
    r = run([['a'], ['b']], {'b': {'a'}}, env={'FAKE_a': '0.5,2.5,0'})
    assert r['err'] is None
    assert r['began']('b') > r['began']('a') + 0.4, 'not before the signal (0.5 s)'
    assert r['began']('b') < r['ended']('a'), 'before the earlier part ends'
    # it read exactly the keys the final file will hold (res, grid, holes), as its own seeded height file, and the kept file's bytes
    seeded = json.loads(r['seeded']('b')['a'])
    final = json.load(open(os.path.join(r['out'], 'a_height.json')))
    assert all(seeded[k] == final[k] for k in field.HEIGHT_READS)
    assert not [n for n in os.listdir(r['out']) if n.endswith(('_edge.json', '_edge.done'))], 'the signal files are not made files'
    assert json.load(open(os.path.join(r['out'], 'a_height.json')))['extra'] == 'final'


def test_a_map_with_no_signal_waits_for_the_whole_earlier_part_as_before():
    r = run([['a'], ['b']], {'b': {'a'}}, env={'FAKE_a': '0.3,1.0,0'}, signal=False)
    assert r['began']('b') >= r['ended']('a') - 0.05


def test_with_the_switch_off_the_start_order_is_todays_exactly():
    for switch, early in (('0', False), ('1', True)):
        os.environ['FR3D_FIELD_EDGE_EARLY'] = switch      # the parent reads the switch
        try:
            r = run([['a'], ['b'], ['c']], {'b': {'a'}, 'c': {'b'}}, env={'FAKE_a': '0.4,1.2,0', 'FAKE_b': '0.4,1.2,0'})
        finally:
            del os.environ['FR3D_FIELD_EDGE_EARLY']
        assert r['err'] is None
        began = [r['began'](m) for m in 'abc']
        assert began == sorted(began)
        if not early:
            assert began[1] >= r['ended']('a') - 0.05 and began[2] >= r['ended']('b') - 0.05
        else:
            assert began[1] < r['ended']('a') and began[2] < r['ended']('b')


def test_it_is_on_by_default():
    os.environ.pop('FR3D_FIELD_EDGE_EARLY', None)
    assert field.edge_early_on()
    os.environ['FR3D_FIELD_EDGE_EARLY'] = '0'
    try:
        assert not field.edge_early_on()
    finally:
        del os.environ['FR3D_FIELD_EDGE_EARLY']


def test_a_part_that_fails_after_its_signal_still_fails_the_run():
    r = run([['a'], ['b']], {'b': {'a'}}, env={'FAKE_a': '0.3,0.3,3', 'FAKE_b': '0,30,0', 'FAKE_WAIT_BEGAN': 'b'})
    assert r['err'] is not None and r['err'].returncode == 3
    assert r['began']('b') is not None, 'b had started on the signal'
    assert r['ended']('b') is None, 'and was ended with the run'


def test_the_memory_gate_still_holds_a_part_whose_neighbours_are_edge_ready(monkeypatch):
    monkeypatch.setattr(par.MemoryGate, 'may_start', lambda self, running, workers, free=None: running == 0)
    r = run([['a'], ['b']], {'b': {'a'}}, env={'FAKE_a': '0.3,1.2,0'})
    assert r['err'] is None
    assert r['began']('b') >= r['ended']('a') - 0.05, 'the gate said no while a ran: b waited for the end'


def test_write_edge_holds_exactly_the_keys_the_maps_beside_it_read_and_only_in_a_part(tmp_path, monkeypatch):
    heights = dict(res=4, width=2, height=2, grid=[[1.0, 2.0], [3.0, 4.0]], holes=['00', '01'], fill=[1, 2, 3], cover=[[0.0]])
    monkeypatch.delenv('FR3D_LETSGO_FIELD_BASE', raising=False)
    field.write_edge(str(tmp_path), 'm', heights)
    assert not os.listdir(tmp_path), 'a run that is no part of a whole run leaves nothing'
    monkeypatch.setenv('FR3D_LETSGO_FIELD_BASE', '0')
    field.write_edge(str(tmp_path), 'm', heights)
    path, marker = field.edge_paths(str(tmp_path), 'm')
    got = json.load(open(path))
    assert sorted(got) == sorted(field.HEIGHT_READS) and all(got[k] == heights[k] for k in field.HEIGHT_READS)
    assert os.path.exists(marker)
    no_holes = {k: v for k, v in heights.items() if k != 'holes'}
    field.write_edge(str(tmp_path), 'n', no_holes)
    assert 'holes' not in json.load(open(field.edge_paths(str(tmp_path), 'n')[0])), 'an absent holes key stays absent (the reader tells it from an empty one)'
    monkeypatch.setenv('FR3D_FIELD_EDGE_EARLY', '0')
    field.write_edge(str(tmp_path), 'o', heights)
    assert not os.path.exists(field.edge_paths(str(tmp_path), 'o')[1])


def test_import_map_signals_after_the_kept_file_and_no_step_after_it_writes_the_grid_or_holes():
    import ast
    src = open(os.path.join(HERE, 'import_letsgo_field.py'), encoding='utf-8').read()
    tree = ast.parse(src)
    fn = next(n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name == 'import_map')
    lines = src.split('\n')
    sig = next(i for i in range(fn.lineno, fn.end_lineno) if 'write_edge(out, mid, heights)' in lines[i])
    kept = next(i for i in range(fn.lineno, fn.end_lineno) if 'write_kept(out, mid, kept_models)' in lines[i])
    assert kept < sig
    after = '\n'.join(lines[sig + 1:fn.end_lineno])
    for bad in ("heights['grid'] =", "heights['holes'] =", 'lower_pond_beds(grid', 'grid[j][i] ='):
        assert bad not in after, 'a step after the signal writes %s: the snapshot would not be final' % bad


# The one real map: what the maps beside it would read at the signal is what the final files say (needs your own Let's Go files).
REAL = r'''
import json, os, sys
sys.path.insert(0, sys.argv[1])
import import_letsgo_field as f
snap = {}
real_import, real_edge = f.import_map, f.write_edge
def sig(r):
    return json.dumps(r, sort_keys=True, default=repr)
def import_map(mid, rows, maps, models, out, *a, **k):
    snap['models'] = models
    return real_import(mid, rows, maps, models, out, *a, **k)
def write_edge(out, mid, heights):
    real_edge(out, mid, heights)
    snap['edge'] = json.load(open(f.edge_paths(out, mid)[0]))
    snap['kept'] = sig(f.read_kept(out, mid, snap['models']))
    snap['kept_file'] = open(f.kept_path(out, mid), 'rb').read()
f.import_map, f.write_edge = import_map, write_edge
os.makedirs(os.environ['FR3D_LETSGO_WORK'], exist_ok=True)
f.hand_over_doors(sys.argv[2], os.environ['FR3D_LETSGO_WORK'])
f.main(sys.argv[2], sys.argv[3], os.environ['FR3D_LETSGO_WORK'], only=sys.argv[4:])
mid = sys.argv[4]
out = sys.argv[3]
final = json.load(open(os.path.join(out, mid + '_height.json')))
assert snap, 'the signal was never given'
assert set(snap['edge']) == set(k for k in f.HEIGHT_READS if k in final), (sorted(snap['edge']), sorted(final))
for k in snap['edge']:
    assert snap['edge'][k] == final[k], 'edge key %s differs from the final height file' % k
assert snap['kept_file'] == open(f.kept_path(out, mid), 'rb').read()
assert snap['kept'] == sig(f.read_kept(out, mid, snap['models'])), 'read_kept differs'
print('EQUAL', len(snap['kept']))
'''


def test_on_one_real_map_the_edge_snapshot_and_read_kept_equal_the_final_files(tmp_path):
    romfs = os.environ.get('FIRERED_LETSGO_ROMFS')
    if not romfs or not os.path.isdir(romfs):
        import pytest
        pytest.skip("needs your own Let's Go files (FIRERED_LETSGO_ROMFS)")
    script = tmp_path / 'real.py'
    script.write_text(REAL, encoding='utf-8')
    out, work = tmp_path / 'out', tmp_path / 'work'
    env = dict(os.environ, FR3D_LETSGO_FIELD_BASE='0', FR3D_LETSGO_FIELD_TOTAL='1', FR3D_LETSGO_WORK=str(work), FR3D_LETSGO_NO_WALLS='1')
    r = subprocess.run([sys.executable, '-I', '-u', str(script), HERE, romfs, str(out), 'one_island'], env=env, capture_output=True, text=True, timeout=1500)
    assert r.returncode == 0 and 'EQUAL' in r.stdout, (r.stdout[-800:], r.stderr[-800:])


def test_a_part_that_dies_while_a_worker_of_it_holds_its_pipe_fails_the_run_within_seconds():
    t = time.time()
    r = run([['a']], {}, env={'FAKE_a': '0,0.5,3', 'FAKE_ORPHAN': '1'})
    took = time.time() - t
    assert r['err'] is not None and r['err'].returncode == 3
    assert took < 10, 'the run hung %.0f s on the orphan holding the pipe' % took


def test_an_update_asks_keep_for_a_reader_at_the_edge_signal_with_the_running_part_s_folder_and_the_reader_starts_from_the_snapshot():
    """An update (a `keep` callback: Cascade) no longer waits for the whole part before a reader: it is asked, and starts, at the edge signal. The folder
    already holds the map's OLD files and a manifest entry for it (an update's): the reader is seeded from the snapshot, never the old file."""
    asked = []

    def keep(part, made, snapshots=None):
        asked.append((part, set(made), dict(snapshots or {}), time.time(), sorted(os.listdir(snapshots['a'])) if snapshots else None))
        return None

    def setup(out):
        json.dump({'res': 4, 'grid': [[9.0]], 'holes': ['0']}, open(os.path.join(out, 'a_height.json'), 'w'))
        json.dump({'a': {'heights': 'a_height.json'}}, open(os.path.join(out, 'scenery.json'), 'w'))
    r = run([['a'], ['b']], {'b': {'a'}}, env={'FAKE_a': '0.5,2.5,0'}, setup=setup, keep=keep)
    assert r['err'] is None
    ask_b = [x for x in asked if x[0] == ['b']]
    assert len(ask_b) == 1 and ask_b[0][1] == {'a'} and set(ask_b[0][2]) == {'a'}, asked
    assert 'a_edge.json' in ask_b[0][4] and 'a_edge.done' in ask_b[0][4], 'asked when the edge is final, its snapshot in the part folder'
    assert ask_b[0][3] < r['ended']('a'), 'asked before the earlier part ends'
    assert r['began']('b') < r['ended']('a')
    seeded = json.loads(r['seeded']('b')['a'])
    assert seeded['grid'] == [[1.5, 2.5], [3.5, 4.5]], 'the snapshot, not the folder\'s old file'
    assert [x for x in asked if x[0] == ['a']][0][2] == {}, 'a part with nothing before it is asked with no snapshots'
