"""The computer a room's FireRed computer is made as (make_zone.computer): a desk wider than one cell stands inside nothing."""
from letsgo.world import make_zone

WIDE = 1.76


class Pieces:
    def part(self, room, word):
        return 'pc.glb', [], WIDE, 0.94


def at(turn, x, z, rows):
    return make_zone.computer(Pieces(), x, z, 0.0, turn, rows=rows)[0][0]['at']


def test_a_turned_computer_stays_in_its_column_and_runs_along_the_wall():
    # (Silph 7F (23,12): shifted along x by half its width, a desk facing west stood in the partition and the sofa behind it)
    rows = ['......', '..##..', '..##..', '..##..', '......']
    where = at(270, 2, 2, rows)
    assert where[0] == 2.5, where
    assert where[2] == round(2 + WIDE / 2, 2), where


def test_a_turned_computer_takes_the_shut_cell_to_the_north_when_the_south_is_walked():
    rows = ['......', '..##..', '..##..', '......']
    assert at(90, 2, 2, rows)[2] == round(3 - WIDE / 2, 2)


def test_a_turned_computer_between_two_walked_cells_is_centred_on_its_own():
    rows = ['......', '......', '..##..', '......']
    assert at(270, 2, 2, rows)[2] == 2.5
