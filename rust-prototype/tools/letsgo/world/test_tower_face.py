"""The Trainer Tower's own wall under its roof (FireRed draws it in the roof map's rows 11 to 15: a blue wall with dark banding, two windows,
and at each corner a slant face of glass with green stripes). The maker's plain face goes down there (made_rooms.walls, `sky`); this is what
FireRed draws on it."""
import made_gates
import made_tiled
import make_zone


def layout():
    """The roof's 18 by 16 cells: floor, and FireRed's row of tiles over the wall that goes down (row 11)."""
    tiles = [[0x313] * 18 for _ in range(16)]
    tiles[11][1:17] = [0x321, 0x322] + [0x328] * 12 + [0x325, 0x326]
    return tiles


def rows():
    return make_zone.furniture_rows(dict(zone='trainer_tower_roof', tiled_rows=made_tiled.of_tiles(layout(), 'trainer_tower')['rows']))


def face():
    [row] = [r for r in rows() if r.get('rule') == 'tower_face']
    return row, made_gates.parts('tower_face', 1)


def test_the_roof_carries_fire_red_s_tower_wall_under_its_south_edge():
    row, parts = face()
    assert row['cells'] == [1, 10, 16, 1], 'FireRed s columns 1 to 16; its face on the floor s south edge, row 11'
    assert row['on'] == 'face', 'it takes no floor and shuts no cell: the parapet of its row stays'
    xs = [v for _, b in parts for v in b[:2]]
    ys = [v for _, b in parts for v in b[2:4]]
    zs = [v for _, b in parts for v in b[4:]]
    assert min(xs) == -8.0 and max(xs) == 8.0 and min(ys) == -6.0 and max(ys) == 0.0, 'the whole width, down as far as the wall goes'
    assert min(zs) >= 0.5 and max(zs) <= 0.55, 'on the face, nothing over the roof'
    assert 'tower_face' in make_zone.FLAT, 'no walker meets it'
    assert not make_zone.furniture_cells(dict(zone='trainer_tower_roof', tiled_rows=rows(), cells=['#' * 18] * 16))


def test_the_wall_is_blue_with_two_windows_where_he_draws_them():
    _, parts = face()
    r, g, b = made_gates.OWN['face_blue'][:3]
    assert r < 100 and b > 140 and g > 90
    panes = [b for n, b in parts if n == 'face_pane']
    middles = sorted({round((b[0] + b[1]) / 2 + 9, 1) for b in panes})
    assert len(middles) == 2 and 5.6 <= middles[0] <= 6.4 and 11.4 <= middles[1] <= 12.6, middles
    assert all(-4.6 <= b[2] and b[3] <= -2.4 for b in panes), 'two to four and a half cells under the edge'


def test_each_corner_has_the_slant_face_of_glass_with_green_stripes():
    _, parts = face()
    for side in (-1, 1):
        glass = [b for n, b in parts if n == 'face_glass' and side * (b[0] + b[1]) > 0]
        green = [b for n, b in parts if n == 'face_green' and side * (b[0] + b[1]) > 0]
        assert glass and len(green) >= 8
        assert all(min(abs(b[0]), abs(b[1])) >= 6.0 for b in glass + green)
        steps = sorted({(round(b[0], 2), round(b[3], 2)) for b in green})
        assert len({x for x, _ in steps}) >= 4 and len({y for _, y in steps}) >= 4, 'stripes run aslant, stepped'
