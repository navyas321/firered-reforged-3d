"""BUG-5e1a7c05: a boulder FireRed draws against a cave's wall was no rock, only a cell of wall, whose four faces leaned to a point."""
import make_zone
from layers import wall_kinds


class Pieces:
    low = {}

    def boulder(self, zone, which, skin=None, small=False):
        return 'pieces/boulder.glb', set(), 1, True


def room():
    # a room of three by three: one boulder in the middle, one touching the wall on the west
    cells = ['#######', '#.....#', '#.....#', '##....#', '#.....#', '#.....#', '#######']
    return dict(zone='z', kind='cave', cells=cells, walls=[''.join('r' if c == '#' else ' ' for c in row) for row in cells],
                floor=['r' * 7] * 7, heights=[[31] * 7 for _ in range(7)])


def test_fire_reds_boulder_tiles_of_a_cave_are_boulders():
    zone = room()
    zone['cells'] = [row[:3] + ('#' if z == 2 else row[3]) + row[4:] for z, row in enumerate(zone['cells'])]
    tiles = [0x282 if (x, z) in ((3, 2), (1, 3)) else 0x299 for z in range(7) for x in range(7)]
    for letters in ('cave', 'navel_rock', 'rock_tunnel'):
        place = dict(cells=tiles, tilesets=['primary/general', 'secondary/' + letters])
        assert wall_kinds.bouldered(place, zone['cells'], zone['walls'])[1] == [[3, 2, 1, 1], [1, 3, 1, 1]], letters


def test_a_boulder_beside_the_wall_wears_a_rock_like_a_free_one():
    zone = room()
    zone['cells'] = [row[:3] + ('#' if z == 2 else row[3]) + row[4:] for z, row in enumerate(zone['cells'])]
    zone['boulders'] = [[3, 2, 1, 1], [1, 3, 1, 1]]
    rocks, _, taken = make_zone.mounds(zone, 'mountain', Pieces(), lambda line: None)
    assert taken == {(3, 2), (1, 3)}, taken
    assert sorted((r['at'][0], r['at'][2]) for r in rocks) == [(1.5, 3.5), (3.5, 2.5)]
    assert [make_zone.boulder_heights(zone)[z][x] for x, z in ((3, 2), (1, 3))] == [31, 31]


def test_a_boulder_behind_other_boulders_in_the_wall_s_corner_is_a_rock_too():
    """BUG-5e1a7c2b: Lost Cave room 9's north wall: two rocks at the left corner and three right of the way, the wall on two sides of the
    corner one and no floor beside it or beside the middle one of the three: each was a block of wall."""
    cells = ['###########', '#####.#####', '####..#####', '###....#.##', '##.......##']
    drawn = [(2, 2), (3, 2), (6, 2), (7, 2), (8, 2), (2, 3), (7, 3)]
    zone = dict(zone='z', kind='cave', cells=cells, walls=[''.join('r' if c == '#' else ' ' for c in row) for row in cells],
                floor=[''.join(' ' if c == '#' else 'c' for c in row) for row in cells], heights=[[31] * 11 for _ in cells],
                boulders=[[x, z, 1, 1] for x, z in drawn])
    rocks, _, taken = make_zone.mounds(zone, 'mountain', Pieces(), lambda line: None)
    assert taken == set(drawn), taken
    assert [make_zone.under_boulders(zone)[z][x] for x, z in drawn] == ['c'] * 7
    assert [make_zone.boulder_heights(zone)[z][x] for x, z in drawn] == [31] * 7
