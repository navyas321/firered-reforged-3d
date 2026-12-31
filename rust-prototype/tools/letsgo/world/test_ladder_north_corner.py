"""A way up in a room's north corner stayed square: the walls beside its door stood upright, so no corner point there was read (the owner's
square cave corners; 28 of the 33 ways up stand so)."""
import pytest

import made_ground
from test_cave_round_turns import ROOM, _bends, _cave, _edges


@pytest.mark.parametrize('cell, box', [((2, 2), (1.5, 1.5, 2.5, 2.5)), ((4, 2), (4.5, 1.5, 5.5, 2.5))])
def test_the_corner_behind_a_way_up_in_a_north_corner_is_round(cell, box):
    floor = [''.join('L' if (x, z) == cell else 'g' for x in range(len(ROOM[0]))) for z in range(len(ROOM))]
    zone = _cave(ROOM, floor=floor, kinds={'L': 'ladder_up', 'g': 'ground'})
    zone['doors'] = [dict(id='d', cells=[list(cell)], dir=None)]
    edges = _edges(made_ground.faces(zone, {'r': 1.0}, lambda role: 'cave'), 1.0, box)
    assert len(edges) == 6 and max(_bends(edges)) <= 22.5 + 0.1, sorted(map(sorted, edges))
