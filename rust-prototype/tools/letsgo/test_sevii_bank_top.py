"""BUG-0493bfb0 (Two Island's canal, 12-21): the made Sevii islands (stand_in.py) draw their land in materials named sevii_floor_grass / _sand / _rock
and sevii_top, which scenery_kinds does not know as ground, so `wet_rules.GroundAt` saw no ground at the land's edge and the bank's top fell back to the
grid sampled 0.05 inside the edge, which leans toward the water by a tenth (-0.11 under a grass edge drawn at 0.0): a slot between the drawn grass and the top of
its bank, and the picture's thin planks. GroundAt reads the stand-in's own floors as ground.
usage: python -m pytest test_sevii_bank_top.py
"""
import os
import sys
import tempfile

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import harbour_rules as hr  # noqa: E402
import wet_rules  # noqa: E402


def flat(material, y=0.0):
    p = os.path.join(tempfile.mkdtemp(), 'ground.glb')
    hr.write_walk(p, [((0, 0), material)], {}, [], [[y] * 8], 1)
    return p


@pytest.mark.parametrize('name', ['sevii_floor_grass', 'sevii_floor_sand', 'sevii_floor_rock', 'sevii_top'])
def test_the_made_islands_floors_are_ground_where_the_bank_reads_the_land_edge(name):
    g = wet_rules.GroundAt([flat(name)])
    assert g.at(0.0, 0.0), name


def test_a_stand_in_cliff_is_still_no_ground_and_a_plain_ground_still_is():
    assert wet_rules.GroundAt([flat('sevii_cliff_1')]).at(0.0, 0.0) == []
    assert wet_rules.GroundAt([flat('soil05_com')]).at(0.0, 0.0)


if __name__ == '__main__':
    sys.exit(pytest.main([__file__, '-q', '-p', 'no:cacheprovider']))
