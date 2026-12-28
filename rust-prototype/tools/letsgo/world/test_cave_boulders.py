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
