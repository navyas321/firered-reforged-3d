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

    def add(world, data, say):
        ran.append(('added', os.path.basename(data)))

    def dress(second, world, say):
        ran.append(('dress', second))
        return []
    return read, lay, add, make, dress


def test_the_reader_then_the_layers_then_the_maker_and_no_work_folder_left(tmp_path):
    ran, said = [], []
    out = game(tmp_path)
    assert stage.make('romfs', out, say=said.append, steps=fakes(ran, ['world: a made (3 files, 0 objects placed)'])) == []
    assert ran == [('read', 'world'), ('lay', 'data'), ('added', 'data'), ('make', True), ('dress', None)] and not os.path.exists(os.path.join(out, 'world', '.work'))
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


def test_the_stage_makes_firered_s_added_places_and_then_their_second_dress(tmp_path, monkeypatch):
    """The two steps run for real on a made-up game: a chamber Let's Go lacks and an upper floor of a Center (which gets nothing)."""
    out = game(tmp_path)
    cells = [0x3400 if y == 0 or x == 0 else 0x3000 for y in range(5) for x in range(6)]
    place = dict(id='tanoby_ruins_monean_chamber', indoor=True, map_type='MAP_TYPE_UNDERGROUND', tiles=['a' * 6] * 5, cells=cells, behaviors=[0] * 30,
                 terrains=[0] * 30, encounter_types=[0] * 30, connections=[], npcs=[], signs=[], hidden_items=[], coords=[],
                 warps=[dict(at=[2, 4], map='made_town', to=[1, 1])])
    upstairs = dict(place, id='made_center_2f')
    # written by their names as game() does: test_game_data.py refuses a source that spells the made data's paths out, as a reader by hand would
    for name, made in (('world', dict(maps=[place, upstairs], respawns=[])), ('field', dict(bytes=[], labels={}, handlers=[]))):
        (tmp_path / 'data' / (name + '.json')).write_text(json.dumps(made))
    dressed = []
    monkeypatch.syspath_prepend(os.path.join(os.path.dirname(stage.__file__), 'world'))
    import sinnoh_dress
    monkeypatch.setattr(sinnoh_dress, 'make', lambda world, name, scene, log=print: dressed.append((name, sinnoh_dress.set_of(world, name)['set'])))

    def read(romfs, world, say):
        with open(os.path.join(world, 'index.json'), 'w') as f:
            json.dump(dict(format=1, zones=[], areas={}), f)

    steps = (read, lambda world, data: 'laid', stage.added, lambda romfs, world, work, log: None, stage.dress)
    assert stage.make('romfs', out, say=lambda line: None, steps=steps, second='made/up') == []
    world = os.path.join(out, 'world')
    assert sorted(os.listdir(os.path.join(world, 'zones'))) == ['tanoby_ruins_monean_chamber.json']
    assert dressed == [('tanoby_ruins_monean_chamber', 'ruin_room')]


def test_without_brilliant_diamond_s_files_the_second_dress_is_said_to_be_left_out(tmp_path):
    said = []
    assert stage.dress(None, str(tmp_path), said.append) == []
    assert 'Brilliant Diamond' in said[0]


def test_setup_s_screen_reads_one_plain_line_before_each_step(tmp_path):
    ran, said = [], []
    stage.make('romfs', game(tmp_path), say=lambda line: (said.append(line), ran.append(('said', line))), steps=fakes(ran))
    lines = [line for line in said if line in stage.SCREEN]
    assert lines == list(stage.SCREEN) and len(lines) == 5
    # each stands before its step
    order = [e[1] if e[0] == 'said' else e[0] for e in ran if e[0] != 'said' or e[1] in stage.SCREEN]
    assert order == [x for pair in zip(stage.SCREEN, ('read', 'lay', 'added', 'make', 'dress')) for x in pair]


def test_a_step_is_not_started_without_the_memory_it_needs(tmp_path, monkeypatch):
    """The stage reads what the PC can still give ahead of each step and each zone, and stops with a plain line rather than run the PC out."""
    left = [8 << 30, 8 << 30, 1 << 30]
    monkeypatch.setattr(stage.par, 'free_commit', lambda: left.pop(0) if len(left) > 1 else left[0])
    ran = []
    with pytest.raises(SystemExit) as stop:
        stage.make('romfs', game(tmp_path), say=lambda line: None, steps=fakes(ran))
    assert [step for step, _ in ran] == ['read', 'lay']
    # "ran out of memory" is what Setup's stop message looks for (installer/src/install.rs): without it a player is told the files are bad
    assert str(stop.value) == ('world: the PC ran out of memory to go on (about 1.0 GB can still be given, 3 GB is needed): '
                               'close other programs (a browser, a game) and run Setup again')


def test_the_maker_stops_between_two_zones_when_the_memory_runs_low(tmp_path, monkeypatch):
    left = [8 << 30]
    monkeypatch.setattr(stage.par, 'free_commit', lambda: left[0])
    said = []
    read, lay, add, make, dress = fakes([])

    def two_zones(romfs, world, work, log):
        log('world: a made (3 files, 0 objects placed)')
        left[0] = 1 << 30
        log('world: b made (3 files, 0 objects placed)')
        log('world: c made (3 files, 0 objects placed)')
    with pytest.raises(SystemExit):
        stage.make('romfs', game(tmp_path), say=said.append, steps=(read, lay, add, two_zones, dress))
    assert [line.split()[1] for line in said if ' made (' in line] == ['a', 'b']


def test_a_list_of_zones_makes_and_dresses_those_alone_and_reads_and_lays_all(tmp_path):
    """The places that differ from the line, made again: the world is read and laid whole, only the named zones are made and dressed."""
    ran = []
    read, lay, add, _, _ = fakes(ran)

    def make(romfs, world, work, log, only=None):
        ran.append(('make', only))

    def dress(second, world, say, only=None):
        ran.append(('dress', only))
        return []
    out = game(tmp_path)
    assert stage.make('romfs', out, say=lambda line: None, steps=(read, lay, add, make, dress), only=['town004', 'road001']) == []
    assert ran == [('read', 'world'), ('lay', 'data'), ('added', 'data'), ('make', ['town004', 'road001']), ('dress', ['town004', 'road001'])]


def test_the_command_line_takes_the_list_and_names_a_zone_it_does_not_know(tmp_path):
    assert stage.arguments(['romfs', 'out']) == ('romfs', 'out', None, None)
    assert stage.arguments(['romfs', 'out', 'bd', '--only', 'a,b']) == ('romfs', 'out', 'bd', ['a', 'b'])
    assert stage.arguments(['--only', 'a', 'romfs', 'out']) == ('romfs', 'out', None, ['a'])
    with pytest.raises(SystemExit):
        stage.arguments(['romfs'])
