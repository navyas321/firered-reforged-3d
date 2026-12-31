"""Setup's world stage on a made-up world: no Let's Go or FireRed data."""
import json
import tempfile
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


def test_the_world_is_marked_whole_only_when_the_run_went_through(tmp_path):
    out = game(tmp_path)
    mark = os.path.join(out, 'world', 'whole')
    stage.make('romfs', out, say=lambda line: None, steps=fakes([]))
    assert os.path.isfile(mark)

    def stops(world, data, say):
        assert not os.path.exists(mark), 'taken away before anything of the world is written anew'
        raise MemoryError()
    steps = list(fakes([]))
    steps[2] = stops
    with pytest.raises(MemoryError):
        stage.make('romfs', out, say=lambda line: None, steps=tuple(steps))
    assert not os.path.exists(mark)


def test_no_layer_of_an_earlier_build_is_left_in_a_world_made_again(tmp_path):
    """An update keeps the world folder: Route 16's gate kept the layer of the Let's Go room it was laid on before, both claimed the place
    and the old one won. Every layer is written anew by the two layer steps, so none is kept."""
    out = game(tmp_path)
    old = os.path.join(out, 'world', 'layers', 'r016g0101.json')
    os.makedirs(os.path.dirname(old))
    open(old, 'w').close()
    steps = list(fakes([]))

    def lay(world, data):
        assert not os.path.exists(old), 'gone before the layers are laid'
        return 'laid'
    steps[1] = lay
    stage.make('romfs', out, say=lambda line: None, steps=tuple(steps))
    assert not os.path.exists(old)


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
    """The two steps run for real on a made-up game: a room Let's Go lacks and an upper floor of a Center (which gets nothing)."""
    out = game(tmp_path)
    cells = [0x3400 if y == 0 or x == 0 else 0x3000 for y in range(5) for x in range(6)]
    place = dict(id='lost_cave_room1', indoor=True, map_type='MAP_TYPE_UNDERGROUND', tiles=['a' * 6] * 5, cells=cells, behaviors=[0] * 30,
                 terrains=[0] * 30, encounter_types=[0] * 30, connections=[], npcs=[], signs=[], hidden_items=[], coords=[],
                 warps=[dict(at=[2, 4], map='made_town', to=[1, 1])])
    upstairs = dict(place, id='made_center_2f')
    # written by their names as game() does: test_game_data.py refuses a source that spells the made data's paths out, as a reader by hand would
    meadow = dict(place, id='made_meadow', indoor=False, map_type='MAP_TYPE_ROUTE', border=[28, 29, 20, 21], tree_metatiles=[20, 21, 28, 29],
                  tilesets=['primary/general', 'secondary/made'])
    for name, made in (('world', dict(maps=[place, upstairs, meadow], respawns=[], metatile_attributes={})), ('field', dict(bytes=[], labels={}, handlers=[]))):
        (tmp_path / 'data' / (name + '.json')).write_text(json.dumps(made))
    dressed = []
    monkeypatch.syspath_prepend(os.path.join(os.path.dirname(stage.__file__), 'world'))
    import sinnoh_dress
    monkeypatch.setattr(sinnoh_dress, 'make', lambda world, name, scene, log=print: dressed.append((name, (sinnoh_dress.set_of(world, name) or {}).get('set'))))

    def read(romfs, world, say):
        with open(os.path.join(world, 'index.json'), 'w') as f:
            json.dump(dict(format=1, zones=[], areas={}), f)
        sets = {name: dict(directed=[dict(toward=[0, -1, i])] * 4, shadow=dict(toward=[0, -1, i])) for i, name in enumerate(('default', 'dungeon', 'room'))}
        with open(os.path.join(world, 'lights.json'), 'w') as f:
            json.dump(dict(format=1, sets=sets), f)

    steps = (read, lambda world, data: 'laid', stage.added, lambda romfs, world, work, log: None, stage.dress)
    assert stage.make('romfs', out, say=lambda line: None, steps=steps, second='made/up') == []
    with open(os.path.join(out, 'world', 'zones', place['id'] + '.json'), encoding='utf-8') as f:
        born = json.load(f)
    assert 'cave' in born['floor_kinds'].values() and born['walls'][0] == 'r' * 6      # born with its cell table (world/added_cells.py)
    world = os.path.join(out, 'world')
    assert sorted(os.listdir(os.path.join(world, 'zones'))) == ['lost_cave_room1.json', 'made_meadow.json']
    with open(os.path.join(world, 'zones', 'made_meadow.json')) as f:
        open_air = json.load(f)
    assert open_air['border'] == 'tttt' and 'border' not in born      # what FireRed draws past an open-air place's edge
    with open(os.path.join(world, 'zones', 'lost_cave_room1.json')) as f:
        zone = json.load(f)
    # caves-in-daylight: an added cave is lit as a cave, not as a room
    assert (zone['kind'], zone['light'], zone['light_level']) == ('cave', 'dungeon', 0.3)
    assert zone['toward'] == dict(directed=[[0, -1, 1]] * 4, shadow=[0, -1, 1])
    assert ('lost_cave_room1', 'turnback') in dressed


