"""The open-air cliff rule of an added town or route: rock is the side of a height step, a flight climbs half a cell a cell."""
import added_cells
import made_ground
from test_added_cells import STAIRS, place, zone

TOPS = {'r': 1.0}


def test_a_flight_climbs_half_a_cell_for_each_of_its_cells():
    one = added_cells.table(place(['XX XX'] * 3, {(2, 1): STAIRS}), zone(['##.##'] * 3))
    two = added_cells.table(place(['XX XX'] * 4, {(2, 1): STAIRS, (2, 2): STAIRS}), zone(['##.##'] * 4))
    assert one['heights'][0][2] - one['heights'][2][2] == 50
    assert two['heights'][0][2] - two['heights'][3][2] == 100
    cave = added_cells.table(place(['XX XX'] * 3, {(2, 1): STAIRS}), zone(['##.##'] * 3, 'cave'))
    assert cave['heights'][0][2] - cave['heights'][2][2] == 100      # a cave's flight stays a whole step


def ground(cells, heights):
    """A route on a made-up cell table: every '#' is rock."""
    return {'kind': 'route', 'width': len(cells[0]), 'height': len(cells), 'cells': list(cells), 'heights': heights,
            'walls': [''.join('r' if c == '#' else ' ' for c in row) for row in cells],
            'floor': [''.join(' ' if c == '#' else 'g' for c in row) for row in cells], 'floor_kinds': {'g': 'grass'}}


def test_a_rock_rim_between_two_heights_is_flat():
    for row, heights in (('.#.', [131, 131, 31]), ('.#~', [131, 131, 0])):
        half = made_ground.surface(ground([row], [heights]), TOPS)
        assert half[2, 0] == half[3, 1] == (1.31, 'grass'), row


def test_rock_alone_rises_in_let_s_go_s_steps():
    cells = ['.' * 11] + ['.' + '#' * 9 + '.'] * 9 + ['.' * 11]
    half = made_ground.surface(ground(cells, [[31] * 11 for _ in cells]), TOPS)
    assert [half[2 * n, 10] for n in range(1, 6)] == [(round(0.31 + rise, 4), 'lid') for rise in (0.5, 1.5, 2.0, 2.5, 3.0)]


def test_a_wide_face_is_not_a_ridge():
    cells = ['.' * 9] + ['#' * 9] * 4 + ['.' * 9]
    heights = [[131] * 9] * 3 + [[31] * 9] * 3
    half = made_ground.surface(ground(cells, heights), TOPS)
    assert max(h for h, _ in half.values()) == 1.31


def test_an_open_air_rock_side_leans_back_half_its_height():
    leans = lambda zone: {(s['high'] - s['low'], s['lean']) for s in made_ground.sides(zone, TOPS) if s['turn'] == 0 and s['low_role'] != 'out'}
    assert leans(ground(['.', '#', '.'], [[131], [131], [81]])) == {(0.5, 0.25)}
    assert leans(ground(['.', '#', '.'], [[131], [131], [31]])) == {(1.0, 0.5)}
    assert leans(ground(['.', '.'], [[81], [31]])) == {(0.5, 0)}      # a ledge: its high cell is walked
    top = [p for q in made_ground.faces(ground(['.', '#', '.'], [[131], [131], [81]]), TOPS)['grass'] for p in q if p[1] == 1.31]
    assert max(p[2] for p in top) == 1.75      # the rim's top ends a quarter cell back from the cell's line at z 2


def test_an_open_air_flight_is_a_slope_half_a_cell_a_cell():
    zone = ground(['.', '.', '.', '.'], [[131], [106], [56], [31]])
    zone.update(floor=['g', 'x', 'x', 'g'], floor_kinds={'g': 'grass', 'x': 'stairs'})
    faces = made_ground.faces(zone, TOPS)
    assert not {'stairs', 'nose'} & set(faces)
    at_line = lambda z: {p[1] for q in faces['grass'] for p in q if p[2] == z}
    assert [at_line(z) for z in (1, 2, 3)] == [{1.31}, {0.81}, {0.31}]
