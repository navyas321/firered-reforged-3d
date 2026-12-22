"""Family R (design-repeat-faults-1222): the piece is chosen per RUN of cells by one function with one bound. Made-up rooms: for each class, runs of 1, 2, 3 and
6 cells and an own piece 1.4 cells wide; after the choice every run is covered, no scale leaves 0.5 to 1.5, a made piece is closed and stays on its cells."""
import itertools

import import_letsgo_rooms as rooms
import run_fit
import world_fit

RUNS = [(n, 1) for n in (1, 2, 3, 6)] + [(1, n) for n in (2, 3, 6)]
OWN = (1.4, 1.0)


def open_edges(tris):
    seen = {}
    for t in tris:
        p = [tuple(round(c, 3) for c in v) for v in t]
        for a, b in ((p[0], p[1]), (p[1], p[2]), (p[2], p[0])):
            seen[frozenset((a, b))] = seen.get(frozenset((a, b)), 0) + 1
    return [e for e, n in seen.items() if n < 2]


def test_the_own_piece_is_taken_only_inside_the_bound_and_closed():
    assert run_fit.choose('table', (2, 1), OWN, True) == ('own', 2 / 1.4, 1.0)
    assert run_fit.choose('table', (1, 1), OWN, True) == ('own', 1 / 1.4, 1.0)
    assert run_fit.choose('table', (3, 1), OWN, True) == ('made', 'table')        # 2.14 times: outside the bound
    assert run_fit.choose('table', (2, 1), OWN, False) == ('made', 'table')       # an open shell is never drawn
    assert run_fit.choose('table', (2, 1), None, True) == ('made', 'table')       # no piece of the room's own


def test_every_class_covers_every_run_inside_the_bound(tmp_path):
    for cls, run, closed in itertools.product(run_fit.MAKERS, RUNS, (True, False)):
        got = run_fit.choose(cls, run, OWN, closed)
        if got[0] == 'own':
            assert closed and all(0.5 <= s <= 1.5 for s in got[1:]), (cls, run, got)
            continue
        out = str(tmp_path / f'{cls}-{run[0]}x{run[1]}.glb')
        run_fit.make(out, cls, run)
        tris = [t for _, t in world_fit.glb_triangles(out)]
        xs = [v[0] for t in tris for v in t]
        zs = [v[2] for t in tris for v in t]
        ys = [v[1] for t in tris for v in t]
        for lo, hi, n in ((min(xs), max(xs), run[0]), (min(zs), max(zs), run[1])):
            assert -n / 2 - 0.05 <= lo and hi <= n / 2 + 0.05, (cls, run, 'stands past its cells', lo, hi)
            assert lo <= -(n - 1) / 2 - 0.1 and hi >= (n - 1) / 2 + 0.1, (cls, run, 'leaves a cell of its run bare', lo, hi)      # well past the middle of each end cell
        assert min(ys) >= -0.001 and not open_edges(tris), (cls, run, 'open or under the floor')
        if cls == 'flight':
            assert max(ys) - min(ys) <= run[1] + 1.25, (cls, run, 'a ladder', max(ys))      # the handrail stands a little over a cell above the top tread