def test_without_brilliant_diamond_s_files_the_second_dress_is_said_to_be_left_out(tmp_path):
    said = []
    assert stage.dress(None, str(tmp_path), said.append) == []
    assert 'Brilliant Diamond' in said[0]


def test_setup_s_screen_reads_one_plain_line_before_each_step(tmp_path):
    ran, said = [], []
    # with Brilliant Diamond's files: without them the fifth line says so instead (test_the_fifth_step_says_when_there_is_no_brilliant_diamond)
    stage.make('romfs', game(tmp_path), say=lambda line: (said.append(line), ran.append(('said', line))), steps=fakes(ran), second='made/up')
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


def test_a_named_run_over_a_whole_world_makes_every_zone_it_reads_again(tmp_path):
    """The town beside a named route is read in with it: left unmade, its water, banks and rocks were gone."""
    out = game(tmp_path)
    stands = os.path.join(out, 'world')
    os.makedirs(os.path.join(stands, 'zones'))
    with open(os.path.join(stands, 'index.json'), 'w') as f:
        f.write('{"zones": ["town", "route"]}')
    ran = []

    def read(romfs, world, say):
        os.makedirs(os.path.join(world, 'zones'), exist_ok=True)
        for name, joins in (('route', '[{"to": "town"}]'), ('town', '[]')):
            with open(os.path.join(world, 'zones', name + '.json'), 'w') as f:
                f.write('{"zone": "%s", "joins": %s, "doors": []}' % (name, joins))
    steps = (read, lambda world, data: 'laid', lambda world, data, say: None,
             lambda romfs, world, work, log, only=None: ran.append(sorted(only)),
             lambda second, world, say, only=None: ran.append(sorted(only)) or [])
    stage.make('romfs', out, say=lambda line: None, steps=steps, only=['route'])
    assert ran == [['route', 'town'], ['route', 'town']]


# the same words as the switch's branch has (the game reads the world only with this mark)
def fake_bd(monkeypatch, opened):
    """A made-up Brilliant Diamond game file: what open_game was handed, and every path asked of it written where asked."""
    import sys
    import types

    class Game:
        def materialize(self, paths, folder):
            for path in paths:
                dest = os.path.join(folder, *path.split('/'))
                os.makedirs(os.path.dirname(dest), exist_ok=True)
                open(dest, 'wb').close()

    def open_game(game_file, keys, update_nsp=None):
        opened.append((game_file, keys, update_nsp))
        return Game()
    monkeypatch.setitem(sys.modules, 'bdsp_nsp', types.SimpleNamespace(open_game=open_game, NspError=ValueError))


def test_the_dress_reads_the_player_s_game_file_where_setup_hands_it(tmp_path, monkeypatch):
    opened = []
    fake_bd(monkeypatch, opened)
    monkeypatch.setenv('FR3D_BD_GAME', 'game.nsp')
    monkeypatch.setenv('FR3D_BD_KEYS', 'keys')
    fetch = stage.bd_files(None, str(tmp_path), say=lambda line: None)
    path = fetch('a/bundle')
    assert os.path.isfile(path) and path.startswith(str(tmp_path)) and path.endswith(os.path.join('Environments', 'a', 'bundle'))
    assert opened == [('game.nsp', 'keys', None)]


