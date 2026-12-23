"""Family R (design-repeat-faults-1222): the piece is chosen per RUN of cells by one function with one bound. Made-up rooms: for each class, runs of 1, 2, 3 and
6 cells and an own piece 1.4 cells wide; after the choice every run is covered, no scale leaves 0.5 to 1.5, a made piece is closed and stays on its cells."""
import itertools
import json
import os

import import_letsgo_rooms as rooms
import run_fit
import world_fit

RUNS = [(n, 1) for n in (1, 2, 3, 6)] + [(1, n) for n in (2, 3, 6)]
OWN = (1.4, 1.0)


def open_edges(tris):
    seen = {}
    for t in tris:
        p = [tuple(round(c, 3) for c in v) for v in t]
        for a, b in ((p[0], p[1]), (p[1], p[2]), (p[2], p[0])):
            seen[frozenset((a, b))] = seen.get(frozenset((a, b)), 0) + 1
    return [e for e, n in seen.items() if n < 2]


def test_the_own_piece_is_taken_only_inside_the_bound_and_closed():
    assert run_fit.choose('table', (2, 1), OWN, True) == ('own', 2 / 1.4, 1.0)
    assert run_fit.choose('table', (1, 1), OWN, True) == ('own', 1 / 1.4, 1.0)
    assert run_fit.choose('table', (3, 1), OWN, True) == ('made', 'table')        # 2.14 times: outside the bound
    assert run_fit.choose('table', (2, 1), OWN, False) == ('made', 'table')       # an open shell is never drawn
    assert run_fit.choose('table', (2, 1), None, True) == ('made', 'table')       # no piece of the room's own


def test_every_class_covers_every_run_inside_the_bound(tmp_path):
    for cls, run, closed in itertools.product(run_fit.MAKERS, RUNS, (True, False)):
        got = run_fit.choose(cls, run, OWN, closed)
        if got[0] == 'own':
            assert closed and all(0.5 <= s <= 1.5 for s in got[1:]), (cls, run, got)
            continue
        out = str(tmp_path / f'{cls}-{run[0]}x{run[1]}.glb')
        run_fit.make(out, cls, run)
        tris = [t for _, t in world_fit.glb_triangles(out)]
        xs = [v[0] for t in tris for v in t]
        zs = [v[2] for t in tris for v in t]
        ys = [v[1] for t in tris for v in t]
        for lo, hi, n in ((min(xs), max(xs), run[0]), (min(zs), max(zs), run[1])):
            assert -n / 2 - 0.05 <= lo and hi <= n / 2 + 0.05, (cls, run, 'stands past its cells', lo, hi)
            assert lo <= -(n - 1) / 2 - 0.1 and hi >= (n - 1) / 2 + 0.1, (cls, run, 'leaves a cell of its run bare', lo, hi)      # well past the middle of each end cell
        assert min(ys) >= -0.001 and not open_edges(tris), (cls, run, 'open or under the floor')
        if cls == 'flight':
            assert max(ys) - min(ys) <= run[1] + 1.25, (cls, run, 'a ladder', max(ys))      # the handrail stands a little over a cell above the top tread


def test_the_runs_a_piece_fits_keep_it_and_the_others_are_made_to_their_size(tmp_path):
    own = tmp_path / 'room_table.glb'
    rooms.table_piece(str(own), 1.0, 1.0)
    item = dict(path='letsgo/rooms/room_table.glb', size=[1.0, 0.45, 1.0], source='made-up:part')
    made = run_fit.over_runs(item, [(1, 1), (4, 1), (6, 1)], rooms.table_piece, str(tmp_path), 'room_table')
    assert made == [(4, 1), (6, 1)]
    got = {tuple(v['want']): v for v in item['fitted']}
    assert sorted(got) == [(1, 1), (4, 1), (6, 1)] and got[(1, 1)]['path'] == 'letsgo/rooms/room_table.glb'
    assert all((tmp_path / v['path'].rsplit('/', 1)[1]).exists() for v in item['fitted'])
    assert all(run_fit.fits((v['size'][0], v['size'][2]), v['want']) for v in item['fitted'])
    assert item['path'] == got[(1, 1)]['path'] and own.exists()


def test_a_piece_no_run_takes_is_not_drawn_at_all(tmp_path):
    own = tmp_path / 'room_thing.glb'
    rooms.table_piece(str(own), 1.0, 1.0)
    item = dict(path='letsgo/rooms/room_thing.glb', size=[6.0, 1.0, 1.0], source='made-up:part', tops=1)
    assert run_fit.over_runs(item, [(1, 1)], rooms.block_piece, str(tmp_path), 'room_thing') == [(1, 1)]
    assert not own.exists() and item['path'] == item['fitted'][0]['path'] and item['source'].startswith('made:') and 'tops' not in item


def test_a_cupboard_or_a_bookshelf_is_a_cabinet_not_a_plain_case(tmp_path):
    assert [rooms.made_how_for(k) for k in ('cabinet', 'cupboard', 'bookshelf', 'dresser', 'display case')] == ['cabinet'] * 5
    assert 'cabinet' in rooms.COLOURED and rooms.MAKERS['cabinet'] is rooms.cabinet_piece and run_fit.MAKERS['cabinet'] == 'cabinet_piece'
    out = str(tmp_path / 'cab.glb')
    size, ys = rooms.cabinet_piece(out, 2.0, 1.0)
    tris = [t for _, t in world_fit.glb_triangles(out)]
    assert size[0] >= 1.8 and max(v[1] for t in tris for v in t) >= 1.4 and not open_edges(tris)
    assert sum(1 for t in tris if all(v[2] > size[2] / 2 - 0.02 for v in t)) >= 4, 'doors on its front'


