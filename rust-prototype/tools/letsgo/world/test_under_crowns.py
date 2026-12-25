import numpy as np

from world import under_crowns


def _flat(x, z, y):
    """Two triangles over the cell (x, z) at height y."""
    q = [(x, y, z), (x + 1, y, z), (x + 1, y, z + 1), (x, y, z + 1)]
    return np.array([[q[0], q[1], q[2]], [q[0], q[2], q[3]]], float)


def test_a_crown_at_a_person_s_height_covers_its_cell_and_one_overhead_does_not():
    drawn = [('pasted__tree15', _flat(1, 0, 1.0)), ('tree06', _flat(2, 0, 3.0)), ('grass', _flat(3, 0, 1.0)), ('iaigiri_tree02', _flat(4, 0, 1.0))]
    walked = [(x, 0) for x in range(5)]
    assert under_crowns.cells(drawn, walked) == [(1, 0)]
    assert under_crowns.cells(drawn, walked, [[0, 0, 200, 0, 0]]) == [(1, 0), (2, 0)], 'above the ground there'