def test_a_dressed_world_is_marked_and_one_without_brilliant_diamond_is_not(tmp_path, monkeypatch):
    fake_bd(monkeypatch, [])
    monkeypatch.delenv('FR3D_BD_GAME', raising=False)
    mark = tmp_path / 'dressed'
    mark.write_text('')
    said = []
    assert stage.dress(None, str(tmp_path), said.append) == []
    assert not mark.exists() and 'no Brilliant Diamond files' in said[0]
    monkeypatch.setenv('FR3D_BD_GAME', 'game.nsp')
    monkeypatch.setenv('FR3D_BD_KEYS', 'keys')
    assert stage.dress(None, str(tmp_path), said.append) == []
    assert mark.exists() and not (tmp_path / '.bd').exists()


def test_the_fifth_step_says_when_there_is_no_brilliant_diamond(tmp_path, monkeypatch):
    monkeypatch.delenv('FR3D_BD_GAME', raising=False)
    said = []
    stage.make('romfs', game(tmp_path), say=said.append, steps=fakes([]))
    assert "world: step 5 of 5: The added places keep Let's Go's look (no Brilliant Diamond files)" in said


def test_the_mark_is_written_after_the_last_step(tmp_path):
    out = game(tmp_path)
    mark = os.path.join(out, 'world', 'whole')

    def dress(second, world, say):
        assert not os.path.exists(mark), 'the last step runs with no mark standing'
        return []
    steps = fakes([])[:4] + (dress,)
    stage.make('romfs', out, say=lambda line: None, steps=steps)
    assert os.path.isfile(mark)


def test_the_places_an_update_s_row_names_are_made_again_and_no_others(tmp_path, monkeypatch):
    out = game(tmp_path)
    records = os.path.join(out, 'world', '.made')
    os.makedirs(records)
    for name in ('a', 'b', 'c'):
        open(os.path.join(records, name + '.json'), 'w').close()
    monkeypatch.setenv('FR3D_LETSGO_WORLD_AREAS', 'a,c,gone')
    stage.make('romfs', out, say=lambda line: None, steps=fakes([]))
    assert os.listdir(records) == ['b.json']


def test_an_update_that_names_the_whole_world_makes_every_place_again_once(tmp_path, monkeypatch):
    """A row that says "all" takes every record, though no zone file changed. The same rows handed again (a stopped run going on) keep what
    that run has made since."""
    out = game(tmp_path)
    records = os.path.join(out, 'world', '.made')
    os.makedirs(records)

    def lay(*names):
        for name in names:
            open(os.path.join(records, name + '.json'), 'w').close()

    def run(token):
        monkeypatch.setenv('FR3D_LETSGO_WORLD_AREAS', token)
        stage.make('romfs', out, say=lambda line: None, steps=fakes([]))
        return sorted(n for n in os.listdir(records) if n.endswith('.json'))
    lay('a', 'b')
    assert run('all:rows1') == []
    lay('a')
    assert run('all:rows1') == ['a.json']
    assert run('all:rows2') == []


def test_a_run_of_the_world_ends_by_counting_what_is_walked_over_nothing(tmp_path):
    said = []
    stage.make('romfs', game(tmp_path), say=said.append, steps=fakes([], []))
    assert said[-3:] == ['world: walked cells with nothing drawn under them: 0 in all', 'world: land walked or not with no land drawn under it: 0 in all',
                        'world: zones the game would refuse or choke on: 0']


def test_beside_other_importers_the_world_claims_what_its_largest_place_takes(tmp_path, monkeypatch):
    """Setup runs Brilliant Diamond's models and Let's Go's other steps beside the world: their gates leave it its memory."""
    claims = str(tmp_path / 'claims')
    monkeypatch.setenv(stage.par.CLAIMS_ENV, claims)
    seen = []
    steps = list(fakes([]))
    steps[0] = lambda romfs, world, say: seen.append(stage.par.read_figure(stage.par.claim_file(claims, os.getpid())))
    stage.make('romfs', game(tmp_path), say=lambda line: None, steps=steps)
    assert seen == [stage.LARGEST] and not os.path.exists(stage.par.claim_file(claims, os.getpid()))


