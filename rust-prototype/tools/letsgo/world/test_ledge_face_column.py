"""Two Island (18,12), BUG-5e1a7bc1's torn spot: FireRed draws a ledge's west face down one column; the shut cells took the nearest walk's
height, so the face stood high in two rows, low in the rest, and a stub of ledge showed."""
import added_cells
from test_added_cells import place, zone

ROWS = ['.##.', '.##.', '.##.', '.###']      # x1: the face column; x2: what is inside the rock; x3: the upper walk; the last row: its corner
FACE, CORNER = 112, 120


def test_a_ledge_s_west_face_and_all_behind_it_lie_on_the_upper_ground(monkeypatch):
    walks = {(x, z): h for z in range(4) for x, h in ((0, 0), (3, 50)) if ROWS[z][x] == '.'}
    monkeypatch.setattr(added_cells, '_walked_heights', lambda *a: dict(walks))
    fm = place(['    '] * 4, {}, metatiles={**{(1, z): FACE for z in range(3)}, (1, 3): CORNER})
    got = added_cells.table(fm, zone(ROWS))['heights']
    assert [row[1:3] for row in got] == [[50, 50]] * 4, got
