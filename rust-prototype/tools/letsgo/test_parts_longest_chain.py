"""Design Setup order 3.3 b: ready maps were handed out in the table's order, so the map with the longest line of maps waiting behind it could
start late and the end of the stage ran one map alone. They go out by the longest chain behind them, in the table's order among equals."""
import subprocess
import sys

import field_parts

PART = """
import json, os, sys
mid, out = sys.argv[1], sys.argv[2]
print('field: %s (1 of 1)' % mid, flush=True)
json.dump({mid: {'scenes': []}}, open(os.path.join(out, 'scenery.json'), 'w'))
"""


def test_the_map_with_the_longest_chain_behind_it_starts_first(tmp_path):
    out, work = str(tmp_path / 'out'), str(tmp_path / 'work')
    for d in (out, work):
        (tmp_path / d).mkdir()
    started = []

    def launch(index, part, part_out, part_work, base):
        started.append(part[0])
        return subprocess.Popen([sys.executable, '-c', PART, part[0], part_out], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)

    # e reads d, which reads c: c has a chain of three behind it; a and b have none
    field_parts.run_parts([['a'], ['b'], ['c'], ['d'], ['e']], {'d': {'c'}, 'e': {'d'}}, out, work, launch, say=lambda line: None, workers=1)
    assert started == ['c', 'd', 'a', 'b', 'e'], started
