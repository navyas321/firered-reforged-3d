"""The Rocket Warehouse on FireRed's own cells (BUG-5e1a7c2e): where FireRed has a cage (metatiles 3F0, 3F1, 3F8, 3F9 of the Silph Co. set)
a wire cage stands, never a table; his computer's cell holds a computer with its screen."""
import json
import os

import pytest

import made_gates
import made_tiled
import make_zone

# the 22 cells of those metatiles, each with FireRed's `..._EventScript_Cage` sign, and the computer's sign cell
CAGE_CELLS = {(x, 2) for x in range(7, 13)} | {(4, 3), (5, 3)} | {(x, 4) for x in (2, 3, 4, 5, 7, 8, 10, 11)} | {(x, 5) for x in (2, 3, 7, 8, 10, 11)}
COMPUTER = (26, 11)


def rows():
    return make_zone.furniture_rows(dict(zone='rocket_warehouse'))


def cells_of(row):
    x, z, w, d = row['cells']
    return {(cx, cz) for cx in range(x, x + w) for cz in range(z, z + d)}


def test_every_cage_cell_stands_in_one_wire_cage_and_no_table_is_there():
    assert len(CAGE_CELLS) == 22
    for kind in ('cage', 'cage_wire'):
        cages = [r for r in rows() if r.get('rule') == kind]
        assert len(cages) == 7 and all(r['cells'][2:] == [2, 2] and r['of'][0] == 't007r0804' for r in cages), 'one cage a block of FireRed s'
        for cell in CAGE_CELLS:
            assert sum(cell in cells_of(r) for r in cages) == 1, cell
    assert not [r for r in rows() if r.get('part') == 'bm_table03' and cells_of(r) & (CAGE_CELLS | {COMPUTER})]


def test_the_computers_cell_holds_a_computer_with_a_screen():
    [row] = [r for r in rows() if COMPUTER in cells_of(r)]
    assert row['from'] == make_zone.COMPUTER_ROOM and row['part'] == make_zone.COMPUTER


def test_a_cage_is_posts_and_rails_round_two_cells_and_wire_on_its_four_sides():
    frame, wire = made_gates.parts('cage', 1), made_gates.parts('cage_wire', 1)
    for parts in (frame, wire):
        xs, zs = [v for _, b in parts for v in b[:2]], [v for _, b in parts for v in b[4:]]
        assert -1.0 <= min(xs) <= -0.85 and 0.85 <= max(xs) <= 1.0 and -1.0 <= min(zs) <= -0.85 and 0.85 <= max(zs) <= 1.0
    assert len(wire) == 4 and all(min(b[1] - b[0], b[5] - b[4]) <= 0.03 for _, b in wire)
    assert sum(b[3] - b[2] > 0.9 for _, b in frame) == 8, 'a post at each corner and at each side s middle'
    assert max(b[3] for _, b in frame) <= 1.3


def test_a_cage_has_fire_red_s_flat_orange_top_and_bars_on_its_front():
    """FireRed draws it two cells wide and two deep: the upper cells its flat top, the lower its barred front."""
    assert len([r for r in rows() if r.get('rule') == 'cage_top']) == 7
    parts = made_gates.parts('cage_top', 1)
    [top] = [b for n, b in parts if n == 'cage_orange' and b[5] - b[4] > 1.5]
    assert top[1] - top[0] > 1.5 and top[3] - top[2] < 0.1 and top[2] >= 1.1
    bars = [b for n, b in parts if n == 'cage_bar']
    assert len(bars) >= 7 and all(b[4] > 0.7 and b[3] - b[2] > 0.7 and b[1] - b[0] < 0.06 for b in bars), 'upright, on the south face'
    r, g, b = made_gates.OWN['cage_orange'][:3]
    assert r > 200 and 120 < g < 190 and b < 110


TOP, TOP_WIDE = 0.761, 0.69      # the top of Let's Go's `stand1` cabinet, the case FireRed draws at (2,1)


class _Rocks:
    """pieces() as furnished() asks it: our rules' real shapes, and Let's Go's small round boulder (0.98 wide, its foot at 0)."""
    def __init__(self):
        self.low, self.size, self.asked = {}, {}, []

    def by_rule(self, kind, length=1):
        self.shape = made_gates.parts(kind, length)
        return kind, [], 0, False

    def boulder(self, zone, which, skin=None, small=False):
        self.asked.append((zone, small))
        self.low['rock'] = 0.0
        return 'rock', [], 0.98, False


