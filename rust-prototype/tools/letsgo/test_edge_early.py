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
# FAKE_HOLD_<map>: stay running until that map has begun (the ORDER the test pins: "it began before this one ended", not a clock: a loaded machine
# takes longer than any fixed end_after to start the next part). 120 s is only the stop for a part that never comes.
held = os.environ.get('FAKE_HOLD_' + m)
stop = time.time() + 120
while held and not os.path.exists(os.path.join(os.environ['FAKE_LOG'], held + '.began')) and time.time() < stop:
    time.sleep(0.05)
time.sleep(end_after)
if os.environ.get('FAKE_ORPHAN') == '1':      # a pool worker: holds this part's output pipe, carries the parent id on its command line
    # It writes its own number first, and a mark only if it ENDS ON ITS OWN after the 240 s (a run that waited for the pipe's end, or one that left it running, is told apart from one that ended it).
    import subprocess; subprocess.Popen([sys.executable, '-c', 'import os, time; log = os.environ["FAKE_LOG"]; open(os.path.join(log, "orphan.pid"), "w").write(str(os.getpid())); time.sleep(240); open(os.path.join(log, "orphan.natural"), "w").close()', 'parent_pid=%d' % os.getpid()])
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


def run(parts, neighbours, env=None, workers=3, signal=True, setup=None, keep=None, prework=None, first=()):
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
        if prework:
            prework(work)
        field_parts.run_parts(parts, neighbours, out, work, launch, say=lines.append, workers=workers, keep=keep, first=first)
    except subprocess.CalledProcessError as ex:
        err = ex

    def stamp(m, what):
        p = os.path.join(log, m + '.' + what)
        return float(open(p).read()) if os.path.exists(p) else None
    return dict(out=out, work=work, lines=lines, err=err, began=lambda m: stamp(m, 'began'), ended=lambda m: stamp(m, 'ended'),
                seeded=lambda m: json.load(open(os.path.join(log, m + '.seeded'))))


def _first_made(r, maps):
    return min((m for m in maps if r['began'](m) is not None), key=lambda m: r['began'](m))


def test_in_an_update_the_part_that_runs_first_is_a_quick_one_that_reads_no_made_map():
    # update-first-part: with nothing measured, the part that runs alone is not the first of the table but the quickest of the parts to be made that
    # read no earlier made part (k is kept, so d, which reads only k, qualifies; r reads the made map x, so it does not)
    parts, near = [['k'], ['x', 'y'], ['d'], ['z', 'w', 'v'], ['r']], {'d': {'k'}, 'r': {'x'}}
    keep = lambda part, made, *snaps: 'kept' if part == ['k'] else None
    r = run(parts, near, keep=keep, env={'FAKE_x': '0.2,0.6,0', 'FAKE_d': '0.2,0.6,0'})
    assert r['err'] is None
    assert r['began']('k') is None, 'a kept part is not made'
    assert _first_made(r, ['x', 'y', 'd', 'z', 'w', 'v', 'r']) == 'd', 'the one-map part goes first, not the first of the table'
    assert r['began']('r') > r['began']('x'), 'a part that reads a made map waits for it'
    # a map named by `first` goes before the fewest-maps rule
    r = run(parts, near, keep=keep, first=('z',))
    assert _first_made(r, ['x', 'y', 'd', 'z', 'w', 'v', 'r']) == 'z'
    # nothing kept: the quickest ready part is still chosen among the parts that read no earlier map
    r = run([['p', 'q'], ['s'], ['t']], {'t': {'s'}}, keep=lambda part, made, *snaps: None)
    assert _first_made(r, ['p', 'q', 's', 't']) == 's'
    assert r['began']('t') > r['began']('s')


def test_a_whole_run_with_no_keep_starts_its_parts_as_before():
    r = run([['p', 'q'], ['s']], {})
    assert _first_made(r, ['p', 'q', 's']) == 'p', 'no keep: the table order, unchanged'