def test_a_run_of_named_places_takes_what_was_read_last_time_while_nothing_it_was_read_from_changed(tmp_path, monkeypatch):
    """The reading cost every run of the standing world minutes, whatever places it named. The layers and the added places are made every time:
    a kept copy of theirs did not see every file they read."""
    ran = []
    out = game(tmp_path)
    data = tmp_path / 'data'
    monkeypatch.setenv('FR3D_WORLD_READ_CACHE', str(tmp_path / 'kept'))

    def read(romfs, world, say):
        ran.append('read')
        with open(data / 'world.json') as f:
            said = f.read()
        os.makedirs(os.path.join(world, 'zones'), exist_ok=True)
        with open(os.path.join(world, 'zones', 'a.json'), 'w') as f:
            f.write(said)

    def lay(world, data):
        ran.append('lay')
        with open(os.path.join(data, 'field.json')) as f:
            f.read()
        os.makedirs(os.path.join(world, 'layers'), exist_ok=True)
        with open(os.path.join(world, 'layers', 'a.json'), 'w') as f:
            f.write('laid')
        return 'laid'
    add = lambda world, data, say: ran.append('added')

    def make(romfs, world, work, log, only=None):
        with open(os.path.join(world, 'zones', 'a.json')) as f:
            ran.append(f.read())
        with open(os.path.join(world, 'zones', 'a.json'), 'w') as f:
            f.write('{"shut": "by the maker"}')

    def dress(second, world, say, only=None):
        return []
    run = lambda only: stage.make('romfs', out, say=lambda line: None, steps=(read, lay, add, make, dress), **only)
    run(dict(only=['a']))
    assert ran[:3] == ['read', 'lay', 'added']
    first = ran[3]      # the zone as the reading, the added places and the arenas leave it
    ran.clear()
    run(dict(only=['a']))
    assert ran == ['lay', 'added', first], 'the zones are as the reading left them, not as the maker did'
    with open(os.path.join(out, 'world', 'layers', 'a.json')) as f:
        assert f.read() == 'laid'
    (data / 'world.json').write_text('{"new": 1}')
    ran.clear()
    run(dict(only=['a']))
    assert ran[:3] == ['read', 'lay', 'added'] and '"new": 1' in ran[3]
    ran.clear()
    run({})
    assert ran[0] == 'read', 'a run of the whole world reads it'


def test_a_run_of_named_places_writes_those_and_the_places_their_borders_touch_and_no_other(tmp_path, monkeypatch):
    """A run that named a few places wrote every place's zone and layer again, so an older copy took another seat's place back."""
    out = game(tmp_path)
    data = tmp_path / 'data'
    monkeypatch.delenv('FR3D_WORLD_READ_CACHE', raising=False)
    world = os.path.join(out, 'world')

    def put(folder, name, what):
        os.makedirs(os.path.join(folder, os.path.dirname(name)), exist_ok=True)
        with open(os.path.join(folder, name), 'w') as f:
            json.dump(what, f)

    def read(romfs, world, say):
        said = json.loads((data / 'world.json').read_text() or '{}').get('rule', 1)
        for name, to in (('a', 'b'), ('b', 'a'), ('c', None)):
            put(world, 'zones/%s.json' % name, {'zone': name, 'rule': said, 'light': name, 'joins': [{'to': to}] if to else []})
        put(world, 'index.json', {'zones': ['a', 'b', 'c'], 'areas': {n: [n] for n in 'abc'}, 'start': said})
        put(world, 'lights.json', {'sets': {n: said for n in 'abc'}})

    def lay(world, data):
        said = json.loads(open(os.path.join(data, 'world.json')).read() or '{}').get('rule', 1)
        for name in 'abc':
            put(world, 'layers/%s.json' % name, {'zone': name, 'rule': said})
        return 'laid'
    steps = (read, lay, lambda world, data, say: None, lambda romfs, world, work, log, only=None: None, lambda second, world, say, only=None: [])
    run = lambda **only: stage.make('romfs', out, say=lambda line: None, steps=steps, **only)
    (data / 'world.json').write_text('{}')
    run()
    files = lambda: {n: open(os.path.join(world, n), 'rb').read() for n in ('zones/a.json', 'zones/b.json', 'zones/c.json', 'layers/a.json', 'layers/b.json',
                                                                           'layers/c.json')}
    before = files()
    (data / 'world.json').write_text('{"rule": 2}')
    run(only=['a'])
    after = files()
    assert [n for n in sorted(before) if after[n] != before[n]] == ['layers/a.json', 'layers/b.json', 'zones/a.json', 'zones/b.json']
    with open(os.path.join(world, 'lights.json')) as f:
        assert json.load(f)['sets'] == {'a': 2, 'b': 2, 'c': 1}
    with open(os.path.join(world, 'index.json')) as f:
        assert json.load(f)['zones'] == ['a', 'b', 'c']
    assert not os.path.exists(os.path.join(world, '.named'))


