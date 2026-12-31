"""BUG-5e1a7c34, Tanoby Key: since the walls turn round the sand runs into shut cells at the turns, so no piece lay "on sand alone" and the
set's brown floor was laid over it. The walked cells are what is counted, and the sand at a turn stays the sand's."""
import json

import numpy
import unseen

import sinnoh_dress
from test_sinnoh_dress import MESHES, piece

ZONE = dict(zone='tanoby_key', kind='cave', width=4, height=3, origin=[0, 0], cells=['####', '#...', '#...'], floor_kinds={'c': 'cave', 's': 'sand'},
            floor=['    ', ' sss', ' ssc'])
SAND = [(1, 1), (2, 1), (3, 1), (1, 2), (2, 2)]
TURN = (0, 0)      # the shut cell the sand runs into


def _face(x, z):
    return [[x + 0.2, 0.0, z + 0.2], [x + 0.2, 0.0, z + 0.8], [x + 0.8, 0.0, z + 0.8]]


def _world(tmp_path, monkeypatch):
    faces = numpy.array([_face(*c) for c in SAND + [TURN]])
    (tmp_path / 'models').mkdir()
    (tmp_path / 'models' / 'tanoby_key.json').write_text(json.dumps(dict(pieces=[dict(model='pieces/s.glb', at=[0, 0, 0], turn=0,
                                                                                      scale=[1, 1, 1], dress='floor')])), encoding='utf-8')
    monkeypatch.setattr(unseen, 'parts', lambda path: [('m', faces)])
    monkeypatch.setattr(unseen, 'stood', lambda t, row: t)
    return str(tmp_path)


def test_the_sand_that_runs_into_a_turn_is_still_the_sand_s_own_piece(tmp_path, monkeypatch):
    assert sinnoh_dress.own_ground(_world(tmp_path, monkeypatch), 'tanoby_key', ZONE) == ('sand',)


def test_the_sand_at_a_turn_is_kept_and_the_set_lays_no_floor_on_it(tmp_path, monkeypatch):
    world = _world(tmp_path, monkeypatch)
    zone = dict(ZONE, own_ground=('sand',))
    cells = sinnoh_dress.apart_cells(zone)
    cells |= sinnoh_dress.run_in(world, 'tanoby_key', zone, cells)
    assert TURN in cells and set(SAND) <= cells
    assert TURN in sinnoh_dress.covered_cells(world, 'tanoby_key', cells)


def test_a_piece_shared_with_other_floor_runs_nothing_in(tmp_path, monkeypatch):
    world = _world(tmp_path, monkeypatch)
    assert sinnoh_dress.run_in(world, 'tanoby_key', ZONE, {(1, 1)}) == set()