def test_a_map_beside_an_earlier_one_starts_after_its_edge_signal_and_before_the_earlier_part_ends():
    r = run([['a'], ['b']], {'b': {'a'}}, env={'FAKE_a': '0.5,0,0', 'FAKE_HOLD_a': 'b'})
    assert r['err'] is None
    assert r['began']('b') > r['began']('a') + 0.4, 'not before the signal (0.5 s)'
    assert r['began']('b') < r['ended']('a'), 'before the earlier part ends'
    # it read exactly the keys the final file will hold (res, grid, holes), as its own seeded height file, and the kept file's bytes
    seeded = json.loads(r['seeded']('b')['a'])
    final = json.load(open(os.path.join(r['out'], 'a_height.json')))
    assert all(seeded[k] == final[k] for k in field.HEIGHT_READS if k in final)
    assert not [n for n in os.listdir(r['out']) if n.endswith(('_edge.json', '_edge.done'))], 'the signal files are not made files'
    assert json.load(open(os.path.join(r['out'], 'a_height.json')))['extra'] == 'final'


def test_a_map_with_no_signal_waits_for_the_whole_earlier_part_as_before():
    r = run([['a'], ['b']], {'b': {'a'}}, env={'FAKE_a': '0.3,1.0,0'}, signal=False)
    assert r['began']('b') >= r['ended']('a') - 0.05


def test_with_the_switch_off_the_start_order_is_todays_exactly():
    for switch, early in (('0', False), ('1', True)):
        os.environ['FR3D_FIELD_EDGE_EARLY'] = switch      # the parent reads the switch
        try:
            r = run([['a'], ['b'], ['c']], {'b': {'a'}, 'c': {'b'}}, env=dict({'FAKE_a': '0.4,1.2,0', 'FAKE_b': '0.4,1.2,0'}, **({'FAKE_HOLD_a': 'b', 'FAKE_HOLD_b': 'c', 'FAKE_a': '0.4,0,0', 'FAKE_b': '0.4,0,0'} if early else {})))      # on: each holds until the next has begun, no clock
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
    r = run([['a'], ['b']], {'b': {'a'}}, env={'FAKE_a': '0.3,0.3,3', 'FAKE_b': '0,240,0', 'FAKE_WAIT_BEGAN': 'b'})
    assert r['err'] is not None and r['err'].returncode == 3
    assert r['began']('b') is not None, 'b had started on the signal'
    assert r['ended']('b') is None, 'and was ended with the run'


def test_the_memory_gate_still_holds_a_part_whose_neighbours_are_edge_ready(monkeypatch):
    # changed on purpose (speed review rec 1): may_start takes the starting unit's figure and the running units' figures too; the stand-in takes and ignores them
    monkeypatch.setattr(par.MemoryGate, 'may_start', lambda self, running, workers, free=None, **figures: running == 0)
    r = run([['a'], ['b']], {'b': {'a'}}, env={'FAKE_a': '0.3,1.2,0'})
    assert r['err'] is None
    assert r['began']('b') >= r['ended']('a') - 0.05, 'the gate said no while a ran: b waited for the end'


def test_write_edge_holds_exactly_the_keys_the_maps_beside_it_read_and_only_in_a_part(tmp_path, monkeypatch):
    heights = dict(res=4, width=2, height=2, grid=[[1.0, 2.0], [3.0, 4.0]], holes=['00', '01'], fill=[1, 2, 3], cover=[[0.0]], deck_edge=dict(down=[[0.0, 0.5]]))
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
    for bad in ("heights['grid'] =", "heights['holes'] =", 'lower_pond_beds(grid', 'grid[j][i] =', 'settle_borders(', 'soften_edges(', 'level_with_sea('):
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
# changed on purpose: the run is under `if __name__ == '__main__'`; the door table's pool (spawn on Windows) starts each worker by running this file again,
# and the unguarded run started another pool in every worker: the pool died abruptly in under two seconds, load or no load
if __name__ == '__main__':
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


