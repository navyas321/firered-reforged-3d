"""Which sides of FireRed's rock tiles bear a line (wall_kinds.line_rows, BUG-5e1a7bc1)."""
import wall_kinds

SECOND = wall_kinds.SECONDARY


def place(tiles):
    return {'tilesets': ['primary/general', 'secondary/sevii_islands_123'], 'cells': tiles}


def test_a_shut_cell_takes_its_tiles_sides_and_a_walked_one_none():
    got = wall_kinds.line_rows(place([0x70, 0x72, 0x7c, 0x68, 0x71, 0x336, 0x70, 0x1]), ['######.#'])
    assert got == ['46275' + '4' + '  ']


def test_the_outer_tile_of_two_lines_into_one_rim_is_marked():
    assert wall_kinds.line_rows(place([0xbb, 0xbb, 0xba, 0xba]), ['####']) == ['b55a']
    assert wall_kinds.line_rows(place([0xbb, 0x70, 0xbb, 0xbb]), ['###.']) == ['545 ']