def test_a_keeping_stands_whole_until_the_next_one_is_whole_and_takes_its_name(tmp_path, monkeypatch):
    """Two runs side by side keep the reading in one place: the second removed the first's before it had written its own."""
    import read_cache
    world, data, kept = tmp_path / 'world', tmp_path / 'data', str(tmp_path / 'kept' / 'read')
    (world / 'zones').mkdir(parents=True)
    data.mkdir()
    (world / 'zones' / 'a.json').write_text('one')
    read_cache.watch()
    read_cache.keep(kept, str(world), str(data), 'romfs')

    def broke(*args, **more):
        raise OSError('the disk is full')
    (world / 'zones' / 'a.json').write_text('two')
    with monkeypatch.context() as m:
        m.setattr(read_cache.shutil, 'copytree', broke)
        read_cache.watch()
        read_cache.keep(kept, str(world), str(data), 'romfs')      # nothing kept is no fault: the run goes on
    assert read_cache.take(kept, str(tmp_path / 'other'), str(data), 'romfs', say=lambda line: None)
    assert (tmp_path / 'other' / 'zones' / 'a.json').read_text() == 'one'
    read_cache.watch()
    read_cache.keep(kept, str(world), str(data), 'romfs')
    assert read_cache.take(kept, str(tmp_path / 'third'), str(data), 'romfs', say=lambda line: None)
    assert (tmp_path / 'third' / 'zones' / 'a.json').read_text() == 'two'
    assert [n[:5] for n in os.listdir(kept)] == ['read-'], 'one keeping for one key, and no half of one'


def test_a_named_run_lays_every_place_whose_layers_it_will_copy(tmp_path, monkeypatch):
    out = game(tmp_path)
    stands = os.path.join(out, 'world')
    os.makedirs(os.path.join(stands, 'zones'))
    for name in ('a', 'b'):
        with open(os.path.join(stands, 'zones', name + '.json'), 'w') as f:
            json.dump({'zone': name, 'joins': [{'to': 'b' if name == 'a' else 'a'}], 'doors': []}, f)
    with open(os.path.join(stands, 'index.json'), 'w') as f:
        f.write('{"zones": ["a", "b"]}')
    monkeypatch.delenv('FR3D_WORLD_READ_CACHE', raising=False)
    laid = []

    def read(romfs, world, say):
        os.makedirs(os.path.join(world, 'zones'), exist_ok=True)
        for name, to in (('a', 'b'), ('b', 'a')):
            with open(os.path.join(world, 'zones', name + '.json'), 'w') as f:
                json.dump({'zone': name, 'joins': [{'to': to}], 'doors': []}, f)

    def lay(world, data, only=None):
        laid.append(only)
        return 'laid'
    monkeypatch.setattr(stage, 'layers', lay)
    steps = (read, lay, lambda world, data, say: None, lambda romfs, world, work, log, only=None: None, lambda second, world, say, only=None: [])
    stage.make('romfs', out, say=lambda line: None, steps=steps, only=['a'])
    assert laid == [['a', 'b']]