def test_a_part_that_dies_while_a_worker_of_it_holds_its_pipe_fails_the_run_and_ends_the_worker():
    """No clock at all: the run does not wait for the worker's own end (240 s later, with `orphan.natural` written), it ends the worker, and it fails with the part's code."""
    r = run([['a']], {}, env={'FAKE_a': '0,0.5,3', 'FAKE_ORPHAN': '1'})
    log = os.path.join(os.path.dirname(r['out']), 'log')
    assert r['err'] is not None and r['err'].returncode == 3
    assert not os.path.exists(os.path.join(log, 'orphan.natural')), 'the run waited for the orphan holding the pipe to end on its own'
    pid = open(os.path.join(log, 'orphan.pid')).read().strip()
    if os.name == 'nt':
        alive = subprocess.run(['tasklist', '/FI', 'PID eq ' + pid, '/NH'], capture_output=True, text=True).stdout
        assert 'python' not in alive.lower(), 'the orphan is still running: ' + alive.strip()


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
    r = run([['a'], ['b']], {'b': {'a'}}, env={'FAKE_a': '0.5,0,0', 'FAKE_HOLD_a': 'b'}, setup=setup, keep=keep)
    assert r['err'] is None
    ask_b = [x for x in asked if x[0] == ['b']]
    assert len(ask_b) == 1 and ask_b[0][1] == {'a'} and set(ask_b[0][2]) == {'a'}, asked
    assert 'a_edge.json' in ask_b[0][4] and 'a_edge.done' in ask_b[0][4], 'asked when the edge is final, its snapshot in the part folder'
    assert ask_b[0][3] < r['ended']('a'), 'asked before the earlier part ends'
    assert r['began']('b') < r['ended']('a')
    seeded = json.loads(r['seeded']('b')['a'])
    assert seeded['grid'] == [[1.5, 2.5], [3.5, 4.5]], 'the snapshot, not the folder\'s old file'
    assert [x for x in asked if x[0] == ['a']][0][2] == {}, 'a part with nothing before it is asked with no snapshots'


# ---- the SKIPPED-map cases of an update (coordinator, 12-21): made-up maps, made-up folders, fake part processes, the real Cascade and run_parts ----
# World: a (named) is above b, and b above c; with `c_borders_a` c is also beside a, on a's RIGHT edge (b is on its bottom edge: it reads another row).
import shutil  # noqa: E402
import test_field_cascade as tfc  # noqa: E402

ORDER3 = ['a', 'b', 'c']
EDGE = {'res': 4, 'grid': [[1.5, 2.5], [3.5, 4.5]], 'holes': ['01', '10']}      # what the fake part gives out as its edge (the PART script)
OLD_SAME = dict(EDGE)
OLD_OTHER = {'res': 4, 'grid': [[9.0, 9.0], [9.0, 9.0]], 'holes': ['01', '10']}


def world3(c_borders_a=False):
    """b is below a, c below b; c_borders_a: c is also beside a (on a's right edge)."""
    def fm(mid, conns=(), warps=()):
        return dict(id=mid, tiles=['...'] * 4, connections=[dict(map=m, direction=d, offset=0) for m, d in conns], warps=[dict(map=m) for m in warps])
    if c_borders_a:
        return {'a': fm('a', [('b', 'down'), ('c', 'right')]), 'b': fm('b', [('a', 'up'), ('c', 'down')]), 'c': fm('c', [('b', 'up'), ('a', 'left')])}
    return {'a': fm('a', [('b', 'down')]), 'b': fm('b', [('a', 'up'), ('c', 'down')]), 'c': fm('c', [('b', 'up')])}


