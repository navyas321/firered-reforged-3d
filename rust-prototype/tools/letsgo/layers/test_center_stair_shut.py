"""BUG-5e1a7c7c, D-2319: ONE ISLAND's Center keeps its escalator as scenery; the upper floor is out, so its cell is shut."""
from added import make


def test_the_stair_up_from_a_center_is_shut():
    place = dict(id='one_island_center', warps=[dict(at=[9, 9], map='one_island'), dict(at=[1, 5], map='one_island_center_2f')])
    assert make.stair_shut(place) == [dict(cell=[1, 5], what=make.BEHIND)]
    assert make.stair_shut(dict(id='one_island_center_2f', warps=[dict(at=[1, 6], map='one_island_center')])) == []
