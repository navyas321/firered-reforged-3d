"""The doors, door kinds and boxes of the world table's models are made ONCE, by the whole run's parent, and handed to its part
processes (row field-door-candidates-computed-again-in-every-map-process: the 12-09 full import spent 2407 s over 58 part processes
reading every model of the table again for `candidates`).

A made table of made models (no game file is read): `load` and `aparts` are the made models' own; everything else is the importer's code.
usage: python -m pytest tools/letsgo/test_door_table_handed.py   (test 5 needs pytest)
"""
import os
import pickle
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_field as f  # noqa: E402

REAL_MODELS = f.Models


def quad(x0, x1, z0, z1, path, key):
    return dict(path=path, group=key[0], first=key[1], verts=[(x0, 0.0, z0), (x1, 0.0, z0), (x1, 0.0, z1), (x0, 0.0, z1)])


# model name -> (door quads, walls that say what a door of the model is)
MADE = {
    # Viridian's way: every door is called alike, the walls say Mart
    'town002_00': ([quad(2, 3, 4, 4.2, 'root/town002_00_doorway', (0, 1)), quad(8, 9, 4, 4.2, 'root/town002_00_doorway', (0, 2))],
                   [dict(key=(1, 1), kind='building', bbox=(0, 5, 0, 4.2), tris=[('bldg_shop_wall', None)]),
                    dict(key=(1, 2), kind='building', bbox=(6, 11, 0, 4.2), tris=[('wall', None)])]),
    'pc_house': ([quad(2, 3, 4, 4.2, 'root/doorway_01_pc', (0, 1))], [dict(key=(1, 1), kind='building', bbox=(0, 5, 0, 4.2), tris=[('wall', None)])]),
    'rock': ([], [dict(key=(1, 1), kind='rock', bbox=(0, 1, 0, 1), tris=[('rock', None)])]),
}


class MadeModels(REAL_MODELS):
    """The importer's own Models with the game's file replaced by the made models; counts what it reads."""

    def __init__(self, work):
        super().__init__('no romfs', work)
        self.loads, self.exports = [], []

    def load(self, rec):
        self.loads.append(rec['name'])
        rec.update(m=None, placed=None, wparts=list(MADE[rec['name']][0]))
        return b'model of ' + rec['name'].encode()

    def aparts(self, rec, trees=True):
        return MADE[rec['name']][1]

    def texdir(self, area):
        self.exports.append(area)
        return os.path.join(self.work, 'tex', area)


def row(model, map_, x):
    return dict(area='area01', model=model, root=[x, 0.5], map=map_, cave=False)


def made_table():
    return {'a': [row('town002_00', 'a', 1.0), row('pc_house', 'a', 2.0)], 'b': [row('town002_00', 'b', 3.0), row('rock', 'b', 4.0)]}


def with_made_table(fn):
    def run():
        saved = f.plan, f.Models
        f.plan = made_table
        try:
            return fn()
        finally:
            f.plan, f.Models = saved
    run.__name__ = fn.__name__
    return run


def key_of(r):
    return (r['area'], r['model'], (r['root'][0], r['root'][1], f.SCALE))


def candidates_of(models, kind):
    md = dict(area='area01', row=dict(model='mine', map='a'), fit=dict(unmatched_door_list=[]), rec=dict(doors=[]))
    got = f.candidates(models, [md], dict(kind=kind, at=(0.0, 0.0)), None, None, ())
    return [(c[0]['name'], c[0]['root'], c[1]) for c in got]


@with_made_table
def test_the_table_handed_over_is_what_get_then_lighten_leave_of_each_model():
    work = tempfile.mkdtemp()
    handed = pickle.loads(pickle.dumps(f.door_table(MadeModels(work)), protocol=4))
    assert set(handed) == {key_of(r) for rows in made_table().values() for r in rows}
    for key, h in handed.items():
        whole = MadeModels(work)
        rec = whole.get(*key)
        whole.lighten(rec)
        assert h['doors'] == rec['doors'], key
        assert h['boxes'] == rec.get('boxes'), key
    shop = handed[key_of(row('town002_00', 'a', 1.0))]['doors']
    assert [d['kind'] for d in shop] == ['shop', 'house'], 'the walls name the Mart, the other door stays a house'
    assert handed[key_of(row('pc_house', 'a', 2.0))]['doors'][0]['kind'] == 'pc'
    assert handed[key_of(row('rock', 'b', 4.0))] == dict(doors=[], boxes=None)


