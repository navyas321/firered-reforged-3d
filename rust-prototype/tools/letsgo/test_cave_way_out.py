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


def test_a_caves_way_out_is_its_own_lit_card_on_the_warp_and_no_gate_house(tmp_path, monkeypatch):
    """cave-own-mouth (BUG-02976d80): Route 2's gate house stood inside ten caves as the way out."""
    import import_letsgo_field as field
    made, placed = [], []

    def convert(tmp, texdir, dst, **kw):
        made.append(kw)
        open(dst, 'wb').write(b'card')

    def merge(items, dst):
        placed.extend(items)
        open(dst, 'wb').write(b'scene')
    monkeypatch.setattr(field.gf2glb, 'convert', convert)
    monkeypatch.setattr(field.glb_merge, 'merge', merge)
    tri = ((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (1.0, 1.0, 0.0))
    card = dict(key=(1, 0), centre=(3.0, 3.0), bbox=(2.5, 3.5, 3.0, 3.0), low=0.0, tris=[('bm_comlight01_01', tri)])
    rock = dict(key=(2, 0), centre=(1.0, 1.0), bbox=(0.0, 2.0, 0.0, 2.0), low=0.0, tris=[('cliff001_01', tri)])
    rec = dict(tmp='t', texdir='x', wparts=[dict(group=1, first=0), dict(group=2, first=0)])
    ways = [dict(warp=(4, 6), at=(4, 7), kind='cave')]
    got = field.cave_way_scene(str(tmp_path), 'made_up_cave', rec, [card, rock], ways, lambda x, z: 0.5, str(tmp_path), lambda *a: None)
    assert got['path'] == 'letsgo/made_up_cave_ways.glb' and not got.get('building') and not got.get('mouth')
    assert [at for _, ats in placed for at in ats] == [(4.0, 0.5, 6.0)], 'on the warp cell, on its floor'
    assert made[0]['skip_parts'] == {(2, 0)}, 'the light card alone'
    assert field.cave_way_scene(str(tmp_path), 'made_up_cave', rec, [rock], ways, lambda x, z: 0.5, str(tmp_path), lambda *a: None) is None
