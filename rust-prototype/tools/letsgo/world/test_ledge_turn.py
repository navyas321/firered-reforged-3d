"""D-2364 rule B (BUG-5e1a7c83): a ledge's corner is a ledge. A lone shut cell of a cave where two ledge runs meet (DOTTED HOLE 1F
(11,7), RUBY PATH 1F (24,7)) is the ledge's own turn: floor at its height, no block of rock on it."""
import made_ground


def zone(cells, heights):
    return dict(zone='made_cave', kind='cave', width=len(cells[0]), height=len(cells), cells=cells, heights=heights)


# (DOTTED HOLE 1F round (11,7): the terrace north-east of the corner, its west side jumped from above, its south side downward)
CELLS = ['..<..', '..<..', '..#vv', '.....']
HIGH = [[0, 0, 50, 50, 50]] * 3 + [[0] * 5]


def laid(z, x, y):
    half = made_ground.surface(z, {'r': 1.0})
    return {half[i, j] for i in (2 * x, 2 * x + 1) for j in (2 * y, 2 * y + 1)}


def test_the_corner_of_two_ledge_runs_is_floor_at_its_own_height():
    got = laid(zone(CELLS, HIGH), 2, 2)
    assert {h for h, _ in got} == {0.5} and 'lid' not in {role for _, role in got}, got


def test_a_shut_cell_that_is_no_ledge_s_turn_stays_rock():
    for cells in (['.....', '.....', '..#vv', '.....'], ['..<..', '..<..', '.##vv', '.....']):      # one run only; not lone
        assert 'lid' in {role for _, role in laid(zone(cells, HIGH), 2, 2)}, cells
