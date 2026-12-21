"""store-counters: a counter piece laid in a run is cut to its roofed part (without_open_bay). Celadon Department Store 3F's counter is a bay with
its top plus a second cell of open floor behind a partition; laid every 1.8 along a run it left every second cell a box with no top.
usage: python -m pytest tools/letsgo/test_rooms_open_bay.py
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402


def quad(verts, p, material=0):
    """Two triangles over four points (a quad), in a model the importer reads: t[1] the vertex indices, t[2][0] the vertices."""
    base = len(verts)
    verts.extend(p)
    model = (verts,)
    return [(material, (base, base + 1, base + 2), model), (material, (base, base + 2, base + 3), model)]


def bay_counter(roofed=(11, 88), width=(-50, 50), length=(-90, 90), height=65):
    """Let's Go units, a cell is 100: a top over `roofed` of the length, a partition across at the start of the roof, the side walls the whole length."""
    verts, tris = [], []
    (x0, x1), (z0, z1), (r0, r1) = width, length, roofed
    tris += quad(verts, [(x0, height, r0), (x1, height, r0), (x1, height, r1), (x0, height, r1)])               # the top
    tris += quad(verts, [(x0, 0, r0 - 1), (x1, 0, r0 - 1), (x1, height, r0 - 1), (x0, height, r0 - 1)])      # the partition at the roof's near end
    for a, b in ((z0, r0), (r0, r1), (r1, z1)):                                                                 # the side wall, the whole length, cut where the model cuts it
        tris += quad(verts, [(x0, 0, a), (x0, 0, b), (x0, height, b), (x0, height, a)])
    tris += quad(verts, [(x0, 0, z1), (x1, 0, z1), (x1, height, z1), (x0, height, z1)])                        # the far end
    return tris


def extent(tris, axis):
    pts = [t[2][0][v][axis] for t in tris for v in t[1]]
    return min(pts), max(pts)


def test_the_open_bay_behind_the_partition_is_cut_off():
    tris = bay_counter()
    assert extent(tris, 2) == (-90, 90)
    cut = rooms.without_open_bay(tris)
    lo, hi = extent(cut, 2)
    assert lo >= 10 and hi == 90, (lo, hi)                    # the piece is the roofed cell: 0.8 long, the partition its near end
    assert extent(cut, 0) == (-50, 50)
    assert any(all(abs(t[2][0][v][2] - 10) < 1e-9 for v in t[1]) for t in cut), "the partition stays: it closes the roofed part"


def test_the_open_end_may_be_at_either_end_of_the_length():
    verts, tris = [], []
    tris += quad(verts, [(-50, 65, -88), (50, 65, -88), (50, 65, -11), (-50, 65, -11)])
    tris += quad(verts, [(-50, 0, -10), (50, 0, -10), (50, 65, -10), (-50, 65, -10)])
    for a, b in ((-90, -11), (-11, 90)):
        tris += quad(verts, [(-50, 0, a), (-50, 0, b), (-50, 65, b), (-50, 65, a)])
    cut = rooms.without_open_bay(tris)
    assert extent(cut, 2)[1] <= -10


def test_a_counter_roofed_end_to_end_is_not_touched():
    tris = bay_counter(roofed=(-89, 89))
    assert rooms.without_open_bay(tris) == tris


def test_a_frame_counter_whose_top_leaves_a_well_across_it_is_not_touched():
    verts, tris = [], []
    tris += quad(verts, [(-50, 65, -90), (-10, 65, -90), (-10, 65, 90), (-50, 65, 90)])                     # the top covers a strip of the width only
    tris += quad(verts, [(-50, 0, -90), (-50, 0, 90), (-50, 65, 90), (-50, 65, -90)])
    assert rooms.without_open_bay(tris) == tris
    assert rooms.without_open_bay([]) == []


def test_a_counter_is_trimmed_by_the_kind_only():
    assert rooms.TRIM == [False]
