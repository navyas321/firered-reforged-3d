"""Ground a gym's walls shut off from its door (world/read.py, `shut`): Let's Go's story opens some of those walls (Cinnabar's quiz),
so the zone's file lists the free cells behind them and the layers say which of them are ground."""
from world import read


def test_the_free_cells_one_does_not_come_to_are_listed_row_by_row():
    free = [[True, True, False, True], [False, True, True, True]]
    assert read.shut('t009gym01', {'free': free}, {(0, 0), (1, 0), (1, 1)}) == [[3, 0], [2, 1], [3, 1]]


def test_only_a_gym_lists_them():
    assert read.shut('t001r0101', {'free': [[True]]}, set()) == []