def write_old(out, old):
    """The folder as a whole import left it: for each map its height, kept file, one model and its entry."""
    manifest = {}
    for m in ORDER3:
        json.dump(dict(old[m], extra='old-' + m), open(os.path.join(out, m + '_height.json'), 'w'))
        json.dump(dict(models=[]), open(os.path.join(out, m + '_kept.json'), 'w'))
        open(os.path.join(out, m + '_0.glb'), 'wb').write(b'old model of ' + m.encode())
        manifest[m] = dict(scenes=[dict(path='letsgo/%s_0.glb' % m)], heights='letsgo/%s_height.json' % m, kept='letsgo/%s_kept.json' % m)
    json.dump(manifest, open(os.path.join(out, 'scenery.json'), 'w'), indent=1)


class Update:
    """One named update the way import_letsgo_field.main runs it: Cascade (keep_before, clear_maps, hold), run_parts(keep=cascade.keep), finish."""

    def __init__(self, monkeypatch, c_borders_a=False):
        self.root = tempfile.mkdtemp()
        self.out = os.path.join(self.root, 'out')
        self.log = os.path.join(self.root, 'log')
        os.makedirs(self.out)
        os.makedirs(self.log)
        self.script = os.path.join(self.root, 'part.py')
        open(self.script, 'w').write(PART)
        monkeypatch.setattr(field, 'plan', lambda: {m: [] for m in ORDER3})
        monkeypatch.delenv('FR3D_LETSGO_CACHE', raising=False)
        self.maps = world3(c_borders_a)

    def go(self, named, env=None, workers=3, work=None):
        work = work or os.path.join(self.root, 'work%d' % len(os.listdir(self.root)))
        os.makedirs(work, exist_ok=True)
        for f in os.listdir(self.log):
            os.remove(os.path.join(self.log, f))
        named_, readers = field.update_plan(self.out, list(named), ORDER3, self.maps)
        lines, asks = [], []
        c = field.Cascade(self.out, work, self.maps, named_, readers, ORDER3, log=lines.append)
        c.keep_before()
        field.clear_maps(self.out, named_)
        c.hold()

        def keep(part, made, snapshots=None):
            why = c.keep(part, made, snapshots) if snapshots else c.keep(part, made)
            asks.append((list(part), set(made), dict(snapshots or {}), why))
            return why
        e = dict(os.environ, FAKE_LOG=self.log, FAKE_SIGNAL='1', **(env or {}))

        def launch(index, part, part_out, part_work, base):
            return subprocess.Popen([sys.executable, '-I', '-u', self.script, 'romfs', part_out, part[0]], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, env=e)
        err = None
        try:
            field_parts.run_parts([[m] for m in ORDER3], {m: field.neighbours_of(m, self.maps) for m in ORDER3}, self.out, work, launch, say=lines.append,
                                  workers=workers, keep=keep)
            c.finish()
        except subprocess.CalledProcessError as ex:
            err = ex
        stamp = lambda m, w: float(open(os.path.join(self.log, m + '.' + w)).read()) if os.path.exists(os.path.join(self.log, m + '.' + w)) else None
        seeded = lambda m: json.load(open(os.path.join(self.log, m + '.seeded')))
        return dict(c=c, err=err, asks=asks, lines=lines, began=lambda m: stamp(m, 'began'), ended=lambda m: stamp(m, 'ended'), seeded=seeded, work=work)

    def files(self):
        return sorted(os.listdir(self.out))


