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
