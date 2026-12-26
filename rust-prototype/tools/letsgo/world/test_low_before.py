import math

import make_zone as mz


def test_a_bush_just_south_of_a_ball_is_made_low_enough_to_see_over():
    # Berry Forest's own numbers: the floor at 0.31, the bush 0.67 tall on it, the ball on (12, 43).
    bush = dict(model='bush', at=[12.5, -0.1732, 44.5], turn=0, scale=[1.0, 1, 1], ours=True)
    bounds = lambda uri: (0.4832, 1.1568)
    floor = lambda x, z: 0.31
    [low] = mz.low_before([bush], {(12, 43)}, bounds, floor, 32)
    foot, top = (low['at'][1] + low['scale'][1] * y for y in bounds('bush'))
    assert abs(foot - 0.31) < 1e-3, 'it stands where it stood'
    assert abs(top - (0.31 + 0.5 * math.tan(math.radians(32)))) < 1e-3, top
    assert low['scale'][0] == 1.0 and low['scale'][2] == 1, 'as wide as it was: the cell stays shut to the eye'
    # nobody north of it, a low one, or one that stands north of the ball: as they were
    assert mz.low_before([bush], {(12, 44), (13, 43), (12, 45)}, bounds, floor, 32) == [bush]
    assert mz.low_before([bush], {(12, 43)}, lambda uri: (0.4832, 0.6), floor, 32) == [bush]
