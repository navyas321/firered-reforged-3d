"""Step 5 beside step 4 writes the files step 5 alone writes, on made-up Brilliant Diamond rooms: no game files."""
import json
import subprocess
import sys
import os

from PIL import Image

import dress_beside
import import_letsgo_world
import make_zone
from test_make_zone import folder, made_up
from test_sinnoh_dress import MESHES, piece


def open_made(second, world, say):
    import sinnoh_dress
    pieces = [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)]
    picture = Image.new('RGBA', (8, 8), (90, 80, 70, 255))

    def one(name):
        sinnoh_dress.make(world, name, lambda bundle: (pieces, MESHES.__getitem__, lambda p: picture), say)
        return True
    return one


def rooms(top):
    for part in ('zones', 'layers', 'models'):
        (top / part).mkdir(parents=True)
    cells = ['######', '#....#', '#....#', '######']
    for name in ('a', 'b', 'c'):
        (top / 'zones' / (name + '.json')).write_text(json.dumps(dict(zone=name, origin=[0, 0], width=6, height=4, cells=cells)))
        (top / 'layers' / (name + '.json')).write_text(json.dumps(dict(dress2=dict(set='ruin_room', grade='A'))))
        (top / 'models' / (name + '.json')).write_text(json.dumps(dict(pieces=[], tops=[])))


def files(top):
    return {os.path.relpath(os.path.join(base, n), top): open(os.path.join(base, n), 'rb').read() for base, _, names in os.walk(top) for n in names}


def test_places_dressed_beside_are_the_files_of_places_dressed_after(tmp_path):
    for top in ('after', 'beside'):
        rooms(tmp_path / top)
    said = []
    one = open_made(None, str(tmp_path / 'after'), said.append)
    assert all([one(name) for name in ('a', 'b', 'c')])
    beside = dress_beside.Beside(None, str(tmp_path / 'beside'), {'a', 'b', 'c'}, open_made)
    for name in ('c', 'a', 'c', 'not_added', 'b'):      # as the maker finishes them
        beside.place(name)
    beside.wait()
    assert beside.done == {'a', 'b', 'c'} and not beside.refused and sorted(beside.said) == sorted(said)
    assert files(tmp_path / 'after') == files(tmp_path / 'beside') and 'a.glb' in os.listdir(tmp_path / 'beside' / 'models')


def test_a_place_the_side_process_fell_over_on_is_left_to_step_5(tmp_path):
    rooms(tmp_path)
    (tmp_path / 'zones' / 'b.json').write_text('not json')
    beside = dress_beside.Beside(None, str(tmp_path), {'a', 'b'}, open_made)
    beside.place('a')
    beside.place('b')
    beside.wait()
    assert beside.done == {'a'}


def test_the_maker_hands_over_each_place_as_it_is_made(tmp_path, monkeypatch):
    model, settings, boxes = made_up()
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, settings, folder(tmp_path / 'tex', brick=(1, 2, 3, 255))))
    (tmp_path / 'zones').mkdir()
    for name, box in boxes.items():
        (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(dict(origin=list(box[:2]), width=box[2], height=box[3], source=dict(pack='made/up'))))
    got = []
    assert make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=lambda line: None, made=got.append) == ['A', 'B'] == got


def test_the_dress_of_one_place_is_the_step_s_own(tmp_path):
    """`dresser` is what step 5 calls for each place: a zone of Let's Go's own is passed over, a place that fails is told."""
    rooms(tmp_path)
    (tmp_path / 'zones' / 'a.json').write_text(json.dumps(dict(source=dict(pack='made/up'))))
    (tmp_path / 'zones' / 'b.json').write_text('not json')
    said = []
    one = import_letsgo_world.dresser(lambda bundle: 1 / 0, str(tmp_path), said.append)
    assert one('a') and not one('b') and said[0].startswith('STOPPED MAP b: step world dress')


def test_the_places_let_s_go_lacks_are_no_one_process_s_work():
    zones = dict(a=dict(area='x'), b={}, c={}, d=dict(area='x'), e=dict(area='y'), f=dict(area='y'))
    sources = {'{"pack": "x/x"}': {'a': 1}, None: {'b': 2, 'c': 3, 'd': 4, 'e': 5, 'f': 6}}
    units = sorted(sorted((str(key), sorted(boxes)) for key, boxes in unit) for unit in make_zone.by_area(sources, zones))
    assert units == sorted([[('None', ['d']), ('{"pack": "x/x"}', ['a'])], [('None', ['b'])], [('None', ['c'])], [('None', ['e', 'f'])]])


def test_added_places_made_apart_are_the_files_of_added_places_made_by_one(tmp_path, monkeypatch):
    model, settings, _ = made_up()
    tex = folder(tmp_path / 'tex', brick=(90, 60, 30, 255))
    monkeypatch.setattr(make_zone, 'read_placed', lambda romfs, work: (lambda name: (model, settings) if name == 'sign' else None, tex))
    spot = lambda name, n: dict(id='%s:object:%d' % (name, n), kind='object', cell=[1, 1], at=[n, 0, 1], model='sign', turn=90 * n, scale=[2, 2, 2])
    for top in ('one', 'apart'):
        (tmp_path / top / 'zones').mkdir(parents=True)
        for name in ('A', 'B'):
            (tmp_path / top / 'zones' / (name + '.json')).write_text(json.dumps(dict(origin=[0, 0], width=4, height=4, spots=[spot(name, 0), spot(name, 1)])))
    zones = make_zone.zones_of(str(tmp_path / 'one'))
    for top, shared in (('one', True), ('apart', False)):
        world = str(tmp_path / top)
        held = {name: make_zone.record_of(zone, make_zone.asked_of(world, name)) for name, zone in zones.items()}
        asked = {name: make_zone.asked_of(world, name) for name in zones}
        makers = [make_zone.Maker('no romfs', world, str(tmp_path / (top + '-work')), asked, held, None, make_zone.zones_of(world)) for _ in range(1 if shared else 2)]
        for i, name in enumerate(('A', 'B') if shared else ('B', 'A')):      # apart: in the other order too
            assert makers[0 if shared else i].source(None, {name: (0, 0, 4, 4)}, lambda line: None, lambda: None) == [name]
    assert files(tmp_path / 'one') == files(tmp_path / 'apart') and os.listdir(tmp_path / 'one' / 'pieces')


def test_the_real_opener_starts_in_a_spawned_worker_of_an_isolated_python(tmp_path):
    """As Setup starts the stage (python -I, a script of the tools' folder): the worker spawns, takes the step's own opener and arguments, and
    runs to its end (the moves step's workers could not start: BUG-5e1a7bff)."""
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 'a.json').write_text(json.dumps(dict(source=dict(pack='made/up'))))      # Let's Go's own: nothing to open
    here = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    script = tmp_path / 'stage.py'
    script.write_text('import sys\n'
                      'sys.path.insert(0, sys.argv[1])\n'
                      'import dress_beside, import_letsgo_world\n'
                      "if __name__ == '__main__':\n"
                      "    beside = dress_beside.Beside(('game', 'keys'), sys.argv[2], {'a'}, import_letsgo_world.open_dresser)\n"
                      "    beside.place('a')\n"
                      '    beside.wait()\n'
                      "    print('done', sorted(beside.done), beside.refused)\n")
    got = subprocess.run([sys.executable, '-I', str(script), here, str(tmp_path)], capture_output=True, text=True, timeout=120)
    assert got.returncode == 0 and "done ['a'] []" in got.stdout, (got.returncode, got.stdout[-500:], got.stderr[-1500:])
