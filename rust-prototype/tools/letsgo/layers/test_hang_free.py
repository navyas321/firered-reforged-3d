"""A wall's free rectangles are those no other one holds, on a wall with many things as on a bare one."""
import random

import hang


def holds(b, a):
    return a != b and b[0] <= a[0] and a[1] <= b[1] and b[2] <= a[2] and a[3] <= b[3]


def test_no_free_rectangle_lies_inside_another_and_no_taken_spot_is_free():
    seed = random.Random(5)
    for trial in range(40):
        taken = []
        for _ in range(seed.randrange(1, 14)):
            x, y = seed.random() * 7, seed.random() * 2
            taken.append([x, x + 0.2 + seed.random(), y, y + 0.2 + seed.random()])
        face = dict(taken=taken, top=3.0, **{'from': 0.0, 'to': 8.0})
        got = hang.free(face, clear=0.0)
        assert got and not any(holds(b, a) for a in got for b in got), trial
        for x0, x1, y0, y1 in got:
            assert not any(t[0] < x1 - 1e-3 and t[1] > x0 + 1e-3 and t[2] < y1 - 1e-3 and t[3] > y0 + 1e-3 for t in taken), (trial, x0, x1, y0, y1)
        # every point of the wall that nothing takes lies in one of them
        for _ in range(60):
            x, y = seed.random() * 8, seed.random() * 3
            if not any(t[0] - 0.01 < x < t[1] + 0.01 and t[2] - 0.01 < y < t[3] + 0.01 for t in taken):
                assert any(a[0] - 0.01 <= x <= a[1] + 0.01 and a[2] - 0.01 <= y <= a[3] + 0.01 for a in got), (trial, x, y)
