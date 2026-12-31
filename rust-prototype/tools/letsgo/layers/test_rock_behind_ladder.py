"""BUG-5e1a7c44, design cave-stepped-walls rule I: what FireRed draws as a rock behind a ladder is a rock, not a cut of wall; Icefall Cave's
great peak is one rock of two by two."""
from layers import wall_kinds

CELLS = ['#####', '#.#.#', '#...#', '#####']


def place(tiles, tileset):
    return dict(cells=[tiles.get((x, z), 0x299) for z in range(4) for x in range(5)], tilesets=['primary/general', 'secondary/' + tileset])


def walls():
    return [''.join('r' if c == '#' else ' ' for c in row) for row in CELLS]


def test_the_rock_under_a_ladder_s_head_is_a_boulder_in_every_set_that_draws_it():
    for tileset in ('cave', 'navel_rock', 'mt_ember', 'seafoam_islands'):
        assert wall_kinds.bouldered(place({(2, 1): 0x28E}, tileset), CELLS, walls())[1] == [[2, 1, 1, 1]], tileset


def test_icefall_s_great_peak_is_one_boulder_of_two_by_two():
    cells = ['#####', '#.##.', '#.##.', '#####']
    tiles = {(2, 1): 0x348, (3, 1): 0x349, (2, 2): 0x374, (3, 2): 0x29A}
    marks = [''.join('r' if c == '#' else ' ' for c in row) for row in cells]
    assert wall_kinds.bouldered(place(tiles, 'seafoam_islands'), cells, marks)[1] == [[2, 1, 2, 2]]