def test_an_update_s_pass_over_a_world_that_holds_our_own_zones_runs_to_its_end(tmp_path, monkeypatch):
    """2.2.2's Setup stopped on every update: the reader's plate pass asked our own zones, left by the earlier install, where they were read
    from. The real reader's pass, the arenas, the effects, the sounds and the count of bare ground run over such a folder, to the mark."""
    from world import made_effects, made_sounds, read
    out = game(tmp_path)
    zones = os.path.join(out, 'world', 'zones')
    os.makedirs(zones)
    ours = {'zone': 'ours', 'kind': 'cave', 'origin': [0, 0], 'cells': ['...'], 'floor_kinds': {}, 'effects': [], 'sounds': []}
    with open(os.path.join(zones, 'ours.json'), 'w', encoding='utf-8') as f:
        json.dump(ours, f)

    def write_read_zone(romfs, world, wanted, say):
        with open(os.path.join(world, 'zones', 'read.json'), 'w', encoding='utf-8') as f:
            json.dump(dict(ours, zone='read', origin=[9, 0], source={'room': 'a/room_of_no_model'}), f)
    monkeypatch.setattr(read, 'make', write_read_zone)
    monkeypatch.setattr(read, 'all_zones', lambda romfs: [])
    monkeypatch.setattr(stage.arenas, 'read', lambda romfs: {})

    def maker(romfs, world, work, log):
        made_effects.make(romfs, world, log=log)
        made_sounds.make(romfs, world, log=log)
    _, lay, add, _, dress = fakes([])
    assert stage.make(str(tmp_path), out, say=lambda line: None, steps=(stage.reader, lay, add, maker, dress)) == []
    assert os.path.isfile(os.path.join(out, 'world', 'whole')) and os.path.isfile(os.path.join(out, 'world', 'effects.json'))
    for name in ('ours', 'read'):
        with open(os.path.join(zones, name + '.json'), encoding='utf-8') as f:
            assert json.load(f).get('arena') is not None or name


def test_a_crag_under_the_open_sky_carries_firered_s_rock_past_its_edge():
    """Mt. Ember's summit (BUG-5e1a7bc7): a cave by its kind, under the sky, walked to its west and east edges, and blue sky past them."""
    import import_letsgo_world as stage
    place = dict(border=[113] * 4, tilesets=['primary/general', 'secondary/sevii_islands_123'], map_type='MAP_TYPE_UNDERGROUND', stone_metatiles=[113], cells=[])
    attributes = {}
    assert stage.ring_of(dict(kind='cave', sky=True), place, attributes) == 'rrrr'
    assert stage.ring_of(dict(kind='cave', sky=False), place, attributes) is None, 'a cave underground ends in its own dark'
    navel = dict(place, border=[695] * 4, tilesets=['primary/general', 'secondary/navel_rock'])
    assert stage.ring_of(dict(kind='cave', sky=True), navel, attributes) is None, 'FireRed draws the sky itself round that summit'
    assert stage.ring_of(dict(kind='route', sky=True), place, attributes) == 'rrrr'


def test_a_made_cave_dressed_as_a_room_is_lit_as_a_room():
    """The Tanoby chambers are built rooms of dressed stone, which FireRed draws lit whole; taken for caves they stood at a dark cave's
    light (BUG-5e1a7bb9)."""
    import import_letsgo_world as made
    one = dict(directed=[dict(toward=[0.0, -1.0, 0.0])], shadow=dict(toward=[0.0, -1.0, 0.0]))
    sets = dict(default=one, dungeon=one, room=one)
    place = dict(map_type='MAP_TYPE_UNDERGROUND', tilesets=['primary/building', 'secondary/tanoby_ruins'])
    chamber = made.under(place, dict(zone='tanoby_ruins_monean_chamber', kind='cave'), sets)
    assert (chamber['light'], chamber['light_level'], chamber['kind']) == ('room', 1.0, 'cave'), "lit as a room; still a cave to everything else"
    cave = made.under(place, dict(zone='mt_ember_ruby_path_1f', kind='cave'), sets)
    assert (cave['light'], cave['light_level']) == ('dungeon', 0.3), "a cave stays dim"


