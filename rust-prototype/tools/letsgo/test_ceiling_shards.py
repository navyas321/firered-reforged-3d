"""BUG-3637cf75: beside a wall the model's height sample can read the ceiling; the wall and the ceiling must not move down by it."""
import import_letsgo_field as ilf

S = 0.02


def bend(y_tiles, old_at):
    """One wall vertex `y_tiles` up, in a wall cell beside the walked cell (0, 0), whose floor stays at 1.0: where the bend puts it (tiles)."""
    t = (lambda x, z: 1.0, lambda x, z: 1.0, {(0, 0): 1.0}, lambda x, z: (0.375, 0.0))
    return ilf.terrace_bend(0.7 / S, 0.0, y_tiles / S, False, t, old_at, S, 0.0, 0.0, 0.0) * S


def test_a_ceiling_read_at_the_walls_foot_pulls_nothing_down():
    ceiling = lambda x, z: 5.0 if x > 0.25 else 1.0      # the sample at the foot reads the ceiling, the cell's middle the floor
    assert abs(bend(4.0, ceiling) - 4.0) < 1e-6
    assert abs(bend(1.8, ceiling) - 1.8) < 1e-6


def test_a_floor_the_levelling_moved_still_takes_its_wall_with_it():
    assert abs(bend(4.0, lambda x, z: 2.0) - 3.0) < 1e-6, 'the floor went down a tile under it'
    assert abs(bend(4.0, lambda x, z: 1.0 if x > 0.25 else 1.25) - 4.0) < 1e-6, 'a sample lower than the middle, or a little over it, is read as it is'


def test_a_cell_that_reads_the_ceiling_takes_the_caves_floor():
    t = (lambda x, z: 1.0, lambda x, z: 1.0, {(0, 0): 1.0}, lambda x, z: (0.375, 0.0))
    ceiling = lambda x, z: 5.0
    y = ilf.terrace_bend(0.7 / S, 0.0, 4.0 / S, False, t, ceiling, S, 0.0, 0.0, 0.0, level={(0, 0): 1.0}) * S
    assert abs(y - 4.0) < 1e-6
