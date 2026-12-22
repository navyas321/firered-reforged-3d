"""ember-spa-rim (BUG-380da43a): Ember Spa's hot spring had no rim. Made-up cave: a spring cell with wall north and west of it, a floor cell beside."""
import stand_in

FM = dict(tiles=['XXX', 'X..', 'XXX'], behaviors=[8, 8, 8, 8, stand_in.MB_HOT_SPRINGS, 0, 8, 8, 8])
LOOKS = dict(wall_height=2.0, band_height=0.66)


def tops():
    made = stand_in.terraced_faces(FM, lambda x, z: 0.0, dict(LOOKS), lambda x, z: FM['tiles'][z][x] == 'X')
    return [q for q in made['ledge'] if all(abs(p[1] - stand_in.SPRING_RIM_UP) < 1e-9 for p in q)]


def test_a_spring_has_a_rim_on_each_wall_side_and_the_floor_cell_none():
    assert len(tops()) == 3      # north, west and south of the spring cell (1, 1); the floor cell (2, 1) has walls and no rim


def test_the_rim_s_pieces_meet_at_the_corners():
    ends = [{tuple(round(v, 6) for v in q[1]), tuple(round(v, 6) for v in q[2])} for q in tops()]      # each piece's outer edge
    shared = [p for i, a in enumerate(ends) for b in ends[i + 1:] for p in a & b]
    assert len(shared) == 2, ends      # north with west, west with south