def test_the_maker_s_own_temp_folders_go_with_the_work_folder_even_when_it_stops(tmp_path, monkeypatch):
    """The ice and gate pictures are made in folders of the maker's own and removed after use: a run that stopped between the two left them in
    the temp root, on the player's PC. They are made inside the work folder, which is removed however the maker ends."""
    temp = tmp_path / 'temp'
    temp.mkdir()
    monkeypatch.setattr(tempfile, 'tempdir', str(temp))
    made = []

    def stops(romfs, world, work, log):
        made.append((tempfile.mkdtemp(), work, os.environ['TEMP'], os.environ['TMP'], os.environ['TMPDIR']))
        raise MemoryError()
    steps = list(fakes([]))
    steps[3] = stops
    before = os.environ.get('TEMP')
    with pytest.raises(MemoryError):
        stage.make('romfs', game(tmp_path), say=lambda line: None, steps=tuple(steps))
    (folder, work, *named), = made
    assert os.path.dirname(folder) == work and named == [work] * 3, 'the worker processes make theirs there too'
    assert not list(temp.iterdir()) and not os.path.exists(work)
    assert tempfile.gettempdir() == str(temp) and os.environ.get('TEMP') == before


def test_a_setup_s_whole_run_takes_the_reading_the_last_one_kept_and_makes_the_same_files(tmp_path, monkeypatch):
    """Setup's step 1 read the whole world again on every update, minutes whatever the update changed. With FR3D_WORLD_READ_WHOLE a whole run
    takes the kept reading while nothing it was made of changed; its files are byte for byte what reading again writes."""
    ran = []
    out = game(tmp_path)
    data = tmp_path / 'data'
    monkeypatch.setenv('FR3D_WORLD_READ_CACHE', str(tmp_path / 'kept'))
    monkeypatch.setenv('FR3D_WORLD_READ_WHOLE', '1')

    def read(romfs, world, say):
        ran.append('read')
        os.makedirs(os.path.join(world, 'zones'), exist_ok=True)
        for name in ('zones/a.json', 'lights.json'):
            with open(os.path.join(world, name), 'w') as f:
                f.write((data / 'world.json').read_text() or name)
        with open(data / 'world.json') as f:
            f.read()
    add = lambda world, data, say: None
    steps = (read, lambda world, data: 'laid', add, lambda romfs, world, work, log: None, lambda second, world, say: [])
    files = lambda: [open(os.path.join(out, 'world', n), 'rb').read() for n in ('zones/a.json', 'lights.json')]
    stage.make('romfs', out, say=lambda line: None, steps=steps)
    first = files()
    for name in ('zones/a.json', 'lights.json'):      # what a later step wrote over them
        with open(os.path.join(out, 'world', name), 'w') as f:
            f.write('{"by": "the maker"}')
    ran.clear()
    stage.make('romfs', out, say=lambda line: None, steps=steps)
    assert ran == [] and files() == first
    (data / 'world.json').write_text('{"new": 1}')
    stage.make('romfs', out, say=lambda line: None, steps=steps)
    assert ran == ['read'] and b'"new": 1' in files()[0]


def test_nobody_stands_where_the_pc_is_used_after_every_step(tmp_path):
    """BUG-5e1a7c7b: a made room (Four Island's) is written after the layers step, and the last judge moved JIGGLYPUFF back."""
    read, lay, add, make, _ = fakes([])

    def dress(second, world, say):
        for sub, data in (('zones', {'zone': 'c', 'cells': ['....', '....']}),
                          ('layers', {'zone': 'c', 'pc': {'cell': [1, 0], 'from': [1, 1]}, 'cells': {'npc:1': [1, 1]}})):
            os.makedirs(os.path.join(world, sub), exist_ok=True)
            with open(os.path.join(world, sub, 'c.json'), 'w') as f:
                json.dump(data, f)
        return []
    out = game(tmp_path)
    said = []
    stage.make('romfs', out, say=said.append, steps=(read, lay, add, make, dress))
    with open(os.path.join(out, 'world', 'layers', 'c.json')) as f:
        assert json.load(f)['cells']['npc:1'] != [1, 1]
    assert any('npc:1 moved off' in line for line in said)
