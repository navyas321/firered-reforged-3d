"""The reading takes each room's furniture in worker processes, the results in the rooms' own order; and a room's stand points are asked of
the bodies under the point alone, with the answer all of them would give."""
import random

from world import furniture, read


def quad(x, z, w, d, y):
    """A flat face, in the model's units (cells * CELL)."""
    c = furniture.CELL
    a, b, e, f = (x * c, y * c, z * c), ((x + w) * c, y * c, z * c), ((x + w) * c, y * c, (z + d) * c), (x * c, y * c, (z + d) * c)
    return [(a, b, e), (a, e, f)]


def test_stands_on_tables_across_cell_lines_are_all_found():
    parts, seed = [], random.Random(3)
    for n in range(6):      # tables two and a half cells wide, across the cells' lines
        x, z = 0.3 + 3.1 * n, 0.7
        parts.append(('table%d' % n, quad(x, z, 2.5, 1.4, 0.8)))
        for k in range(3):
            parts.append(('cup%d_%d' % (n, k), quad(x + 0.15 + 0.8 * k + seed.random() * 0.02, z + 0.55, 0.3, 0.3, 0.83)))
    got = furniture.stand_points(parts, (0, 0))
    assert sorted(got) == ['table%d' % n for n in range(6)]
    assert all(len(points) == 3 for points in got.values()), got
    assert [p[1] for p in got['table0']] == [0.83, 0.83, 0.83]


def test_the_furniture_of_rooms_comes_back_in_their_order_from_workers(tmp_path):
    units = [(str(tmp_path), {'room': 'a/a'}, (0, 0), 4, 4, [], True), (str(tmp_path), {'pack': 'b'}, (0, 0), 4, 4, [], False)]
    assert read._side_by_side(units, n=2) == [([], []), ([], [])]
