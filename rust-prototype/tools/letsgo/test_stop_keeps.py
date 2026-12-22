"""import-stop-keeps: a run that stops leaves its finished maps with their keys, so the next run on the same code takes them as they are."""
import os
import subprocess
import sys

import pytest

import field_parts
import import_letsgo_field as f
import map_keys

HERE = os.path.dirname(os.path.abspath(__file__))
PART = """
import json, os, sys
sys.path.insert(0, sys.argv[1])
import map_keys
mid, out = sys.argv[2], sys.argv[3]
if mid == 'c':
    sys.exit(1)
map_keys.write_fragment(out, mid, map_keys.entry('src-' + mid, ['map_keys:load'], global_digest='', reach='r'))
open(os.path.join(out, mid + '_height.json'), 'w').write('{}')
json.dump({mid: {'scenes': []}}, open(os.path.join(out, 'scenery.json'), 'w'))
"""


def test_the_next_run_makes_only_the_map_that_stopped(tmp_path, monkeypatch):
    out, work = str(tmp_path / 'out'), str(tmp_path / 'work')
    os.makedirs(out)
    os.makedirs(work)
    monkeypatch.setattr(f, 'key_globals', lambda romfs, out: ('g', 'r'))
    monkeypatch.setattr(f, 'plan', lambda: {m: [] for m in 'abc'})
    monkeypatch.setattr(f, 'field_order', lambda only: (list('abc'), list('abc')))
    monkeypatch.setattr(f, 'map_sources', lambda mid, rows, maps: 'src-' + mid)
    monkeypatch.delenv('FR3D_LETSGO_KEYED_MAPS', raising=False)

    def launch(index, part, part_out, part_work, base):
        return subprocess.Popen([sys.executable, '-c', PART, HERE, part[0], part_out], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)

    with pytest.raises(subprocess.CalledProcessError):
        field_parts.run_parts([['a'], ['b'], ['c']], {}, out, work, launch, say=lambda line: None, workers=1, finished=lambda: f.keep_made(out, 'romfs'))
    assert sorted(map_keys.load(out)) == ['a', 'b']
    assert sorted(f.held_entries(out)) == ['a', 'b'], 'their entries are in scenery.json too'

    maps = {m: {} for m in 'abc'}
    assert f.keyed_plan(out, 'romfs', ['a', 'b', 'c'], maps) == ['c'], 'named by the rows, yet taken as they are'
    map_keys.forget(out, ['c'])
    assert f.passes_over(out, ['c']) == ['a', 'b', 'c'], 'the passes that never ran run over the kept ones too'

    assert f.keyed_plan(out, 'romfs', ['a', 'b', 'c'], maps) == ['a', 'b', 'c'], 'stopped inside those passes: made again'
