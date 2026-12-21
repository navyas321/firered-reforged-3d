"""Proposal 2 of the Brilliant Diamond review (D-1291): the importer makes its variants by several processes (par.run_ordered, as Let's Go's Pokemon are),
and the files, the manifest and the report are those of the one-core run (FR3D_IMPORT_WORKERS=1), byte for byte, on made-up kinds (no game file).
Run: python -m pytest tools/letsgo/test_bdsp_parallel.py

The reader is THIS module (read_kind and read_motion_timing below): a worker imports it by name, as it imports bdsp_unity."""
import json
import os
import sys
import time
import types

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bdsp_clips as bc
import bdsp_import as bi
import bdsp_reader as br
import test_bdsp_reader as tr
import test_bdsp_stages as ts

NO_BALLS = types.SimpleNamespace(BALLS=[], write_balls=lambda romfs, models: ([], {}, {}))
KINDS = [152, 153, 154, 155, 156, 157]
NO_TIMING = 155      # the table has no hit row for this kind: it fails, named, in the report, and the rest go on


def read_kind(romfs, r):
    """The made-up prefab of the stage tests, its picture chosen by the row's kind and Rare (so every file differs from the others)."""
    pids = os.environ.get('BDSP_TEST_PIDS')
    if pids:
        with open(pids, 'a') as f:
            f.write('%d\n' % os.getpid())
        time.sleep(0.2)      # so that units overlap and the pool is seen to use more than one process
    sk = br.Skeleton(tr.prefab(), clip_origin_scale=(1.0, 1.0, 1.0))
    ibm = [[1, 0, 0, -0.5], [0, 1, 0, -1.0], [0, 0, 1, 0], [0, 0, 0, 1]]
    mesh = dict(name='Body', pos=[br.convert_vertex(v) for v in ((0, 0, 0), (1, 0, 0), (0, 1, 0))], nrm=[br.convert_vertex((0, 0, 1))] * 3,
                uv=[(0, 1), (1, 1), (0, 0)], joints=[(0, 0, 0, 0)] * 3, weights=[(1.0, 0, 0, 0)] * 3, skin_nodes=[2], ibm=[ibm],
                prims=[(br.convert_triangles([(0, 1, 2)]), 0)], hidden=False)
    png = tr.tiny_png()[:-12] + bytes([r['MonsNo'] % 256, r['Rare'], r['Sex'], 7]) * 3 if r['Rare'] else tr.tiny_png()[:-12] + bytes([r['MonsNo'] % 256]) * 12
    mat = tr.material('Body', png, (br.GL_MIRROR, br.GL_REPEAT))
    clip = bc.Clip(tr.walk_clip())
    chosen = {role: ('ba20_buturi01' if role == 'Attack' else 'fi20_walk01', clip) for role in ('Idle', 'Walk', 'Run', 'Attack', 'Hurt')}
    rep = dict(missing_roles=['Faint'], materials=[dict(renderer='Body', material='Body', written='OPAQUE')],
               undrawn_submeshes=['Body: submesh 1 has no material, so Unity does not draw it'])
    return sk, [mesh], [mat], chosen, rep


def read_motion_timing(romfs):
    return [ts.timing(k, sex, Buturi01=7 + k % 5) for k in KINDS if k != NO_TIMING for sex in (0, 1)]


def catalog():
    rows = []
    for k in KINDS:
        rows += [dict(ts.row(k), BattleScale=1.0 + k % 3, WalkSpeed=1.0, RunSpeed=2.0), dict(ts.row(k, 0, 0, 1), BattleScale=1.0 + k % 3, WalkSpeed=1.0, RunSpeed=2.0)]
        if k % 2:      # a female look for the odd ones
            rows += [dict(ts.row(k, 0, 1, 0, 'pm%04d_01_00' % k), BattleScale=1.0, WalkSpeed=1.0, RunSpeed=2.0),
                     dict(ts.row(k, 0, 1, 1, 'pm%04d_01_01' % k), BattleScale=1.0, WalkSpeed=1.0, RunSpeed=2.0)]
    return rows


def run(out, workers, monkeypatch):
    monkeypatch.setenv('FR3D_IMPORT_WORKERS', str(workers))
    pids = out.parent / (out.name + '.pids')
    monkeypatch.setenv('BDSP_TEST_PIDS', str(pids))
    (out / 'models').mkdir(parents=True)
    (out / 'models' / 'slice-models.json').write_text(json.dumps([dict(key='pikachu', file='models/pikachu/pikachu.glb')]))
    code = bi.finish('romfs', str(out), KINDS, catalog(), sys.modules[__name__], NO_BALLS)
    report = json.loads((out / 'bdsp-report.json').read_text())
    report.pop('seconds')
    files = {os.path.relpath(os.path.join(d, f), out): open(os.path.join(d, f), 'rb').read() for d, _, fs in os.walk(out) for f in fs if f != 'bdsp-report.json'}
    return code, report, files, set(pids.read_text().split())


def test_the_variants_made_by_several_processes_are_the_one_core_files(tmp_path, monkeypatch):
    one = run(tmp_path / 'one', 1, monkeypatch)
    many = run(tmp_path / 'many', 3, monkeypatch)
    assert len(one[3]) == 1 and len(many[3]) > 1, 'the one-core run is one process; the other is several: %s %s' % (one[3], many[3])
    assert one[0] == many[0] == 1, 'the kind with no hit row fails the run in both'
    assert list(one[1]['failed']) == ['bd%04d' % NO_TIMING] == list(many[1]['failed']), one[1]['failed']
    assert many[1] == one[1], 'the report: the looks, the blend lines and the failures, in the variants\' order'
    assert sorted(many[2]) == sorted(one[2]) and len(one[2]) > 12
    assert [k for k in many[2] if many[2][k] != one[2][k]] == [], 'every file, the manifest included, equal byte for byte'
    manifest = json.loads(many[2][os.path.join('models', 'slice-models.json')])
    assert [e['key'] for e in manifest][0] == 'pikachu' and len(manifest) == 1 + len(KINDS) - 1, 'Let\'s Go\'s entry kept, the kind that failed not in it'
    assert not any('bd%04d' % NO_TIMING in k for k in many[2] if k.startswith('models' + os.sep + 'bd')), 'no folder for the failed kind'
