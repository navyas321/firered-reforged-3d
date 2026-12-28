"""The made-up places of a wall joint build, and each has walls on feet of two heights (the rule's tests stand on them)."""
import joint_fixtures
import made_ground
import pytest


@pytest.mark.parametrize('name', sorted(joint_fixtures.ALL))
def test_a_joint_s_place_has_walls_on_two_feet(name):
    faces = made_ground.faces(joint_fixtures.ALL[name], joint_fixtures.TOPS)
    upright = [q for quads in faces.values() for q in quads if max(p[1] for p in q) - min(p[1] for p in q) > 0.5]
    feet = {round(min(p[1] for p in q), 2) for q in upright}
    assert upright and len(feet) > 1, feet
