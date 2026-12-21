"""FR3D_PROFILE_PARTS=<dir>: each process of an import (the run's parent and every part) writes one cProfile file there; unset, nothing changes.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_profile_parts.py"""
import os
import pstats
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import profile_parts  # noqa: E402


def test_unset_runs_and_writes_nothing(monkeypatch, tmp_path):
    monkeypatch.delenv('FR3D_PROFILE_PARTS', raising=False)
    monkeypatch.chdir(tmp_path)
    got = []
    profile_parts.run(lambda: got.append(1), ['s.py', 'x', 'y', 'route12'])
    assert got == [1] and list(tmp_path.iterdir()) == []


def test_set_writes_one_readable_file_named_for_the_maps(monkeypatch, tmp_path):
    d = tmp_path / 'prof'
    monkeypatch.setenv('FR3D_PROFILE_PARTS', str(d))
    profile_parts.run(lambda: sum(i * i for i in range(1000)), ['s.py', 'romfs', 'out', 'route12', 'celadon'])
    files = [f.name for f in d.iterdir()]
    assert len(files) == 1 and files[0].startswith('route12-celadon-') and files[0].endswith('.prof')
    assert pstats.Stats(str(d / files[0])).total_calls > 0


def test_a_part_that_fails_still_writes_its_file(monkeypatch, tmp_path):
    monkeypatch.setenv('FR3D_PROFILE_PARTS', str(tmp_path))
    def boom():
        raise SystemExit(4)
    try:
        profile_parts.run(boom, ['s.py', 'r', 'o', 'viridian'])
    except SystemExit as e:
        assert e.code == 4
    assert len(list(tmp_path.glob('viridian-*.prof'))) == 1


def test_no_maps_means_the_parent(monkeypatch, tmp_path):
    monkeypatch.setenv('FR3D_PROFILE_PARTS', str(tmp_path))
    profile_parts.run(lambda: None, ['s.py', 'r', 'o'])
    assert len(list(tmp_path.glob('parent-*.prof'))) == 1


def test_a_rooms_worker_writes_one_file_for_each_room_and_unset_writes_none(monkeypatch, tmp_path):
    # the rooms importer: import_letsgo_rooms._make_one runs each room under run_named(room map), the parent under "parent"
    monkeypatch.delenv('FR3D_PROFILE_PARTS', raising=False)
    got = []
    assert profile_parts.run_named('PalletTown_ProfessorOaksLab', lambda: got.append(2) or 7) == 7 and got == [2] and list(tmp_path.iterdir()) == []
    d = tmp_path / 'rooms'
    monkeypatch.setenv('FR3D_PROFILE_PARTS', str(d))
    assert profile_parts.run_named('PalletTown_ProfessorOaksLab', lambda: sum(range(100))) == 4950
    profile_parts.run_named('parent', lambda: None)
    names = sorted(f.name.rsplit('-', 1)[0] for f in d.iterdir())
    assert names == ['PalletTown_ProfessorOaksLab', 'parent']


def test_the_rooms_importer_runs_each_room_and_its_parent_through_run_named():
    src = open(os.path.join(HERE, 'import_letsgo_rooms.py'), encoding='utf-8').read()
    assert 'profile_parts.run_named(room["map"]' in src and 'profile_parts.run_named("parent"' in src
