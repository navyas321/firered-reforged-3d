"""The fan club's man sits on his sofa: the game draws one whom the layer seats over the middle of his seat (models.rs `seat_at`), a quarter
cell beside where his own point lies on the seat's back, and there the layers' sight reading judges him."""
import numpy as np

from layers import seen


def plate(y, z0, z1):
    a, b, c, d = (2.6, y, z0), (3.4, y, z0), (3.4, y, z1), (2.6, y, z1)
    return [(a, b, c), (a, c, d)]


CHAIR = np.array(plate(0.45, 4.7, 5.4) + plate(0.9, 4.6, 4.7) + plate(0.02, 4.0, 6.0), float)


def test_a_sitter_on_his_seat_s_back_is_drawn_on_the_seat_before_it():
    x, y, z = seen.seated(CHAIR, (2.5, 4.15), 0.0)      # his point (3, 4.65): on the back
    assert abs(x - 3) < 1e-5 and y == 0 and abs(z - 5.05) < 1e-4, (x, y, z)
    assert abs(seen.seated(CHAIR, (2.5, 4.5), 0.0)[2] - 5.05) < 1e-4
    assert seen.seated(CHAIR, (7.5, 4.5), 0.0) is None
