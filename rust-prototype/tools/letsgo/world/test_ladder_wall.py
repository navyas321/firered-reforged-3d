"""The ladder's pocket (ICEFALL CAVE 1F, left of the gap; design/ladder-pocket-design-1231.md, D-2324): the cell behind a way up was kept
wall under FireRed's boulder, a square step half a cell high with the boulder hung over it. A boulder's cell is floor under its boulder,
behind a way up as everywhere (L1), and a way up holds its corners square no more than a way down (L2)."""
import pytest

import made_ground
import make_zone
from test_cave_round_turns import ROOM, _bends, _cave, _edges


class Pieces:
    low = {}

    def boulder(self, source, n, skin=None, small=False):
        return 'pieces/b.glb', set(), 1.0, False

    def part(self, source, name):
        return 'pieces/b.glb', set(), 1.0, False


def _zone(under, **more):
    """A floor in rock with one of FireRed's boulders at (2, 2) and, south of it at (2, 3), the floor letter `under`."""
    cells = ['######', '##...#', '#.#..#', '#....#', '######']
    return dict(zone='z', kind='cave', width=6, height=5, cells=cells, boulders=[[2, 2, 1, 1]], heights=[[50] * 6] * 5,
                walls=[''.join('r' if c == '#' and (x, z) != (2, 2) else ' ' for x, c in enumerate(row)) for z, row in enumerate(cells)],
                floor=['ffffff', 'ffffff', 'ffxfff', 'ff' + under + 'fff', 'ffffff'], floor_kinds={'f': 'cave', 'x': 'rock', 'u': 'ladder_up'}, **more)


def _rocks(rows):
    return [r['at'][1] for r in rows if r['at'][0] == 2.5 and r['at'][2] == 2.5]


def _laid(zone, taken):
    ready = dict(zone, floor=make_zone.under_boulders(zone), heights=make_zone.boulder_heights(zone))
    return made_ground.faces(made_ground.laid(ready, taken=taken), {'r': 1.0}, lambda role: 'cave')


def test_the_cell_behind_a_way_up_is_floor_under_its_boulder():
    zone = _zone('u')
    assert make_zone.under_boulders(zone)[2][2] == 'f'
    _, _, taken = make_zone.mounds(zone, 'cave_seafoam', Pieces(), lambda line: None)
    assert (2, 2) in taken


def test_the_boulder_behind_a_way_up_stands_on_the_floor():
    rows, _, _ = make_zone.mounds(_zone('u'), 'cave_seafoam', Pieces(), lambda line: None)
    assert _rocks(rows) == [0.5], rows


def test_firered_s_own_lump_behind_a_way_up_stands_on_the_floor_too():
    """Icefall's lumps are of its own ice (dress.json `stone`): that rock is stood by another branch."""
    import json
    with open(make_zone.DRESS, encoding='utf-8') as f:
        stone = json.load(f)['kinds']['cave_seafoam']['stone']
    rows, _, taken = make_zone.mounds(dict(_zone('u'), tileset=stone['sets'][0]), 'cave_seafoam', Pieces(), lambda line: None)
    assert (2, 2) in taken and _rocks(rows) == [0.5], rows


def test_no_step_and_no_wall_stand_in_the_boulder_s_cell():
    zone = _zone('u')
    _, _, taken = make_zone.mounds(zone, 'cave_seafoam', Pieces(), lambda line: None)
    inside = lambda p: 2 < p[0] < 3 and 2 < p[2] < 3
    shapes = _laid(zone, taken)
    assert not [q for q in shapes.get('lid', ()) if all(2 <= p[0] <= 3 and 2 <= p[2] <= 3 for p in q)]
    assert not [p for left, right in shapes.get('course_cave', ()) for p in (*left, *right) if inside(p)]


@pytest.mark.parametrize('cell, box', [((2, 4), (1.5, 4.5, 2.5, 5.5)), ((4, 4), (4.5, 4.5, 5.5, 5.5))])
def test_the_corner_by_a_way_up_is_round(cell, box):
    """A way up (a door) in a south corner cell of the room holds that corner's crest no squarer than a way down or none does (L2)."""
    floor = [''.join('L' if (x, z) == cell else 'g' for x in range(len(ROOM[0]))) for z in range(len(ROOM))]
    zone = _cave(ROOM, floor=floor, kinds={'L': 'ladder_up', 'g': 'ground'})
    zone['doors'] = [dict(id='d', cells=[list(cell)], dir=None)]
    edges = _edges(made_ground.faces(zone, {'r': 1.0}, lambda role: 'cave'), 1.0, box)
    assert len(edges) == 6 and max(_bends(edges)) <= 22.5 + 0.1, sorted(map(sorted, edges))


def test_the_walked_cells_are_laid_as_they_were():
    """The floor faces of every walked cell are the same with the boulder behind a way up as with none before it."""
    def walked(under):
        zone = _zone(under)
        _, _, taken = make_zone.mounds(zone, 'cave_seafoam', Pieces(), lambda line: None)
        flat = [q for role, quads in _laid(zone, taken).items() if not role.startswith('course') for q in quads]
        cells = {(x, z) for z, row in enumerate(zone['cells']) for x, c in enumerate(row) if c == '.'}
        return sorted((x, z, sorted({round(p[1], 3) for q in flat for p in q
                                     if all(x <= v[0] <= x + 1 and z <= v[2] <= z + 1 for v in q)})) for x, z in cells)
    assert walked('u') == walked('f')
