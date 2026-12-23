"""D-1454: a Setup stopped in Brilliant Diamond's models goes on from every model that is whole. Made-up files, no game file.
Run: python -m pytest tools/letsgo/test_bdsp_goes_on.py"""
import json
import os
import sys
import types

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bdsp_balls as bb
import bdsp_import as bi
import bdsp_people
import bdsp_reader as br
import test_bdsp_stages as ts

CAT = [ts.info(ts.row(k, 0, 0, rare)) for k in (152, 153) for rare in (0, 1)]


def bu(read, stop_at=None):
    """The made-up reader; `read` collects the kinds it opened, `stop_at` is the kind at which the run is stopped."""
    made = ts.made_up_bu(lambda r: ts.tr.tiny_png())

    def read_kind(romfs, r):
        if r['MonsNo'] == stop_at:
            raise KeyboardInterrupt      # not an Exception: no kind's own failure, the run ends here
        read.append(r['MonsNo'])
        return made.read_kind(romfs, r)

    return types.SimpleNamespace(read_kind=read_kind, read_motion_timing=made.read_motion_timing)


def run(out, read, stop_at=None):
    return bi.finish('romfs', str(out), [152, 153], CAT, bu(read, stop_at), ts.NO_BALLS, report=False)


def files(out):
    return {os.path.relpath(os.path.join(d, f), out).replace(os.sep, '/'): open(os.path.join(d, f), 'rb').read() for d, _, names in os.walk(out) for f in names}


@pytest.fixture
def setup_run(monkeypatch):
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')


def test_after_a_stop_only_what_was_not_whole_is_made(tmp_path, setup_run):
    run(tmp_path / 'clean', [])
    out = tmp_path / 'stopped'
    with pytest.raises(KeyboardInterrupt):
        run(out, [], stop_at=153)
    assert not (out / 'models' / 'slice-models.json').exists()
    read = []
    assert run(out, read) == 0
    assert set(read) == {153}, 'bd0152 was whole: it is not read again'
    assert files(out) == files(tmp_path / 'clean'), 'as a run that was never stopped, and no record is left in the game'


@pytest.mark.parametrize('damage', [lambda p: os.remove(p), lambda p: p.write_bytes(p.read_bytes()[:10])])
def test_a_half_written_model_is_made_again(tmp_path, setup_run, damage):
    run(tmp_path / 'clean', [])
    out = tmp_path / 'stopped'
    with pytest.raises(KeyboardInterrupt):
        run(out, [], stop_at=153)
    damage(out / 'models' / 'bd0152' / 'bd0152.glb')
    read = []
    assert run(out, read) == 0
    assert set(read) == {152, 153}
    assert files(out) == files(tmp_path / 'clean')


def test_kept_work_outlives_a_new_version_of_the_importer(tmp_path, setup_run, monkeypatch):
    """D-1457: which kinds a new version makes again is for its Setup rows to say (goes_on.rs bd_begin), not for a stamp of the importer's code."""
    with pytest.raises(KeyboardInterrupt):
        run(tmp_path, [], stop_at=153)
    monkeypatch.setattr(bi.st, 'code_stamp', lambda: 'a newer importer', raising=False)
    read = []
    assert run(tmp_path, read) == 0
    assert set(read) == {153}


def test_without_setups_word_nothing_is_recorded_or_taken(tmp_path, monkeypatch):
    monkeypatch.delenv('FR3D_LETSGO_GOES_ON', raising=False)
    with pytest.raises(KeyboardInterrupt):
        run(tmp_path, [], stop_at=153)
    assert not (tmp_path / 'models' / '.made').exists()
    read = []
    assert run(tmp_path, read) == 0
    assert set(read) == {152, 153}


def test_after_a_stop_only_the_balls_not_whole_are_made(tmp_path, setup_run, monkeypatch):
    read, sequences, stop = [], [], [bb.BALLS[2][0]]

    def read_ball(romfs, n, spans):
        if n in stop:
            raise KeyboardInterrupt
        read.append(n)
        return None, [], [], {'Idle': None}, {}

    monkeypatch.setattr(bb, 'read_sequence', lambda romfs, s: sequences.append(s))
    monkeypatch.setattr(bb, 'role_spans', lambda s: {})
    monkeypatch.setattr(bb, 'read_ball', read_ball)
    monkeypatch.setattr(br, 'write_model', lambda *a: (b'ball' * 4, {}))
    monkeypatch.setattr(br, 'parse_glb', lambda data: None)
    with pytest.raises(KeyboardInterrupt):
        bb.write_balls('romfs', str(tmp_path))
    stop.clear()
    (tmp_path / ('ball_' + bb.BALLS[0][1]) / ('ball_%s.glb' % bb.BALLS[0][1])).write_bytes(b'ba')      # half written
    read.clear()
    entries, failed, _ = bb.write_balls('romfs', str(tmp_path))
    assert failed == {} and [e['key'] for e in entries] == ['ball_' + k for _, k in bb.BALLS]
    assert read == [bb.BALLS[0][0]] + [n for n, _ in bb.BALLS[2:]]
    read.clear(), sequences.clear()
    assert bb.write_balls('romfs', str(tmp_path))[0] == entries
    assert read == [] and sequences == [], 'all whole: nothing of the game is opened'


def test_after_a_stop_only_the_people_not_whole_are_made(tmp_path, setup_run, monkeypatch):
    made, stop = [], [bdsp_people.CLASSES[1][1]]

    def make_person(romfs, models, cls, bu_, own_height, measured):
        key = cls[1]
        if key in stop:
            raise KeyboardInterrupt
        made.append(key)
        os.makedirs(os.path.join(models, key), exist_ok=True)
        with open(os.path.join(models, key, key + '.glb'), 'wb') as f:
            f.write(b'person')
        return dict(key=key, file='models/%s/%s.glb' % (key, key), source='bdsp')

    monkeypatch.setattr(bdsp_people, 'make_person', make_person)
    with pytest.raises(KeyboardInterrupt):
        bdsp_people.make_people('romfs', str(tmp_path), None, log=lambda line: None)
    stop.clear()
    made.clear()
    assert bdsp_people.make_people('romfs', str(tmp_path), None, log=lambda line: None) == {}
    assert made == [c[1] for c in bdsp_people.CLASSES[1:]]
    manifest = json.loads((tmp_path / 'models' / 'slice-models.json').read_text())
    assert sorted(e['key'] for e in manifest) == sorted(c[1] for c in bdsp_people.CLASSES)


def test_a_run_beside_lets_go_keeps_its_records_until_it_is_taken_in(tmp_path, setup_run, monkeypatch):
    monkeypatch.setenv('FR3D_IMPORT_BESIDE', str(tmp_path / 'letsgo-runs'))
    assert run(tmp_path, []) == 0
    read = []      # Setup was stopped while Let's Go still ran: the next run makes none of them again
    assert run(tmp_path, read) == 0
    assert read == []
