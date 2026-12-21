"""Import clock 1.3.1: the border pass cut a map's ground once per neighbour, asking every triangle one by one though most lie nowhere near a cell the neighbour draws. The
triangles no wet cell lies under and whose middle is on no cell the cut judges are kept by one array pass; the rest go through the one-by-one code. The bytes left are the
same. GroundAt keeps each file's cells while its bytes stay what they were. Made-up files, no game files."""
import os
import shutil
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import glb_stage  # noqa: E402
import wet_rules  # noqa: E402
from test_wet_rules import ground_scene  # noqa: E402

CELLS = list(range(130))
LEVELS = {(x, 0): -1.0 for x in (5, 6, 7, 60, 99)}


def made():
    folder = tempfile.mkdtemp()
    return ground_scene(folder, CELLS, [[0.0] * (len(CELLS) + 2)] * 3)


def cut(path, quick):
    saved = wet_rules.CUT_QUICK_MIN
    wet_rules.CUT_QUICK_MIN = 10 if quick else 10 ** 9
    calls = []
    real = area_rules.cell_of
    area_rules.cell_of = lambda *a: calls.append(1) or real(*a)
    try:
        n = wet_rules.cut_ground(path, LEVELS)
    finally:
        wet_rules.CUT_QUICK_MIN, area_rules.cell_of = saved, real
    return n, open(path, 'rb').read(), len(calls)


def test_the_bytes_left_and_the_count_are_the_same_and_far_fewer_triangles_are_asked():
    a = made()
    b = os.path.join(os.path.dirname(a), 'copy.glb')
    shutil.copy(a, b)
    plain = cut(a, False)
    quick = cut(b, True)
    assert plain[0] and plain[:2] == quick[:2]
    assert quick[2] * 4 < plain[2], (quick[2], plain[2])


def test_ground_at_reads_a_file_again_only_when_its_bytes_changed():
    a = made()
    reads = []
    real = wet_rules.world_fit.glb_triangles
    wet_rules.world_fit.glb_triangles = lambda *x, **k: reads.append(x[0]) or real(*x, **k)
    try:
        with glb_stage.staging(), wet_rules.holding_ground():
            first = wet_rules.GroundAt([a])
            again = wet_rules.GroundAt([a])
            assert len(reads) == 1 and again.cells == first.cells
            wet_rules.cut_ground(a, LEVELS)
            after = wet_rules.GroundAt([a])
            assert len(reads) == 2 and after.cells != first.cells
        wet_rules.GroundAt([a])
        wet_rules.GroundAt([a])
        assert len(reads) == 4, 'nothing is held outside the block'
    finally:
        wet_rules.world_fit.glb_triangles = real
