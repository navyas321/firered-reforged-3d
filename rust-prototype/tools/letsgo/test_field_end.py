"""The importer's end: a file held for a moment (a virus scanner) is tried again, and a run in which one map stopped keys the others, says the passes ended
and only then leaves with exit 3 (else the next run makes every map again)."""
import json
import os

import pytest

import glb_stage
import import_letsgo_field as imp
import map_keys
import stopped


def held_for(monkeypatch, name, times):
    real, left = getattr(os, name), [times]

    def busy(*a, **k):
        if left[0]:
            left[0] -= 1
            raise PermissionError(13, 'the file is used by another process')
        return real(*a, **k)
    monkeypatch.setattr(os, name, busy)
    return left


def test_a_made_file_held_for_a_moment_is_put_in_place_at_the_next_try(tmp_path, monkeypatch):
    path = str(tmp_path / 'a.glb')
    left = held_for(monkeypatch, 'replace', 2)
    glb_stage.put(path, b'new')
    assert left == [0] and open(path, 'rb').read() == b'new'


def test_a_held_file_is_given_back_at_the_next_try(tmp_path, monkeypatch):
    keep, path = tmp_path / 'keep', tmp_path / 'a.glb'
    keep.write_bytes(b'old')
    path.write_bytes(b'half')
    left = held_for(monkeypatch, 'replace', 2)
    stopped.give_back(str(keep), str(path), (True, None))
    assert left == [0] and path.read_bytes() == b'old'


def test_a_file_that_stays_held_still_stops(tmp_path, monkeypatch):
    held_for(monkeypatch, 'replace', 10 ** 6)
    monkeypatch.setattr(glb_stage.time, 'sleep', lambda s: None)
    with pytest.raises(PermissionError):
        glb_stage.put(str(tmp_path / 'a.glb'), b'new')


def test_a_run_with_one_stopped_map_keys_the_others_ends_the_passes_and_then_exits_3(tmp_path, monkeypatch):
    out, work = str(tmp_path / 'out'), str(tmp_path / 'work')
    os.makedirs(out)
    json.dump({'m1': dict(scenes=[]), 'm2': dict(scenes=[])}, open(os.path.join(out, 'scenery.json'), 'w'))
    map_keys.set_unpassed(out, ['m2'])
    for name, value in (('export_door_pictures', lambda *a, **k: None), ('key_globals', lambda *a: ('g', 'r')), ('released_without_entries', lambda o: []),
                        ('world', lambda: {'m1': {}, 'm2': {}}), ('field_order', lambda *a: (['m1', 'm2'], ['m1', 'm2'])), ('keyed_plan', lambda *a: []),
                        ('water_pass', lambda *a, **k: None), ('write_walls', lambda *a, **k: None), ('plan', lambda: {'m1': [], 'm2': []}),
                        ('map_sources', lambda *a: {})):
        monkeypatch.setattr(imp, name, value)
    monkeypatch.setattr(imp.late_bare, 'run', lambda *a, **k: None)
    monkeypatch.setattr(imp.far_reach, 'run', lambda *a, **k: None)
    monkeypatch.setattr(map_keys, 'entry', lambda *a, **k: dict(key='k', refs=[], reach='r', sources='s', funcs='f'))
    monkeypatch.setattr(stopped, 'STOPPED', [('m1', 'water', 'it broke')])
    monkeypatch.setenv('FR3D_LETSGO_FIELD_MAPS', 'm1')
    for name in ('FR3D_LETSGO_WORK', 'FR3D_CROWN_OWNERS', 'FR3D_CROWN_WORKERS', 'FR3D_MAP_KEYS_REACH'):      # main sets these: put back after the test
        monkeypatch.setenv(name, work)
    with pytest.raises(SystemExit) as end:
        imp.main('romfs', out, work, log=lambda *a: None)
    assert end.value.code == stopped.EXIT_STOPPED
    assert not map_keys.unpassed(out)['passing'], 'the next run would make every map again'
    assert sorted(map_keys.load(out)) == ['m2'], 'a stopped map holds no key, the others do'
