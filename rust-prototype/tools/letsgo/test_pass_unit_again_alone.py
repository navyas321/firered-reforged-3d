"""pass-unit-again-alone (12-22, the owner's install): a water, border or wall unit that runs out of memory is made again alone after the
others, on the files as they were before it, and the run goes on. Before this one unit's MemoryError ended the whole import. Made-up files.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_pass_unit_again_alone.py"""
import json
import os
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import par  # noqa: E402
import stopped  # noqa: E402


def half_then_out_of_memory(unit):
    """A pass's unit: it reads its map's file, writes it, and for the map `b` runs out of memory after the write, the first time only
    (`always`: every time). (at the top of a module: a worker process imports it by name)"""
    out, mid, always = unit
    path = os.path.join(out, mid + '_ground.json')
    with open(path, encoding='utf-8') as f:
        was = json.load(f)
    with open(path + '.part', 'w', encoding='utf-8') as f:
        json.dump(was + ['cut'], f)
    os.replace(path + '.part', path)
    tried = os.path.join(out, mid + '.tried')
    again = os.path.exists(tried)
    open(tried, 'w').close()
    if mid == 'b' and (always or not again):
        raise MemoryError('made up')
    return mid


def files(out):
    got = {}
    for mid in 'abcd':
        with open(os.path.join(out, mid + '_ground.json'), encoding='utf-8') as f:
            got[mid] = json.load(f)
    return got


def made(out):
    for mid in 'abcd':
        with open(os.path.join(out, mid + '_ground.json'), 'w', encoding='utf-8') as f:
            json.dump([], f)


def run(out, always, done):
    units = [(out, mid, always) for mid in 'abcd']
    with stopped.keeping(out):
        return par.run_ordered(stopped.Guard('wet rules', half_then_out_of_memory), units, n=2, memory=True, gate='test',
                               finished=lambda i, unit, result: done.append(unit[1]), again_alone=True)


def test_a_unit_out_of_memory_is_made_again_alone_and_the_run_ends_whole(tmp_path, capsys):
    out = str(tmp_path)
    made(out)
    done = []
    assert run(out, False, done) == ['a', 'b', 'c', 'd']
    assert files(out) == {m: ['cut'] for m in 'abcd'}, 'b was cut once, on the file as it was, not on the half-made one'
    assert done[-1] == 'b' and sorted(done) == list('abcd'), done
    assert 'ran out of memory: made again alone' in capsys.readouterr().out


def test_a_unit_that_runs_out_alone_too_stops_the_run_with_its_files_as_they_were(tmp_path):
    out = str(tmp_path)
    made(out)
    with pytest.raises(MemoryError):
        run(out, True, [])
    assert files(out)['b'] == []


def test_the_passes_ask_for_it():
    here = os.path.dirname(os.path.abspath(__file__))
    for name, gates in (('import_letsgo_field.py', ("gate='walls'", "gate='borders'", "gate='wet'")), ('late_bare.py', ('Guard(\'late bare\'',)), ('far_reach.py', ("gate='far'",))):
        with open(os.path.join(here, name), encoding='utf-8') as f:
            lines = f.read().split('\n')
        for gate in gates:
            at = next(i for i, l in enumerate(lines) if gate in l and 'run_ordered' in l)
            assert 'again_alone=True' in ' '.join(lines[at:at + 3]), (name, gate)
