"""A kind's runs are made at its own cells' size, and no run and no bar of no size is made. usage: python -m pytest test_counter_own_cells.py"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402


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
