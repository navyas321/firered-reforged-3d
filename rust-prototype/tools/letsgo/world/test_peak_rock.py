"""BUG-5e1a7c44 rule I: a cave's boulder of two by two is one rock, the taller of the place's own, twice a cell wide, its four cells floor."""
import make_zone


class Pieces:
    low, tall = {}, {'pieces/short.glb': 0.6, 'pieces/tall.glb': 1.1}

    def part(self, zone, word, run=False):
        return ('pieces/tall.glb' if word.endswith('028') else 'pieces/short.glb'), set(), 1, False

    def boulder(self, zone, which, skin=None, small=False):
        return 'pieces/boulder.glb', set(), 1, True

    def snowed(self, uri, deep, scale):
        return uri, set(), 1, False


def room():
    cells = ['######', '#....#', '#.##.#', '#.##.#', '#....#', '######']
    return dict(zone='z', kind='cave', cells=cells, walls=[''.join('r' if c == '#' else ' ' for c in row) for row in cells],
                floor=[''.join(' ' if c == '#' else 'c' for c in row) for row in cells], heights=[[31] * 6 for _ in cells], boulders=[[2, 2, 2, 2]])


def test_the_peak_is_one_rock_on_the_middle_of_its_four_cells():
    for word in ('mountain', 'cave_seafoam'):
        rocks, _, taken = make_zone.mounds(room(), word, Pieces(), lambda line: None)
        assert taken == {(2, 2), (3, 2), (2, 3), (3, 3)}, (word, taken)
        assert [(r['at'][0], r['at'][2], r['scale'][0], r['scale'][1]) for r in rocks] == [(3.0, 3.0, 2.0, 2.0)], (word, rocks)
    assert rocks[0]['model'] == 'pieces/tall.glb'
    assert [make_zone.boulder_heights(room())[z][x] for x, z in ((2, 2), (3, 3))] == [31, 31]
    assert make_zone.under_boulders(room())[2][2:4] == 'cc'
