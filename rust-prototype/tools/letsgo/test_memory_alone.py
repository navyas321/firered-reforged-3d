"""import-memory-stop: a map or room that ran out of memory beside the others is made again alone; a second time, alone, stops the run."""
import json
import os
import subprocess
import sys

import pytest

import field_parts
import import_letsgo_rooms as rooms

PART = """
import json, os, sys
mid, out, marks, fails = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
mark = os.path.join(marks, mid)
tried = len(open(mark).read()) if os.path.exists(mark) else 0
open(mark, 'a').write('x')
print('field: %s (1 of 1)' % mid, flush=True)
if mid == 'b' and tried < fails:
    print('MemoryError: field: b ran out of memory: close other programs and run Setup again')
    sys.exit(1)
json.dump({mid: {'scenes': []}}, open(os.path.join(out, 'scenery.json'), 'w'))
"""


def run(tmp_path, fails):
    out, work, marks = (str(tmp_path / n) for n in ('out', 'work', 'marks'))
    for d in (out, work, marks):
        os.makedirs(d)
    said = []

    def launch(index, part, part_out, part_work, base):
        return subprocess.Popen([sys.executable, '-c', PART, part[0], part_out, marks, str(fails)], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)

    field_parts.run_parts([['a'], ['b'], ['c']], {'c': {'b'}}, out, work, launch, say=said.append, workers=2)
    return said, out, marks


def test_a_map_that_runs_out_of_memory_once_is_made_again_alone(tmp_path):
    said, out, marks = run(tmp_path, 1)
    assert sorted(json.load(open(os.path.join(out, 'scenery.json')))) == ['a', 'b', 'c'], 'every map is made, the one that waited for it too'
    assert open(os.path.join(marks, 'b')).read() == 'xx'
    assert any('made again alone' in line for line in said)
    assert sorted(line for line in said if line.startswith('field: b (')) == [line for line in said if line.startswith('field: b (')]
    assert len({line for line in said if line.startswith('field: b (')}) == 1, 'it keeps its number'


def test_a_map_that_runs_out_of_memory_alone_stops_the_run(tmp_path):
    with pytest.raises(subprocess.CalledProcessError):
        run(tmp_path, 2)


def test_a_room_that_runs_out_of_memory_once_is_made_again_and_twice_stops(monkeypatch):
    tries = []

    def make_one(_run, room, lines, fails):
        tries.append(room['map'])
        if len(tries) <= fails:
            raise MemoryError()
        return dict(rooms={})

    rows, log = [dict(map='made_up_house')], []
    for fails in (1, 2):
        tries.clear()
        monkeypatch.setattr(rooms, 'make_one_room', lambda r, room, lines, fails=fails: make_one(r, room, lines, fails))
        monkeypatch.setattr(rooms, '_RUN', None, raising=False)
        first = [rooms._make_one(rows[0])]
        assert first[0]['short']
        if fails == 1:
            assert rooms.again_alone(rows, first, rooms._make_one, log.append)[0]['name'] == 'made_up_house'
        else:
            with pytest.raises(MemoryError, match='made_up_house ran out of memory'):
                rooms.again_alone(rows, first, rooms._make_one, log.append)
