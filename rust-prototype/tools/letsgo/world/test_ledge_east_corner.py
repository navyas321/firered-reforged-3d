"""Four Island (37,27), BUG-5e1a7bc1's torn spot: where a ledge's south face turns up into its east face the corner took the lower walk
beside it (the ring fill), so the upper lawn's corner was cut out of it and the bank stepped down in pieces."""
import added_cells
from test_added_cells import place, zone

ROWS = ['..#.', '..#.', '###.', '....']      # x0-1: upper lawn; x2: the east face column; row 2: the south face and its corner at x2
EAST_FACE, SOUTH_FACE, CORNER = 114, 121, 122
TILES = {(2, 0): EAST_FACE, (2, 1): EAST_FACE, (0, 2): SOUTH_FACE, (1, 2): SOUTH_FACE, (2, 2): CORNER}


def made(monkeypatch, walks):
    monkeypatch.setattr(added_cells, '_walked_heights', lambda *a: dict(walks))
    return added_cells.table(place(['    '] * 4, {}, metatiles=TILES), zone(ROWS))['heights']


def walked(upper):
    return {(x, z): upper if z < 2 and x < 2 else 0 for z in range(4) for x in range(4) if ROWS[z][x] == '.'}


def test_the_corner_of_two_faces_is_the_upper_ground(monkeypatch):
    got = made(monkeypatch, walked(50))
    assert got[2][:3] == [50, 50, 50] and got[1][2] == 50, got


def test_a_corner_with_no_upper_ground_stays(monkeypatch):
    assert made(monkeypatch, walked(0))[2][:3] == [0, 0, 0]
