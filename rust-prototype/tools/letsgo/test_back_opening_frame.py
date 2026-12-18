"""BUG-2071c0c1 (Cerulean's burgled house: a wall with no hole where its back way in is): the doorway frame a back way in takes.
Let's Go's houses open to the south only. A back way in whose arrow points north (the building's wall faces north) must still get the kit's frame:
the frame of the opposite opening if the kit has one, else the frame of the side's own opening, set by its rear face (a frame is the same from
either side). A side no frame of the kit opens to gets none (Route 10's back opening: the kit has no sideways frame; it is not drawn)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as imp  # noqa: E402


def cand(opening, name='house'):
    return ({'name': name}, {'opening': opening, 'parts': [(1, 1)]})


def test_north_back_way_takes_a_south_opening_frame():
    got = imp.back_opening_door([cand('down')], 'up')
    assert got is not None and got[1]['opening'] == 'down'


def test_the_opposite_opening_is_preferred():
    got = imp.back_opening_door([cand('up', 'a'), cand('down', 'b')], 'up')
    assert got[0]['name'] == 'b'


def test_a_side_with_no_frame_of_its_own_gets_the_kits_frame_turned_to_face_the_wall():
    # Route 10's back opening: the arrow points west (left), the wall faces east; the kit's frames all open to the south
    r, d, k = imp.back_opening_frame([cand('down')], 'left')
    assert d['opening'] == 'down' and imp.quarter_turns('down', 'right') == k == 1
    r, d, k = imp.back_opening_frame([cand('down')], 'right')      # an east-pointing arrow: the wall faces west
    assert imp.quarter_turns('down', 'left') == k == 3
    assert imp.back_opening_frame([], 'up') is None


def test_a_south_wall_and_a_frame_that_already_fits_are_not_turned():
    assert imp.back_opening_frame([cand('down')], 'up')[2] == 0, 'a north arrow: the wall faces south, the frame opens south'
    assert imp.back_opening_frame([cand('up', 'a'), cand('right', 'b')], 'left')[2] == 0 and imp.back_opening_frame([cand('up', 'a'), cand('right', 'b')], 'left')[0]['name'] == 'b'
    assert [imp.quarter_turns(a, a) for a in ('down', 'up', 'left', 'right')] == [0, 0, 0, 0]


def test_a_turned_frame_has_its_opening_on_the_walls_plane_and_turns_back():
    import scene_ground as G
    import test_gate_join as T
    a = T.gate((0.0, 0.0))      # a wall on z = 0 from x 0 to 4 (its door face is the middle of it, (2, 0))
    before = G.world_tris(a)
    G.turn_glb(a, 1, (2.0, 0.0))      # one turn about the door face: the wall now lies on the plane x = 2, which the pivot is on
    wall = G.world_tris(a)[:2]
    assert all(abs(v[0] - 2.0) < 1e-4 for t in wall for v in t), wall
    assert sorted({round(v[2], 3) for t in wall for v in t}) == [-2.0, 2.0]
    G.turn_glb(a, 3, (2.0, 0.0))      # the three turns that remain: where it was
    for tb, ta in zip(before, G.world_tris(a)):
        assert all(abs(p - q) < 1e-4 for vb, va in zip(tb, ta) for p, q in zip(vb, va))