def test_a_display_case_fire_red_draws_holds_a_round_rock_of_let_s_go_s_on_a_low_stand():
    """BUG-5e1a7c2e: metatile 806 on 814 of the lab's tiles is a round rock on an orange stand ("Rare rocks and gems are displayed."),
    drawn as two square blocks. A made-up room with that pair: the rock is Let's Go's, within the cabinet's top, its foot on the stand."""
    tiles = [[1, 1, 1], [1, 806, 1], [1, 814, 1], [1, 806, 1], [1, 1, 1]]
    rows = made_tiled.of_tiles(tiles, 'lab')['rows']
    assert [(r['rule'], r['cells']) for r in rows] == [('case_rock', [1, 1, 1, 1])], 'the pair, not 806 alone'
    pieces = _Rocks()
    zone = dict(zone='made_up', kind='room', cells=['###'] * 5, tiled_rows=rows)
    out, _, _ = make_zone.furnished(zone, pieces, print)
    assert [p['model'] for p in out] == ['case_stand', 'rock'] and pieces.asked == [('r004d0101', True)]
    stand, rock = out
    top = max(b[3] for _, b in pieces.shape)
    assert min(b[2] for _, b in pieces.shape) <= TOP and top <= TOP + 0.1, 'a low stand, on the cabinet'
    assert 0.5 <= 0.98 * rock['scale'][0] <= TOP_WIDE and len(set(rock['scale'])) == 1, 'as wide as the top, not drawn out'
    assert abs(rock['at'][1] - top) < 0.002 and rock['at'][0] == stand['at'][0] == 1.5 and rock['at'][2] == stand['at'][2] == 1.5
    r, g, b = made_gates.OWN[pieces.shape[0][0]][:3]
    assert r > 200 and 100 < g < 190 and b < 110, 'orange'


def test_fire_red_s_own_tiles_name_one_rock_at_three_island_s_case():
    path = os.path.join(os.path.dirname(__file__), '..', '..', '..', 'data', 'world.json')
    if not os.path.isfile(path):
        pytest.skip('no data/world.json in this tree')
    with open(path, encoding='utf-8') as f:
        place = next(m for m in json.load(f)['maps'] if m['id'] == 'three_island_house1')
    w = len(place['tiles'][0])
    tiles = [[c & 0x3FF for c in place['cells'][z * w:(z + 1) * w]] for z in range(len(place['tiles']))]
    assert [r['cells'] for r in made_tiled.of_tiles(tiles, 'lab')['rows']] == [[2, 1, 1, 1]]


def test_three_island_lab_s_display_case_is_the_cabinet_and_what_its_tiles_say_lies_on_it():
    mine = [r for r in make_zone.furniture_rows(dict(zone='three_island_house1')) if cells_of(r) == {(2, 1)}]
    assert [(r.get('part'), r.get('rule')) for r in mine] == [('stand1', None)], 'no hand row for the thing: the tiles name it'


def test_the_orange_sofa_is_a_sofa_facing_the_room_and_the_round_stool_is_on_its_own_cell():
    """(24..25,8) FireRed draws a two-seat sofa, its back to the north wall (the row named a desk); the stool is (25,11), not (24,11)."""
    [sofa] = [r for r in rows() if (24, 8) in cells_of(r)]
    assert (sofa['from'], sofa['part'], sofa['cells'], sofa['turn']) == (make_zone.COMPUTER_ROOM, 'sofa_set', [24, 8, 2, 1], 90)
    assert [r['part'] for r in rows() if (25, 11) in cells_of(r)] == ['chair08_1']
    assert not [r for r in rows() if (24, 11) in cells_of(r)]


def test_a_harbor_s_grey_box_beside_the_door_is_a_box_and_no_poster():
    for zone in ('one_island_harbor', 'six_island_harbor'):
        mine = [r for r in make_zone.furniture_rows(dict(zone=zone)) if (6, 1) in cells_of(dict(r, cells=r['cells'][:2] + [1, 1]))]
        assert [(r.get('part'), r.get('rule'), r.get('wall')) for r in mine] == [(None, 'wall_box', True)]
    box = made_gates.parts('wall_box', 1)
    assert all(-0.5 <= b[0] < b[1] <= 0.5 and 0.3 <= b[2] < b[3] <= 1.3 and 0.0 <= b[4] < b[5] <= 0.2 for _, b in box)
    r, g, b = made_gates.OWN['box_grey'][:3]
    assert abs(r - g) < 20 and b >= g and 100 < r < 190