def test_a_way_down_is_a_flight_that_sinks_no_more_than_its_run(tmp_path):
    assert rooms.made_how_for('stairs down') == 'stairs_down' and rooms.MAKERS['stairs_down'] is rooms.stairs_down_piece and 'stairs_down' in rooms.COLOURED
    for w, d in ((1.0, 1.0), (1.0, 2.0)):
        out = str(tmp_path / f'down{int(d)}.glb')
        rooms.stairs_down_piece(out, w, d)
        tris = [t for _, t in world_fit.glb_triangles(out)]
        ys = [v[1] for t in tris for v in t]
        zs = [v[2] for t in tris for v in t]
        assert min(ys) < -0.5 and -d - 0.2 <= min(ys) and max(ys) <= 1.0 and not open_edges(tris)
        assert -d / 2 - 0.05 <= min(zs) and max(zs) <= d / 2 + 0.05


def test_a_way_down_has_whole_sides_and_solid_steps(tmp_path):
    """Thin slabs hung in the air read as a ladder: every step stands on the flight's bottom and each side is one panel from the bottom to over the steps."""
    out = str(tmp_path / 'down.glb')
    rooms.stairs_down_piece(out, 1.0, 2.0)
    tris = [t for _, t in world_fit.glb_triangles(out)]
    low = min(v[1] for t in tris for v in t)
    half = max(v[0] for t in tris for v in t)
    side = [t for t in tris if all(abs(v[0] - half) < 1e-3 for v in t)]
    assert min(v[1] for t in side for v in t) <= low + 1e-3 and max(v[2] for t in side for v in t) - min(v[2] for t in side for v in t) >= 1.9, 'a side panel the whole run'
    tops = {round(v[1], 3) for t in tris for v in t if all(abs(w[1] - v[1]) < 1e-4 for w in t) and abs(v[0]) < half - 0.05}
    assert len([y for y in tops if low + 0.01 < y < 0]) >= 3, 'steps'
    for t in tris:      # no floating slab: every upright face of a step reaches the flight's bottom
        if all(abs(v[0]) < half - 0.05 for v in t) and max(v[1] for v in t) - min(v[1] for v in t) > rooms.BEVEL + 1e-4:      # (a cut top edge is no face of its own)
            assert min(v[1] for v in t) <= low + 1e-3, t


def test_a_scene_rooms_part_is_taken_only_where_it_fits_and_every_other_piece_is_made(tmp_path):
    """The open-air scene room (the S.S. Anne's deck) took its own path: a part six cells long was shrunk onto one cell, and its own list of makers had no table."""
    from unittest import mock
    boxes = {'ship_table01': ([0, 0, 0], [1.0, 1, 1.0]), 'long_bench01': ([0, 0, 0], [6.0, 1, 1.0])}
    kinds = {'table': {'letsgo': ['table']}, 'bench': {'letsgo': ['bench']}, 'wardrobe': {'letsgo': []}}
    plan = [dict(kind=k, cells=[[i, 0]], size=[1.0, 1.0]) for i, k in enumerate(('table', 'bench', 'wardrobe'))]
    with mock.patch.object(rooms.scene_pieces, 'node_boxes', lambda p: boxes), mock.patch.object(rooms.scene_pieces, 'cut_part', lambda src, part, dst: dict(footprint=[1.0, 1.0])):
        out = rooms.deck_pieces('scene.glb', str(tmp_path), 'deck', plan, kinds, lambda line: None)
    got = {e['kind']: e['part'] for e in out}
    assert got == {'table': 'ship_table01', 'bench': 'made:block', 'wardrobe': 'made:block'}, got
    plan = [dict(kind='table', cells=[[0, 0]], size=[1.0, 1.0])]
    with mock.patch.object(rooms.scene_pieces, 'node_boxes', lambda p: {}):
        assert rooms.deck_pieces('scene.glb', str(tmp_path), 'deck', plan, kinds, lambda line: None)[0]['part'] == 'made:table'


def test_every_room_not_released_that_holds_a_run_of_furniture_is_named():
    kinds = {'table': {'class': 'piece'}, 'poster': {'class': 'wall'}, 'counter': {'class': 'piece'}}
    laid = lambda *names: [dict(kind=k, size=[1, 1]) for k in names]
    plans = {'A': laid('table'), 'B': laid('poster', 'counter'), 'C': laid('poster', 'table'), 'D': laid(), 'E': laid('table')}
    assert run_fit.changed_rooms(plans, kinds, ()) == ['A', 'C', 'E']
    assert run_fit.changed_rooms(plans, kinds, ('E',)) == ['A', 'C']


def test_the_rows_areas_are_the_rules_list():
    here = os.path.dirname(os.path.abspath(__file__))
    load = lambda *p: json.load(open(os.path.join(here, *p), encoding='utf-8'))
    want = run_fit.changed_rooms(load('..', '..', 'room-plans.json')['rooms'], load('..', '..', 'room-kinds.json')['kinds'], load('..', '..', 'room-plans-released.json')['rooms'])
    assert load('..', '..', '..', 'installer', 'recipes', 'letsgo_rooms', 'furniture-fits-its-run.json')['areas'] == want
