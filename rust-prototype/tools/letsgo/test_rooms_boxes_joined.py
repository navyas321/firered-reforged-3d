"""`adrift` (clusters of parts that lie near each other) and `merge_touching` (`split`'s and `outlines`' joining of touching outlines) were
one by one over every pair, again from the start after each join. Both now compare a box with all others at once; the answers are those of
the one by one versions on made-up boxes, and the work per box no longer grows with the number of boxes.
usage: python -m pytest tools/letsgo/test_rooms_boxes_joined.py
"""
import os
import random
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402

ADRIFT = rooms.ADRIFT


def adrift_one_by_one(boxes, vol):
    def near(a, b):
        return all(a[i] <= b[i + 1] + ADRIFT and b[i] <= a[i + 1] + ADRIFT for i in (0, 2, 4))
    clusters = []
    for b in boxes:
        mine, rest = [b], []
        for c in clusters:
            if any(near(b, o) for o in c):
                mine += c
            else:
                rest.append(c)
        clusters = rest + [mine]
    spans = [[(max if i % 2 else min)(b[i] for b in c) for i in range(6)] for c in clusters]
    main = max(vol(s) for s in spans)
    return [b for c, s in zip(clusters, spans) if s[2] <= BIT or vol(s) >= main / 4 for b in c]


BIT = rooms.BIT
vol = lambda b: max(b[1] - b[0], 1.0) * max(b[3] - b[2], 1.0) * max(b[5] - b[4], 1.0)


def solid(rng, n, spread):
    out = []
    for k in range(n):
        x, y, z = (rng.random() * spread for _ in range(3))
        out.append([x, x + rng.random() * 20, y, y + rng.random() * 20, z, z + rng.random() * 20, k])
    return out


def joined_one_by_one(boxes):
    boxes = [list(b) for b in boxes]
    merged = True
    while merged:
        merged = False
        for i in range(len(boxes)):
            for j in range(i + 1, len(boxes)):
                a, b = boxes[i], boxes[j]
                if a[0] <= b[1] + 2 and b[0] <= a[1] + 2 and a[2] <= b[3] + 2 and b[2] <= a[3] + 2:
                    boxes[i] = [min(a[0], b[0]), max(a[1], b[1]), min(a[2], b[2]), max(a[3], b[3]), a[4] + b[4]]
                    del boxes[j]
                    merged = True
                    break
            if merged:
                break
    return boxes


def flat(rng, n, spread):
    out = []
    for k in range(n):
        x, z = rng.random() * spread, rng.random() * spread
        out.append([x, x + rng.random() * 6, z, z + rng.random() * 6, [k]])
    return out


def test_adrift_keeps_the_same_boxes_in_the_same_order_as_the_one_by_one_version():
    rng = random.Random(11)
    for n, spread in ((1, 50), (2, 50), (8, 120), (60, 200), (200, 400), (200, 90)):
        boxes = solid(rng, n, spread)
        assert rooms.adrift([list(b) for b in boxes], vol) == adrift_one_by_one([list(b) for b in boxes], vol), (n, spread)


def test_merge_touching_joins_the_same_pairs_in_the_same_order_as_the_one_by_one_version():
    rng = random.Random(5)
    for n, spread in ((0, 10), (1, 10), (2, 10), (6, 30), (40, 80), (150, 120), (150, 300)):
        boxes = flat(rng, n, spread)
        assert rooms.merge_touching([list(b) for b in boxes]) == joined_one_by_one(boxes), (n, spread)


def calls(fn):
    count = [0]

    def prof(frame, event, arg):
        if event == 'call':
            count[0] += 1
    sys.setprofile(prof)
    try:
        fn()
    finally:
        sys.setprofile(None)
    return count[0]


def test_the_python_work_per_box_of_adrift_does_not_grow_with_the_number_of_boxes():
    # (merge_touching's loops make no function calls to count in either version: its sameness is the test above)
    rng = random.Random(2)
    small, big = solid(rng, 300, 400 * 300 ** 0.5 / 10), solid(rng, 1200, 400 * 1200 ** 0.5 / 10)
    a = calls(lambda: rooms.adrift([list(x) for x in small], vol))
    b = calls(lambda: rooms.adrift([list(x) for x in big], vol))
    # four times the boxes: the one by one version makes sixteen times the calls (223 478 and 3 587 040 measured); this about four
    assert b < 6 * a, (a, b)
