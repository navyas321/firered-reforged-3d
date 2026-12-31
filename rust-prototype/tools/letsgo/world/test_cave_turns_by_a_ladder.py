"""BUG-5e1a7c83, second reader 12-31 13:19: ICEFALL 1F's corner by the ladder stayed square. The ladder down is a way (a door), and no
point beside a way was read; only a wall that borders the pit itself stays square."""
from test_cave_round_turns import BLOCK, _bends, _cave, _edges
import made_ground


def _by_a_ladder(cell):
    """The block with a ladder down on `cell`, a way as a place names it."""
    floor = [''.join('L' if (x, z) == cell else 'g' for x in range(len(BLOCK[0]))) for z in range(len(BLOCK))]
    zone = _cave(BLOCK, floor=floor, kinds={'L': 'ladder', 'g': 'ground'})
    zone['doors'] = [dict(id='d', cells=[list(cell)], dir=None)]
    return made_ground.faces(zone, {'r': 1.0}, lambda role: 'cave')


def test_a_turn_beside_a_ladder_it_does_not_border_is_round():
    """The pit is the north half of the ladder's cell; a floor's half lies between it and the block's north-east corner."""
    shapes = _by_a_ladder((2, 0))
    for y in (0.0, 1.0):
        edges = _edges(shapes, y, (2, 1, 3, 2))
        assert len(edges) == 4 and max(_bends(edges)) <= 22.5 + 0.1, (y, sorted(map(sorted, edges)))


def test_a_wall_that_borders_the_pit_stays_square():
    """The ladder south of the block's north-east corner cell's neighbour: the pit's half lies against the wall's foot."""
    shapes = _by_a_ladder((3, 1))
    edges = _edges(shapes, 0.0, (2, 1, 3, 2))
    assert max(_bends(edges)) > 80, sorted(map(sorted, edges))
