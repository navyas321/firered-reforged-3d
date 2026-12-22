"""BUG-f9134e5a: a cave's way out has its gate drawn whole. What stands between the camera and RED gives way in the game (cutaway.rs, S-12); the importer cuts
nothing of it, at any height. A made gatehouse (two jambs, lintel, roof, back) over a way out."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as imp  # noqa: E402
import low_over_walked  # noqa: E402
import world_fit  # noqa: E402
from test_low_over_walked import write  # noqa: E402

GATE = 'cavegate01_02_com'


def test_a_caves_gate_is_left_whole(tmp_path):
    path = os.path.join(str(tmp_path), 't_0.glb')
    boxes = [(2.0, 2.3, 0.3, 2.3, 1.0, 4.0), (4.7, 5.0, 0.3, 2.3, 1.0, 4.0), (2.0, 5.0, 2.3, 2.6, 1.0, 4.0), (2.0, 5.0, 0.3, 2.3, 3.8, 4.0)]
    write(path, [(GATE, boxes)])
    made = sum(1 for _ in world_fit.glb_triangles(path))
    fm = dict(tiles=['XXXXXXXX'] + ['X......X'] * 4, map_type='MAP_TYPE_UNDERGROUND', behaviors=[0] * 40)
    assert not low_over_walked.apply(str(tmp_path), 't', fm, dict(scenes=[dict(path='letsgo/t_0.glb')]), log=lambda s: None)
    assert sum(1 for _ in world_fit.glb_triangles(path)) == made
    assert 'clear_floor' not in open(imp.__file__, encoding='utf-8').read() and not hasattr(low_over_walked, 'clear_floor')
