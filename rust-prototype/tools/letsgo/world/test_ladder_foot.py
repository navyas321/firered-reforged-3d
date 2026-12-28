"""BUG-5e1a7bee, Navel Rock: a wedge of rock stood before a ladder's foot. A way in a cave stands the rock beside it upright, but the rock
on its camera side (south of it, facing north) leans like the rock beside it: standing alone, its neighbour's lean ended in a triangle before
the ladder. All places made up."""
import made_ground

CELLS = ['#######', '##...##', '##...##', '#######']
ZONE = dict(zone='made', kind='cave', width=7, height=4, cells=CELLS, heights=[[0] * 7] * 4, floor=[' ' * 7] * 4,
            walls=['rrrrrrr', 'rr   rr', 'rr   rr', 'rrrrrrr'], doors=[dict(id='made:door:0', cells=[[4, 2]], dir=None)])


def test_the_rock_south_of_a_ladder_leans_like_the_rock_beside_it():
    sides = made_ground.sides(ZONE, {'r': 1})
    south = {s['start']: s['lean'] for s in sides if s['turn'] == 180 and s['line'] == 3.0}
    assert south and set(south.values()) == {made_ground.LEAN}, south
    beside = [s['lean'] for s in sides if s['turn'] == 270 and s['cell'] == (5, 2)]
    assert beside and set(beside) == {0}, beside      # the way's own flanks and back stand upright still
