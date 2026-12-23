"""Setup's world stage on a made-up world: no Let's Go or FireRed data."""
import json
import os

import pytest

import import_letsgo_world as stage


def game(tmp_path, data=True):
    out = tmp_path / 'assets' / 'letsgo'
    out.mkdir(parents=True)
    if data:
        (tmp_path / 'data').mkdir()
        for name in ('world.json', 'field.json'):
            (tmp_path / 'data' / name).write_text('{}')
    return str(out)


def fakes(ran, lines=()):
    def read(romfs, world, say):
        ran.append(('read', os.path.basename(world)))

    def lay(world, data):
        ran.append(('lay', os.path.basename(data)))
        return 'laid'

    def make(romfs, world, work, log):
        ran.append(('make', os.path.isdir(work)))
        for line in lines:
            log(line)
    return read, lay, make


def test_the_reader_then_the_layers_then_the_maker_and_no_work_folder_left(tmp_path):
    ran, said = [], []
    out = game(tmp_path)
    assert stage.make('romfs', out, say=said.append, steps=fakes(ran, ['world: a made (3 files, 0 objects placed)'])) == []
    assert ran == [('read', 'world'), ('lay', 'data'), ('make', True)] and not os.path.exists(os.path.join(out, 'world', '.work'))
    assert not [line for line in said if line.startswith('STOPPED')]


def test_a_zone_refused_is_named_as_setup_names_a_stopped_map(tmp_path):
    said = []
    lines = ['world: b refused: ValueError: no floor', 'world: c made (1 files, 0 objects placed)']
    assert stage.make('romfs', game(tmp_path), say=said.append, steps=fakes([], lines)) == ['b']
    assert 'STOPPED MAP b: step world: ValueError: no floor' in said


def test_without_firered_s_data_it_says_so_before_reading_anything(tmp_path):
    ran = []
    with pytest.raises(SystemExit, match="world.json"):
        stage.make('romfs', game(tmp_path, data=False), steps=fakes(ran))
    assert ran == []


def test_no_memory_stops_the_run_and_is_no_zone_s_fault(tmp_path, monkeypatch):
    stage_dir = os.path.dirname(stage.__file__)
    monkeypatch.syspath_prepend(os.path.join(stage_dir, 'world'))
    import make_zone

    def no_memory(romfs, source, work):
        raise MemoryError()
    monkeypatch.setattr(make_zone, 'read_source', no_memory)
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'a.json').write_text(json.dumps(dict(origin=[0, 0], width=1, height=1, source=dict(pack='made/up'))))
    with pytest.raises(MemoryError):
        make_zone.make_world('romfs', str(tmp_path), str(tmp_path), log=lambda line: None)
    assert make_zone.goes_on.read_model(str(tmp_path), 'a') is None      # no record of it: the next run makes it
