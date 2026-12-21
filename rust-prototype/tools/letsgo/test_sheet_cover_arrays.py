"""Import clock 1.3.1: wet_rules._sheet_cover tried every sample of every cell in a sheet triangle's box in plain Python (a sea's long quads cover hundreds of cells, 64 samples each).
The samples of a triangle's cells are tried together in arrays, with the very expressions in doubles, and put in in the order the loops made: the same dicts, down to their order
(cover_cells sums over them). The reference below is the loop as it was. Made-up triangles, no game files."""
import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import wet_rules  # noqa: E402

N = wet_rules.COVER_N


def as_it_was(prims):
    out = {}
    for p, kind, pos, idx, single in prims:
        if kind != 'sheet':
            continue
        for t in range(0, len(idx) - 2, 3):
            (ax, ay, az), (bx, by, bz), (cx, cy, cz) = [pos[k] for k in idx[t:t + 3]]
            d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
            if abs(d) < 1e-12:
                continue
            for x in range(math.floor(min(ax, bx, cx) + 0.5), math.floor(max(ax, bx, cx) + 0.5) + 1):
                for z in range(math.floor(min(az, bz, cz) + 0.5), math.floor(max(az, bz, cz) + 0.5) + 1):
                    got = None
                    for i in range(N):
                        for k in range(N):
                            px, pz = x - 0.5 + (i + 0.5) / N, z - 0.5 + (k + 0.5) / N
                            l1 = ((bz - cz) * (px - cx) + (cx - bx) * (pz - cz)) / d
                            l2 = ((cz - az) * (px - cx) + (ax - cx) * (pz - cz)) / d
                            if min(l1, l2, 1 - l1 - l2) >= -1e-9:
                                if got is None:
                                    got = out.setdefault((x, z), {})
                                got.setdefault((i, k), l1 * ay + l2 * by + (1 - l1 - l2) * cy)
    return out


def prims():
    rnd = random.Random(11)
    pos, idx = [], []
    for _ in range(60):
        size = rnd.choice((0.2, 1.0, 1.0, 3.5, 9.0))
        ox, oz, oy = rnd.uniform(-6, 12), rnd.uniform(-6, 12), rnd.choice((0.0, 0.0, 0.31, -0.2))
        base = len(pos)
        for _ in range(3):
            pos.append((ox + rnd.uniform(0, size), oy + rnd.uniform(0, 0.05), oz + rnd.uniform(0, size)))
        idx += [base, base + 1, base + 2]
    for a, b in (((0.0, 0.0), (4.0, 3.0)), ((2.5, 2.5), (6.5, 2.5))):      # a quad on the cell edges, a sliver (no area)
        base = len(pos)
        pos += [(a[0], 0.0, a[1]), (b[0], 0.0, a[1]), (b[0], 0.0, b[1]), (a[0], 0.0, b[1])]
        idx += [base, base + 1, base + 2, base, base + 2, base + 3]
    return [(None, 'sheet', pos, idx, True), (None, 'foam', pos, idx, True), (None, 'sheet', [(1.0, 0.0, 1.0), (2.0, 0.0, 1.0), (1.5, 0.0, 1.0)], [0, 1, 2], True)]


def test_the_cover_is_the_one_the_loops_made_in_the_same_order():
    pr = prims()
    want = as_it_was(pr)
    assert len(want) > 100 and any(len(v) == N * N for v in want.values())
    real = wet_rules._sea_prims
    wet_rules._sea_prims = lambda path: (None, None, None, pr)
    try:
        got = wet_rules._sheet_cover('x.glb')
    finally:
        wet_rules._sea_prims = real
    assert got == want
    assert list(got) == list(want) and all(list(got[c]) == list(want[c]) for c in want)      # the order the sums run in
    assert all(sum(got[c].values()) == sum(want[c].values()) for c in want)


def test_a_sheet_over_many_cells_is_not_tried_sample_by_sample():
    """The loops asked `min(l1, l2, 1 - l1 - l2)` for every sample (about 64 for every cell of a triangle's box); the arrays ask for no sample one at a time: min is called for
    the box's corners only, 4 times a triangle (today's code: tens of thousands of calls on this triangle over 40 x 40 cells)."""
    pos, idx = [(0.0, 0.0, 0.0), (40.0, 0.0, 0.0), (0.0, 0.0, 40.0)], [0, 1, 2]
    real, calls = wet_rules._sea_prims, []
    wet_rules._sea_prims = lambda path: (None, None, None, [(None, 'sheet', pos, idx, True)])
    wet_rules.min = lambda *a, **k: calls.append(1) or min(*a, **k)
    try:
        got = wet_rules._sheet_cover('x.glb')
    finally:
        wet_rules._sea_prims = real
        del wet_rules.min
    assert len(got) > 800
    assert len(calls) <= 4, len(calls)