def test_case1_a_reader_kept_for_a_change_it_does_not_read_does_not_hide_the_change_from_the_next_reader(monkeypatch):
    """Chain a -> b -> c, c also beside a. a is named and only a sample b does not read changes (b reads a's bottom row, c a's right column): b is skipped; c must
    still be asked against a's NEW edge data, be made again, and read b as the folder holds it."""
    u = Update(monkeypatch, c_borders_a=True)
    old_a = dict(OLD_SAME, grid=[[1.5, 7.7], [3.5, 4.5]])      # the right column differs from what a becomes, the bottom row does not
    write_old(u.out, {'a': old_a, 'b': OLD_SAME, 'c': OLD_SAME})
    old_b = {n: open(os.path.join(u.out, n), 'rb').read() for n in u.files() if n.startswith('b_')}
    r = u.go(['a'], env={'FAKE_a': '0.4,0,0', 'FAKE_HOLD_a': 'c'})
    assert r['err'] is None
    assert r['c'].kept == ['b'] and r['c'].made_again == ['c'], (r['c'].kept, r['c'].made_again)
    asked = {a[0][0]: a for a in r['asks']}
    assert asked['b'][3] is not None and asked['c'][3] is None
    assert r['asks'].index(asked['b']) < r['asks'].index(asked['c'])
    assert 'a' in asked['c'][1] and set(asked['c'][2]) == {'a'}, 'c is asked with a (running, edge final) in `made` and its folder in `snapshots`, b being kept'
    assert r['began']('c') < r['ended']('a'), 'and c starts at a\'s edge'
    seeded = r['seeded']('c')
    assert json.loads(seeded['a'])['grid'] == EDGE['grid'] and json.loads(seeded['b'])['extra'] == 'old-b'
    assert {n: open(os.path.join(u.out, n), 'rb').read() for n in u.files() if n.startswith('b_')} == old_b, 'b is as the folder held it'
    assert r['began']('b') is None, 'b was never made'


def test_case2_a_reader_is_decided_from_the_map_before_it_as_that_map_is_in_this_run_never_from_its_old_file(monkeypatch):
    """Chain a -> b -> c, a named and changed, so b is made again; b's OLD file differs from what b becomes: c is decided from b's snapshot (b running, edge
    final), is made again, and starts from the snapshot, not from b's old file."""
    u = Update(monkeypatch)
    write_old(u.out, {'a': OLD_OTHER, 'b': OLD_OTHER, 'c': OLD_SAME})
    r = u.go(['a'], env={'FAKE_a': '0.4,0.6,0', 'FAKE_b': '0.4,0,0', 'FAKE_HOLD_b': 'c'})
    assert r['err'] is None
    assert r['c'].made_again == ['b', 'c'], r['c'].made_again
    ask_c = [a for a in r['asks'] if a[0] == ['c']]
    assert len(ask_c) == 1 and 'b' in ask_c[0][2], 'c was asked with the folder of the running b'
    assert r['began']('c') < r['ended']('b')
    assert json.loads(r['seeded']('c')['b'])['grid'] == EDGE['grid'], 'seeded from the snapshot: the old file is neither in the folder nor read'
    # the control: b's old VIEW equals what b becomes, only its bytes differ: c is kept, decided against the new edge and not made for a byte
    u = Update(monkeypatch)
    write_old(u.out, {'a': OLD_OTHER, 'b': OLD_SAME, 'c': OLD_SAME})
    r = u.go(['a'], env={'FAKE_a': '0.4,0.6,0', 'FAKE_b': '0.4,2.0,0'})
    assert r['err'] is None and r['c'].made_again == ['b'] and r['c'].kept == ['c'], (r['c'].made_again, r['c'].kept)


def test_case3_a_part_that_fails_after_its_edge_signal_leaves_nothing_of_the_reader_that_started_on_its_snapshot(monkeypatch):
    """a fails (rc 3) after its signal while b is running on a's snapshot: the run fails, nothing b made is moved into the folder, a's entry is not written."""
    u = Update(monkeypatch)
    write_old(u.out, {'a': OLD_OTHER, 'b': OLD_OTHER, 'c': OLD_SAME})
    r = u.go(['a'], env={'FAKE_a': '0.3,0.3,3', 'FAKE_b': '0,240,0', 'FAKE_WAIT_BEGAN': 'b'})
    assert r['err'] is not None and r['err'].returncode == 3
    assert r['began']('b') is not None and r['ended']('b') is None, 'b started on the snapshot and was ended with the run'
    assert not [n for n in u.files() if n.startswith(('a_', 'b_'))], 'the folder holds nothing of a or b (cleared / held), so nothing of b stands as made'
    # the next run (a succeeds): b is not in the folder, so it is made, from a's new edge
    r2 = u.go(['a'], env={'FAKE_a': '0.3,0.5,0', 'FAKE_b': '0,0,0'})
    assert r2['err'] is None
    assert 'b_height.json' in u.files() and json.load(open(os.path.join(u.out, 'b_height.json')))['extra'] == 'final'


