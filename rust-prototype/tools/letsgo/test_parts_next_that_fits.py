"""Design Setup order 3.3 a: run_parts went through the waiting maps in the table's order and stopped at the first one the memory gate refused,
so a small map behind a large one waited though it would fit. It goes on to the next that fits; the large one still starts when nothing runs."""
import json
import os
import subprocess
import sys

import field_parts
import par

PART = """
import json, os, sys, time
mid, out = sys.argv[1], sys.argv[2]
print('field: %s (1 of 1)' % mid, flush=True)
time.sleep(1.5 if mid == 'first' else 0.1)
json.dump({mid: {'scenes': []}}, open(os.path.join(out, 'scenery.json'), 'w'))
"""


def test_a_map_that_fits_starts_past_one_that_does_not(tmp_path, monkeypatch):
    out, work = str(tmp_path / 'out'), str(tmp_path / 'work')
    os.makedirs(out)
    os.makedirs(work)
    monkeypatch.setenv(par.FIGURE_FILE_ENV, str(tmp_path / 'figure.txt'))
    started = []
    # the gate: the large map fits only while nothing runs; the others always do
    monkeypatch.setattr(par.MemoryGate, 'figure_for', lambda self, *names: 100 if 'large' in names else 1)
    monkeypatch.setattr(par.MemoryGate, 'may_start', lambda self, running, workers, free=None, figure=None, **kw: running == 0 or figure != 100)

    def launch(index, part, part_out, part_work, base):
        started.append(part[0])
        return subprocess.Popen([sys.executable, '-c', PART, part[0], part_out], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)

    field_parts.run_parts([['first'], ['large'], ['small']], {}, out, work, launch, say=lambda line: None, workers=3)
    assert started == ['first', 'small', 'large'], started
    with open(os.path.join(out, 'scenery.json'), encoding='utf-8') as f:
        assert sorted(json.load(f)) == ['first', 'large', 'small']
