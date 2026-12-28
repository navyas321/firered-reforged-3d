"""The Rocket Warehouse on FireRed's own cells (BUG-5e1a7c2e): where FireRed has a cage (metatiles 3F0, 3F1, 3F8, 3F9 of the Silph Co. set)
a wire cage stands, never a table; his computer's cell holds a computer with its screen."""
import made_gates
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


def test_three_island_lab_s_display_case_is_a_stand_with_a_round_brown_thing_on_it():
    mine = [r for r in make_zone.furniture_rows(dict(zone='three_island_house1')) if cells_of(r) == {(2, 1)}]
    assert [(r.get('part'), r.get('rule')) for r in mine] == [('stand1', None), (None, 'case_thing')]
    boxes = made_gates.parts('case_thing', 1)
    assert min(b[2] for _, b in boxes) >= 0.75, 'it lies on the stand s top, 0.77 high'
    assert len({b[1] - b[0] for _, b in boxes}) >= 2, 'round: its middle wider than its foot and crown'
    r, g, b = made_gates.OWN[boxes[0][0]][:3]
    assert r > g > b, 'brown'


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
