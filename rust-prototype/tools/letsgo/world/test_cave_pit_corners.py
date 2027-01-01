"""BUG-5e1a7c83: the walls beside a way down ended in two sharp points (NAVEL ROCK BASE PATH B2F). The pit is cut into the floor under
the wall's foot: the walls round it are those of a place with no ladder."""
import pytest

from test_cave_round_turns import BLOCK, ROOM, _cave
import made_ground


def _faces(cells, ladder=None):
    floor = [''.join('L' if (x, z) == ladder else 'g' for x in range(len(cells[0]))) for z in range(len(cells))]
    zone = _cave(cells, floor=floor, kinds={'L': 'ladder', 'g': 'ground'})
    if ladder:
        zone['doors'] = [dict(id='d', cells=[list(ladder)], dir=None)]
    return made_ground.faces(zone, {'r': 1.0}, lambda role: 'cave')


def _walls(shapes):
    return sorted(tuple(tuple(tuple(round(c, 3) for c in p) for p in line) for line in side) for side in shapes['course_cave'])


CORNERS = [(ROOM, (2, 2)), (ROOM, (4, 2)), (ROOM, (2, 4)), (ROOM, (4, 4)), (BLOCK, (3, 1)), (BLOCK, (0, 1)), (BLOCK, (1, 3)), (BLOCK, (1, 0))]


@pytest.mark.parametrize('cells, cell', CORNERS)
def test_no_wall_beside_a_way_down_turns_otherwise_than_the_family_s(cells, cell):
    assert _walls(_faces(cells, cell)) == _walls(_faces(cells))


@pytest.mark.parametrize('cells, cell', CORNERS)
def test_the_pit_lies_a_cell_under_the_floor_and_nothing_is_laid_over_it(cells, cell):
    shapes = _faces(cells, cell)
    x, z = cell
    pit = [p for piece in shapes['pit'] for p in piece]
    assert min(p[1] for p in pit) == -1.0 and max(p[1] for p in pit) == 0.0
    assert all(x <= p[0] <= x + 1 and z <= p[2] <= z + 0.5 for p in pit)
    assert sum(1 for piece in shapes['pit'] if len({p[1] for p in piece}) > 1) == 4      # its four faces
    over = [(role, piece) for role, pieces in shapes.items() if role not in ('pit', 'course_cave') for piece in pieces
            if all(p[1] == 0.0 for p in piece) and x < sum(p[0] for p in piece) / 4 < x + 1 and z < sum(p[2] for p in piece) / 4 < z + 0.5]
    assert not over, over
