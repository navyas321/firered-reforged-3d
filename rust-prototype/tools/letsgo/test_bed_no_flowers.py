"""bed-no-flowers: the floor under a water sheet never wears a walk-through card (flowers, tufts). Route 19's sea has little flower cards lying below its level; their flat,
up-facing triangles were counted as 'the flat ground Let's Go draws under the water', so the whole bed wore the flower picture (dark green plates with flower dots)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import scenery_kinds  # noqa: E402
import wet_rules  # noqa: E402


def test_a_walk_through_card_is_never_a_beds_picture():
    assert scenery_kinds.kind('flower01_com') == 'walk'
    assert not wet_rules.bed_wears('flower01_com')


def test_the_grounds_a_bed_wears_stay():
    for own in ('grass01_com_soil01_com', 'cliff01_com_grass01_com', 'sand01_com', 'soil01_com_soil', 'sevii_floor_sand', 'sevii_floor_rock'):
        assert wet_rules.bed_wears(own), own