@with_made_table
def test_a_part_given_the_table_reads_no_model_and_finds_the_candidates_it_found_reading_them():
    work = tempfile.mkdtemp()
    handed = f.door_table(MadeModels(work))
    plain = MadeModels(work)
    want = {k: candidates_of(plain, k) for k in ('house', 'shop', 'pc')}
    assert plain.loads, 'a part with no table reads the models of the table'
    part = MadeModels(work)
    part.handed = handed
    assert {k: candidates_of(part, k) for k in ('house', 'shop', 'pc')} == want
    assert want['shop'] and want['pc'] and want['house'], 'the made table has a door of each kind'
    assert part.loads == [] and part.exports == [], 'no model read, no picture exported'


@with_made_table
def test_a_record_made_from_the_table_makes_its_file_and_pictures_when_a_drawn_building_asks():
    work = tempfile.mkdtemp()
    part = MadeModels(work)
    part.handed = f.door_table(MadeModels(work))
    rec = part.stand_in(*key_of(row('pc_house', 'a', 2.0)))
    assert part.stand_in(*key_of(row('pc_house', 'a', 2.0))) is rec is part.get(*key_of(row('pc_house', 'a', 2.0))), 'one record per model'
    assert part.loads == []
    tmp = rec['tmp']
    assert tmp == os.path.join(work, 'pc_house.gfbmdl') and open(tmp, 'rb').read() == b'model of pc_house'
    assert rec['texdir'] == os.path.join(work, 'tex', 'area01') and part.exports == ['area01']
    assert rec['wparts'] == MADE['pc_house'][0] and part.loads == ['pc_house'], 'the model was read once, for its file, as `get` reads it'


@with_made_table
def test_a_model_the_table_does_not_hold_stops_the_part_by_name():
    part = MadeModels(tempfile.mkdtemp())
    part.handed = {}
    try:
        part.stand_in('area01', 'pc_house', (2.0, 0.5, f.SCALE))
    except KeyError as e:
        assert 'pc_house' in str(e) and 'door table' in str(e)
    else:
        raise AssertionError('no error')


@with_made_table
def test_a_whole_run_makes_the_table_once_whatever_the_number_of_parts():
    import pytest
    mp = pytest.MonkeyPatch()
    try:
        work = tempfile.mkdtemp()
        out = tempfile.mkdtemp()
        calls, made, launched = [], [], []
        real_door_table = f.door_table

        def counted(models):
            calls.append(1)
            made.append(models)
            return real_door_table(models)

        f.Models = lambda romfs, work: MadeModels(work)
        mp.setattr(f, 'door_table', counted)
        mp.setenv('FR3D_LETSGO_RELEASED_DONE', '1')
        mp.delenv(f.DOOR_TABLE_ENV, raising=False)
        mp.setattr(f, 'MAPS', {'a': {}, 'b': {}, 'c': {}, 'd': {}, 'e': {}})
        mp.setattr(f, 'field_order', lambda wanted=None: (['a', 'b', 'c', 'd', 'e'], ['a', 'b', 'c', 'd', 'e']))
        mp.setattr(f, 'world', lambda: {m: dict(connections=[]) for m in 'abcde'})
        mp.setattr(f, 'fill_sources', lambda m, maps: set())
        mp.setattr(f, 'write_walls', lambda *a, **k: None)
        mp.setattr(f, 'water_pass', lambda *a, **k: None)   # the wet rules read the run's scenery.json, which this stand-in run does not make
        mp.setattr(f.mips, 'rehash_manifest', lambda *a, **k: [])
        mp.setattr(f.field_parts, 'partition', lambda order, v1, size=1: [[m] for m in order])
        mp.setattr(f.par, 'workers', lambda n: 4)
        # main() exports the door models' pictures first (door_panels.export_textures, from the game's files): this test is of the door table, with no romfs
        mp.setattr(f.door_panels, 'export_textures', lambda *args, **k: None)

        def run_parts(parts, neighbours, out_, work_, launch, **k):
            for j, part in enumerate(parts):
                launch(j, part, out_, work_, j)

        class Proc:
            def __init__(self, cmd, env=None, **k):
                launched.append(env)

        mp.setattr(f.field_parts, 'run_parts', run_parts)
        mp.setattr(subprocess, 'Popen', Proc)
        f.main('no romfs', out, work, log=lambda *a: None)
        assert len(launched) == 5, 'five parts started'
        assert len(calls) == 1 and len(made) == 1, 'the door table is made once'
        paths = {e[f.DOOR_TABLE_ENV] for e in launched}
        assert paths == {os.path.join(work, 'door-table.bin')}, 'every part is told the one file this run made'
        handed = f.door_table_file.read(paths.pop())
        assert handed == real_door_table(MadeModels(work)), 'and it holds the table'
    finally:
        mp.undo()
        os.environ.pop(f.DOOR_TABLE_ENV, None)