def test_case3_with_keep_going_the_run_still_fails_and_the_reader_made_on_the_snapshot_is_made_again_on_the_next_run(monkeypatch):
    """FR3D_FIELD_KEEP_GOING=1: a fails after its signal, b goes on and ends; the run raises once naming a (field-failed.json). a's files are gone, so
    at the next run b's old view of a is none and what it reads of a's new edge differs: b is made again."""
    u = Update(monkeypatch)
    write_old(u.out, {'a': OLD_OTHER, 'b': OLD_OTHER, 'c': OLD_SAME})
    monkeypatch.setenv('FR3D_FIELD_KEEP_GOING', '1')      # read by the parent (run_parts)
    r = u.go(['a'], env={'FAKE_a': '0.3,0.3,3', 'FAKE_b': '0,0.5,0', 'FAKE_c': '0,0,0', 'FAKE_WAIT_BEGAN': 'b'})
    assert r['err'] is not None and r['err'].returncode == 3, 'the run fails (once, at the end)'
    assert json.load(open(os.path.join(r['work'], 'field-failed.json'))) == ['a']
    assert not [n for n in u.files() if n.startswith('a_')], 'a made nothing'
    assert r['c'].made_again in (['b'], ['b', 'c'])
    monkeypatch.delenv('FR3D_FIELD_KEEP_GOING')
    # next run: nothing is wanted but the failed map, named again; its reader b (made on the snapshot, as the folder holds it) is asked against a's new edge
    r2 = u.go(['a'], env={'FAKE_a': '0.3,0.5,0', 'FAKE_b': '0,0,0', 'FAKE_c': '0,0,0'})
    assert r2['err'] is None
    assert 'b' in r2['c'].made_again, (r2['c'].made_again, r2['c'].kept)
    # c, which read a too and (started after a failed) may have been made with no neighbour data, is made again as well


def test_case5_a_reader_seeds_from_the_running_part_s_snapshot_even_when_the_folder_and_its_manifest_hold_an_old_file_of_that_map(monkeypatch):
    """What `n in base_entries` guarded (git log -S, f16ede5e26): a copy of the seeding test, in the edge_part that decides whether the map is read from a
    running part. A map in base_entries is a map the manifest already held: a released map (in no part: edge_part is None by `where.get`) or, in an update,
    a map made again. The first never reaches the clause's effect; the second is the case this branch wants read from its snapshot."""
    def setup(out):
        json.dump({'res': 4, 'grid': [[9.0]], 'holes': ['0']}, open(os.path.join(out, 'a_height.json'), 'w'))
        json.dump({'a': {'heights': 'a_height.json'}}, open(os.path.join(out, 'scenery.json'), 'w'))
    r = run([['a'], ['b']], {'b': {'a'}}, env={'FAKE_a': '0.5,0,0', 'FAKE_HOLD_a': 'b'}, setup=setup)
    assert r['err'] is None and r['began']('b') < r['ended']('a')
    assert json.loads(r['seeded']('b')['a'])['grid'] == [[1.5, 2.5], [3.5, 4.5]]
    # a released map: in the manifest, in no part, its file in the folder: read from the folder
    def released(out):
        json.dump({'res': 4, 'grid': [[7.0]], 'holes': ['0']}, open(os.path.join(out, 'z_height.json'), 'w'))
        json.dump({'z': {'heights': 'z_height.json'}}, open(os.path.join(out, 'scenery.json'), 'w'))
    r = run([['b']], {'b': {'z'}}, setup=released)
    assert r['err'] is None and json.loads(r['seeded']('b')['z'])['grid'] == [[7.0]]


