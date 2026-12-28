"""Two Island (18,12), BUG-5e1a7bc1 seen wrong again: the cell table stood the column behind FireRed's ledge face on the upper ground,
but the rock's own field takes each face cell from its neighbours, so where only the lower walk lay beside it the wall dropped to the
lawn: a south face, a strip of lawn, and the wall again one cell east."""
import added_cells
import made_ground
from test_added_cells import place, zone

FACE = 112
ROWS = ['##.h', '##..']      # x1: the face column; x2: the upper walk's place, a house (shut, not rock) in its first row


def test_the_column_behind_a_ledge_face_stands_on_the_upper_ground_in_the_rock_s_field(monkeypatch):
    rows = ['.#h.', '.#h.', '.#..']
    walks = {(x, z): (0 if x == 0 else 50) for z, row in enumerate(rows) for x, c in enumerate(row) if c == '.'}
    monkeypatch.setattr(added_cells, '_walked_heights', lambda *a: dict(walks))
    fm = place(['    '] * 3, {}, metatiles={(1, z): FACE for z in range(3)})
    shut = [r.replace('h', '#') for r in rows]
    table = added_cells.table(fm, zone(shut))
    walls = [''.join('r' if c == '#' and x == 1 else 'h' if c == 'h' else ' ' for x, c in enumerate(r)) for r in rows]
    z = dict(zone(shut), **table, walls=walls)
    _, faced = made_ground.rock_field(z)
    assert [round(faced[1, y][0], 2) for y in range(3)] == [0.5] * 3, faced
