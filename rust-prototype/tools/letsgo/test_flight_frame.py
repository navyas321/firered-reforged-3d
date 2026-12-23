"""ROOMS row 11: a cut flight keeps its stairwell's side walls and loses the tall door frame at the run's end."""
import import_letsgo_rooms as R

MATERIALS = [{'name': 'stair01_t005r03'}, {'name': 'wall04_t005r03'}]


def tri(mat, *points):
    return (mat, (0, 1, 2), (list(points),), None)


def test_the_frame_goes_and_the_side_walls_and_steps_stay():
    step = tri(0, (-90, 0, -90), (90, 0, -90), (90, 120, 90))
    side = tri(1, (116, 0, -100), (116, 173, -100), (116, 0, 88))
    jamb = tri(1, (-120, 0, -100), (-100, 0, -100), (-100, 300, -100))
    foot = tri(1, (-120, 0, -100), (120, 0, -100), (120, 0, -88))
    lintel = tri(1, (-120, 300, -100), (120, 300, -100), (120, 300, -88))
    assert R.without_door_frame([step, side, jamb, foot, lintel], MATERIALS, 2, 0.0) == [step, side]


def test_a_flight_with_no_frame_or_a_high_wall_along_it_is_as_it_was():
    low = [tri(1, (116, 0, -100), (116, 173, -100), (116, 0, 88))]
    assert R.without_door_frame(low, MATERIALS, 2, 0.0) == low
    long_wall = [tri(1, (116, 0, -100), (116, 300, -100), (116, 300, 88))]
    assert R.without_door_frame(long_wall, MATERIALS, 2, 0.0) == long_wall
