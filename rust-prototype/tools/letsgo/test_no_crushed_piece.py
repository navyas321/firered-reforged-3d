"""No counter and no piece turned across its cells is drawn under half its true length (the torn counters and the dark lumps of glass cases): the two rules on
made-up pieces, no game file needed. usage: python -m pytest test_no_crushed_piece.py"""
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402

U = rooms.UNIT


def box(w, d):
    return ((0.0, w * U), (0.0, U), (0.0, d * U))


def test_a_case_across_its_cells_is_turned_and_one_along_them_is_not():
    want = (0.92, 3.92)                       # a case facing east over four cells in a row
    assert rooms.stands_across(box(3.12, 1.08), 0, want)
    assert not rooms.stands_across(box(3.12, 1.08), 1, want)
    assert not rooms.stands_across(box(1.0, 1.0), 0, want), "a piece that fits is left as it stands"
    assert not rooms.stands_across(box(9.0, 9.0), 0, want), "turning helps nothing: another rule's piece"


def test_a_counter_squeezed_into_its_arms_is_laid_as_its_bar(tmp_path, monkeypatch):
    def cut(name, laid, entry, bare, dest, released, colour=None, must=False):
        (tmp_path / 'c_run.glb').write_bytes(b'x')
        entry['pieces']['counter']['run'] = {'path': 'letsgo/rooms/c_run.glb', 'size': [0.8, 0.65, 0.8]}
    monkeypatch.setattr(rooms, 'counter_bars', cut)
    (tmp_path / 'c.glb').write_bytes(b'x')
    laid = [{'kind': 'counter', 'size': [0.92, 5.92]}, {'kind': 'counter', 'size': [1.92, 0.92]}]
    entry = {'pieces': {'counter': {'path': 'letsgo/rooms/c.glb', 'size': [2.8, 0.65, 5.0], 'worst': 0.18, 'want': [0.92, 5.92], 'tops': {}, 'unbound': 0.18}}}
    rooms.bars_for_crushed_counters('R', laid, entry, {}, str(tmp_path), False, lambda *_: None)
    art = entry['pieces']['counter']
    assert art['path'] == 'letsgo/rooms/c_run.glb' and art['repeat'] and art['worst'] >= 0.5 and 'unbound' not in art and 'tops' not in art, art
    assert not (tmp_path / 'c.glb').exists()


def test_a_counter_in_one_piece_or_well_drawn_keeps_its_piece(tmp_path, monkeypatch):
    monkeypatch.setattr(rooms, 'counter_bars', lambda *a: (_ for _ in ()).throw(AssertionError('no bar is wanted')))
    for art in ({'path': 'c', 'worst': 0.68, 'whole': True}, {'path': 'c', 'worst': 0.18, 'whole': True}, {'path': 'c', 'worst': 0.9}):
        entry = {'pieces': {'counter': dict(art)}}
        rooms.bars_for_crushed_counters('R', [], entry, {}, str(tmp_path), False, lambda *_: None)
        assert entry['pieces']['counter'] == art


def test_a_piece_with_no_depth_is_no_bar(tmp_path):
    """The Celadon Department Store's counters were cut a bar of no size from a run piece scaled flat: such a bar is never laid."""
    import gf2glb
    import room_cover
    g = gf2glb.GLB()
    pos = [(-0.5, 0.0, 0.0), (0.5, 0.0, 0.0), (0.5, 0.7, 0.0), (-0.5, 0.7, 0.0)]       # a run of one cell with no far side
    prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True)), indices=g.acc([0, 1, 2, 0, 2, 3], 'SCALAR', comp=5125, target=34963))
    g.j['meshes'].append(dict(name='m', primitives=[prim]))
    g.j['nodes'].append(dict(name='m', mesh=0))
    g.j['scenes'][0]['nodes'] = [0]
    for k in ('textures', 'images'):
        if not g.j[k]:
            del g.j[k]
    g.save(str(tmp_path / 'flat.glb'))
    assert room_cover.straight_run(str(tmp_path / 'flat.glb'), str(tmp_path / 'run.glb')) is None


def test_a_kinds_runs_are_its_own_cells_and_never_one_of_no_size():
    assert rooms.runs_of((4.92, 0.92), [(0.92, 1.92), (3.0, 0.0), (4.92, 0.92)]) == [(4.92, 0.92), (0.92, 1.92)]
