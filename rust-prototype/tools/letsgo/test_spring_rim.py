"""ember-spa-rim (BUG-380da43a): Ember Spa's hot spring had no rim. Made-up cave: a spring cell with wall north, west and south of it, walked floor east
(where FireRed's ladder steps in). Every side has a stone rim in FireRed's rim colour: a high one at a wall, a low step at the floor, closed down past
the made water's bed so no second sheet shows under it."""
import os
import tempfile

import stand_in

FM = dict(tiles=['XXX', 'X..', 'XXX'], behaviors=[8, 8, 8, 8, stand_in.MB_HOT_SPRINGS, 0, 8, 8, 8])
LOOKS = dict(wall_height=2.0, band_height=0.66)
BED = -0.62      # the made floor of the pool; the water's sheet lies at -0.12 and its bed 0.3 under that


def made():
    return stand_in.terraced_faces(FM, lambda x, z: BED if (round(x), round(z)) == (1, 1) else 0.0, dict(LOOKS), lambda x, z: FM['tiles'][z][x] == 'X')


def flat(q, axis):
    return max(p[axis] for p in q) - min(p[axis] for p in q) < 1e-9


def tops():
    return [q for q in made()['rim'] if flat(q, 1)]


def test_every_side_of_the_pool_has_a_rim_high_at_a_wall_and_a_low_step_at_the_floor():
    assert stand_in.SPRING_RIM_UP >= 0.2 and 0.05 < stand_in.SPRING_STEP_UP < stand_in.SPRING_RIM_UP
    at = {(round(sum(p[0] for p in q) / 4), round(sum(p[2] for p in q) / 4), round(q[0][1], 3)) for q in tops()}
    assert len(tops()) == 4 and sorted(y for _, _, y in at) == sorted([stand_in.SPRING_STEP_UP] + [stand_in.SPRING_RIM_UP] * 3), tops()
    step = [q for q in tops() if abs(q[0][1] - stand_in.SPRING_STEP_UP) < 1e-9][0]
    assert {round(p[0], 3) for p in step} == {1.5 - stand_in.SPRING_RIM_OUT, 1.5}, 'the step lies along the floor side, inside the pool'


def test_the_rim_is_closed_on_the_cells_edge_down_to_the_bed_so_nothing_shows_under_it():
    faces = [q for q in made()['rim'] if not flat(q, 1)]
    for axis, line in ((2, 0.5), (0, 0.5), (2, 1.5), (0, 1.5)):      # north, west, south, the floor side
        back = [q for q in faces if flat(q, axis) and abs(q[0][axis] - line) < 1e-9 and min(p[1] for p in q) <= BED + 1e-9]
        assert back, ('no face on the cell edge', axis, line)


def test_the_rims_picture_is_fireds_own_red_brown_stone():
    from PIL import Image
    path = stand_in.spring_rim_picture(os.path.join(tempfile.mkdtemp(), 'rim.png'))
    with Image.open(path) as im:
        w, h = im.size
        r, g, b = [sum(c) / (w * h) for c in zip(*im.convert('RGB').getdata())]
    assert w == h and r > g > 0 and r - b > 20, (w, h, r, g, b)
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8') as f:
        assert "pictures['rim'] = stand_in.spring_rim_picture(" in f.read()
