"""RC-22 `tidy` asks, for each small part, whether another part's box lies under it. That was a Python `any` over every box for every part
(72 million steps and 13 of 29 seconds for one middle-sized room); `under_flags` answers it for all parts at once with numpy, with the same
comparisons, so the same parts stay. usage: python -m pytest tools/letsgo/test_rooms_tidy_under.py
"""
import os
import random
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402


def brute(boxes):
    return [any(o is not b and o[0] < b[1] and b[0] < o[1] and o[4] < b[5] and b[4] < o[5] and o[2] <= b[2] + 2 and o[3] >= b[2] - 15 for o in boxes)
            for b in boxes]


def random_boxes(rng, n):
    out = []
    for _ in range(n):
        x, y, z = (rng.choice([0, 1, 2.5, 10, 33.3]) + rng.random() * 50 for _ in range(3))
        out.append([x, x + rng.random() * 30, y, y + rng.random() * 30, z, z + rng.random() * 30, None])
    return out


def test_the_boxes_under_each_box_are_the_same_as_the_one_by_one_answer():
    rng = random.Random(7)
    for n in (1, 2, 5, 40, 300):
        boxes = random_boxes(rng, n)
        assert [bool(x) for x in rooms.under_flags(boxes)] == brute(boxes), n
    twin = [[0, 10, 0, 10, 0, 10, None], [0, 10, 0, 10, 0, 10, None]]      # equal boxes are not under themselves, but under each other
    assert [bool(x) for x in rooms.under_flags(twin)] == brute(twin)


def parts(rng, count):
    """Triangles of several parts, as tidy reads them: t[1] the vertex indices, t[2][0] the vertices."""
    verts, tris = [], []
    model = (verts,)
    for p in range(count):
        cx, cy, cz = rng.random() * 200, rng.choice([0, 0, 5, 60]) + rng.random() * 20, rng.random() * 200
        base = len(verts)
        for k in range(4):
            verts.append((cx + rng.random() * rng.choice([2, 30]), cy + rng.random() * 8, cz + rng.random() * rng.choice([2, 30])))
        for tri in ((0, 1, 2), (1, 2, 3)):
            tris.append((0, tuple(base + i for i in tri), model))
    return tris


def test_tidy_leaves_the_same_triangles_whichever_way_the_boxes_under_are_found():
    rng = random.Random(3)
    real = rooms.under_flags
    for count in (3, 12, 60):
        tris = parts(rng, count)
        fast = rooms.tidy(list(tris))
        rooms.under_flags = lambda boxes: brute(boxes)
        try:
            slow = rooms.tidy(list(tris))
        finally:
            rooms.under_flags = real
        assert [id(t) for t in fast] == [id(t) for t in slow], count
