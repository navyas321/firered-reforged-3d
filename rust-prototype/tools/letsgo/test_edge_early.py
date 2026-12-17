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
if code:
    sys.exit(code)
json.dump(dict(edge, extra='final'), open(os.path.join(out, m + '_height.json'), 'w'))
json.dump({m: {'heights': m + '_height.json'}}, open(os.path.join(out, 'scenery.json'), 'w'))
with open(os.path.join(os.environ['FAKE_LOG'], m + '.ended'), 'w') as f:
    f.write(repr(time.time()))
'''


def run(parts, neighbours, env=None, workers=3, signal=True, setup=None):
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
        field_parts.run_parts(parts, neighbours, out, work, launch, say=lines.append, workers=workers)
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
    r = run([['a'], ['b']], {'b': {'a'}}, env={'FAKE_a': '0.3,1.5,3', 'FAKE_b': '0,5,0'})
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