def generations_table():
    """Three maps of three generations (c: 0, a: 1, b: 2), each with a model that has a door."""
    return {'a': [row('pc_house', 'a', 1.0)], 'b': [row('town002_00', 'b', 2.0)], 'c': [row('pc_house', 'c', 3.0)]}


def test_the_file_gives_back_exactly_the_keys_asked_for_and_stops_on_one_it_does_not_hold():
    table = {('area01', 'x', (1.0, 0.5, 1.0)): dict(doors=[1], boxes=None), ('area01', 'y', (2.0, 0.5, 1.0)): dict(doors=[], boxes=[3.5]),
             ('area02', 'z', (3.0, 0.5, 1.0)): dict(doors=[2], boxes=[4])}
    path = os.path.join(tempfile.mkdtemp(), 'door-table.bin')
    f.door_table_file.write(path, table)
    assert f.door_table_file.read(path) == table
    two = [('area02', 'z', (3.0, 0.5, 1.0)), ('area01', 'x', (1.0, 0.5, 1.0))]
    assert f.door_table_file.read(path, two) == {k: table[k] for k in two}
    assert f.door_table_file.read(path, []) == {}
    try:
        f.door_table_file.read(path, [('area09', 'nope', (0.0, 0.0, 1.0))])
    except KeyError as e:
        assert 'nope' in str(e)
    else:
        raise AssertionError('no error')


def test_a_part_reads_the_doors_of_the_models_its_maps_may_take_a_stand_in_from_and_no_other():
    import pytest
    mp = pytest.MonkeyPatch()
    try:
        mp.setattr(f, 'plan', generations_table)
        mp.setattr(f, 'map_generation', lambda m: dict(a=1, b=2, c=0)[m])
        key = lambda m: key_of(generations_table()[m][0])
        assert f.stand_in_keys(['c']) == {key('c')}, 'generation 0 takes from generation 0 only (its own)'
        assert f.stand_in_keys(['a']) == {key('a'), key('c')}, 'a map of generation 1 takes from generation 0 and its own'
        assert f.stand_in_keys(['b']) == {key('a'), key('b'), key('c')}
        assert f.stand_in_keys(['a', 'c']) == {key('a'), key('c')}
        # candidates asks Models.stand_in for exactly the rows stand_in_rows names: a part given only those finds what a part given the whole table finds
        work = tempfile.mkdtemp()
        whole = f.door_table(MadeModels(work))
        for m, wanted in (('a', {'house', 'pc'}), ('b', {'house', 'pc', 'shop'}), ('c', {'house', 'pc'})):
            asked = []
            part = MadeModels(work)
            part.handed = {k: v for k, v in whole.items() if k in f.stand_in_keys([m])}
            real = part.stand_in
            part.stand_in = lambda *ck: (asked.append(ck), real(*ck))[1]
            full = MadeModels(work)
            full.handed = whole
            mine = generations_table()[m][0]
            md = dict(area='area01', row=dict(model=mine['model'], map=m), fit=dict(unmatched_door_list=[]), rec=dict(doors=[]))
            for kind in sorted(wanted):
                entry = dict(kind=kind, at=(0.0, 0.0))
                got = [(c[0]['name'], c[1]['kind']) for c in f.candidates(part, [md], entry, None, None, ())]
                assert got == [(c[0]['name'], c[1]['kind']) for c in f.candidates(full, [md], entry, None, None, ())], (m, kind)
            assert set(asked) <= f.stand_in_keys([m]), (m, 'candidates asked for a model the part was not given')
    finally:
        mp.undo()