def test_case5_a_crash_that_left_an_edge_marker_in_the_work_folder_does_not_make_the_next_run_start_a_reader_early(monkeypatch):
    """An update resumed after a crash on the same work folder: the old part folder still holds `a_edge.done` and `a_edge.json` (and the old folder holds a
    manifest entry). The reader must wait for the NEW signal of the part now running, and be seeded from the new snapshot."""
    def prework(work):
        d = os.path.join(work, 'part0', 'out')
        os.makedirs(d)
        json.dump({'res': 4, 'grid': [[6.0]], 'holes': ['0']}, open(os.path.join(d, 'a_edge.json'), 'w'))
        open(os.path.join(d, 'a_edge.done'), 'w').close()

    def setup(out):
        json.dump({'a': {'heights': 'a_height.json'}}, open(os.path.join(out, 'scenery.json'), 'w'))
    r = run([['a'], ['b']], {'b': {'a'}}, env={'FAKE_a': '0.8,1.5,0'}, setup=setup, prework=prework)
    assert r['err'] is None
    assert r['began']('b') > r['began']('a') + 0.7, 'b waited for the new signal (0.8 s), not the old marker'
    assert json.loads(r['seeded']('b')['a'])['grid'] == [[1.5, 2.5], [3.5, 4.5]]


def test_case6_keep_is_asked_once_for_each_part_however_long_it_waits_for_a_worker_or_its_neighbour():
    asked = []

    def keep(part, made, snapshots=None):
        asked.append(part[0])
        return None
    r = run([['a'], ['b'], ['c']], {'b': {'a'}, 'c': {'b'}}, env={'FAKE_a': '0.3,1.5,0', 'FAKE_b': '0.3,1.5,0'}, workers=1, keep=keep)
    assert r['err'] is None
    assert sorted(asked) == ['a', 'b', 'c'], asked


def test_e1_an_update_in_which_every_dependent_map_is_named_levels_the_reader_to_its_neighbour_s_snapshot():
    """Review finding 1 (the line, 1.1.0 to 1.2.1): a and b are both named, so there is no Cascade (keep None) and edge-early is on. The folder holds
    their manifest entries and clear_maps has removed their files. b starts at a's edge signal and must be seeded with a's snapshot; the line's
    `n in base_entries` clause sent it to the folder, which has no height file of a: b was made with its border to a not levelled."""
    def setup(out):
        json.dump({'a': {'heights': 'a_height.json'}, 'b': {'heights': 'b_height.json'}}, open(os.path.join(out, 'scenery.json'), 'w'))      # entries held, files cleared
    r = run([['a'], ['b']], {'b': {'a'}}, env={'FAKE_a': '0.5,0,0', 'FAKE_HOLD_a': 'b'}, setup=setup)
    assert r['err'] is None
    assert r['began']('b') < r['ended']('a'), 'b started at a\'s signal'
    assert 'a' in r['seeded']('b'), 'b is seeded with a height file of a'
    assert json.loads(r['seeded']('b')['a'])['grid'] == [[1.5, 2.5], [3.5, 4.5]]


def test_e1_the_same_with_the_part_size_above_one_and_with_the_real_update_plan(monkeypatch):
    """The whole update with every map named (update_plan gives no reader, so no Cascade): c, which reads b and a, is levelled to both."""
    u = Update(monkeypatch, c_borders_a=True)
    write_old(u.out, {'a': OLD_OTHER, 'b': OLD_OTHER, 'c': OLD_OTHER})
    named, readers = field.update_plan(u.out, ['a', 'b', 'c'], ORDER3, u.maps)
    assert readers == [], 'every dependent is named: no reader'
    r = u.go(['a', 'b', 'c'], env={'FAKE_a': '0.4,1.5,0', 'FAKE_b': '0.4,1.5,0'})
    assert r['err'] is None
    assert r['asks'] == [] or all(a[3] is None for a in r['asks'])
    for m, nb in (('b', 'a'), ('c', 'a'), ('c', 'b')):
        assert json.loads(r['seeded'](m)[nb])['grid'] == EDGE['grid'], (m, nb, 'seeded from the snapshot of the map it borders')
