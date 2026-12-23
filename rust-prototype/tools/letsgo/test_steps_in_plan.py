"""BUG-16feee5f: the Trainer Tower's upper steps lay buried in the made rock: the flight is of block01, which counts as ground, so it was no part of the
building's plan and the rock was not cut away under it."""
import world_fit


def test_a_buildings_steps_stand_in_its_plan():
    tread = [(0.0, 1.0, 6.0), (1.0, 1.0, 6.0), (0.0, 1.0, 6.5)]
    apron = [(3.0, 0.0, 6.0), (4.0, 0.0, 6.0), (3.0, 0.0, 6.5)]
    plan = world_fit.building_plan([('tread', 'block01_area08', tread), ('apron', 'block01_area08', apron)])
    over = lambda x0, x1: [k for k in plan if x0 <= k[0] / world_fit.SUB - 0.5 <= x1]
    assert over(0.0, 0.9), 'the tread stands in the plan'
    assert not over(3.0, 3.9), 'flat paving on the ground does not: the rock beside it stays'
