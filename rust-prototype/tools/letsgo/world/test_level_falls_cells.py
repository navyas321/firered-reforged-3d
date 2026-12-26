"""A fall on level ground (the two added places whose fall has no drop): a fall is a flight of water and drops half a cell for each of its rows."""
import added_cells
from world import made_effects
from test_added_cells import STAIRS, place, zone

FALL = 0x13
ROWS = ['.....', '#~~~#', '#...#', '#...#', '#...#', '#~~~#', '.....']
FALL_CELLS = [(x, z) for x in (1, 2, 3) for z in (2, 3, 4)]


def pools(rows=ROWS, falls=FALL_CELLS, stairs=()):
    fm = place(['     '] * len(rows), {**{c: FALL for c in falls}, **{c: STAIRS for c in stairs}})
    born = dict(zone(rows), spots=[{'id': 'made_up:person:0', 'cell': [1, 0], 'at': [1.5, 0.0, 0.5]}])
    return added_cells.applied(fm, born)


def test_water_above_a_level_fall_lies_half_a_cell_higher_for_each_row():
    got = pools()
    h = got['heights']
    assert (h[1][2], h[5][2]) == (150, 0), 'three rows of fall: the upper water 150 over the lower'
    assert (h[0][2], h[6][2]) == (181, 31), "each pool's land one bank over its water"
    assert [h[z][2] for z in (2, 3, 4)] == [125, 75, 25], 'the cells\' middles on one slope'


def test_all_that_is_joined_to_the_head_is_lifted_and_no_cell_letter_changes():
    got = pools(rows=['..#..', *ROWS[1:]])
    plain = pools(rows=['..#..', *ROWS[1:]], falls=())
    assert got['cells'] == plain['cells']
    fall = {(x, z) for x, z in FALL_CELLS}
    assert all(got['floor'][z][x] == plain['floor'][z][x] for z, row in enumerate(got['floor']) for x in range(len(row)) if (x, z) not in fall)
    assert got['heights'][0][2] == plain['heights'][0][2] + 150, 'the rock in the upper land rises with it'
    assert got['spots'][0]['at'] == [1.5, (plain['heights'][0][1] + 150) / 100, 0.5]
    assert got['heights'][6] == plain['heights'][6], 'the lower side as it was'


def test_a_fall_that_has_its_drop_is_left_as_it_is():
    # a flight of stairs beside the fall sets the drop already (the land stands apart on each side of the shut row)
    rows = ['.......', '.~~~.#.', '##.###.', '.~~~.#.', '.......']
    fm = place(['       '] * 5, {(6, 1): STAIRS, (6, 2): STAIRS, (6, 3): STAIRS, (2, 2): FALL}, elevations={(x, z): 4 for z in (0, 1) for x in range(7)})
    got = added_cells.table(fm, zone(rows))
    assert (got['heights'][0][0], got['heights'][4][0]) == (181, 31)


def test_a_fall_walked_round_is_left_and_says_so():
    rows = ['.....', '.~~~#', '....#', '....#', '....#', '.~~~#', '.....']
    got = pools(rows=rows)
    assert got['heights'][0][2] == got['heights'][6][2] == 31
    said = []
    assert made_effects.falls_rows(got, said.append) == []
    assert len(said) == 1 and '(1, 2)' in said[0]


def test_a_fall_out_of_the_rock_runs_down_its_own_cells():
    rows = ['###', '###', '###', '...', '###']
    got = added_cells.applied(place(['   '] * 5, {(x, z): FALL for x in range(3) for z in (1, 2, 3)}), zone(rows))
    assert [got['heights'][z][1] for z in (1, 2, 3)] == [125, 75, 25]
    assert sorted(map(tuple, got['fall_shut'])) == [(x, z) for x in range(3) for z in (1, 2)]
    assert got['cells'] == rows
