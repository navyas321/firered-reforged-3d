"""BUG-1aadb31e (Vermilion past the pier's end: a dark rail and lines on the sea): the model's kerb face, 12 cells long at z = 10.5, was kept or cut whole by its middle. Made-up
face: no game file. Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_kerb_edge.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import tile_clip  # noqa: E402


def test_a_long_upright_face_is_kept_only_on_the_cells_it_is_on():
    corners = [(7.0, 10.5), (19.0, 10.5), (19.0, 10.5)]
    cells = {(x, z) for x in range(14, 20) for z in (10, 11)}       # the land; x 7..13 is sea
    pieces = tile_clip.clip_to_cells(corners, cells)
    assert pieces
    xs = [sum(w[i] * corners[i][0] for i in range(3)) for poly in pieces for w in poly]
    assert min(xs) >= 13.5 - 1e-6 and max(xs) <= 19.0 + 1e-6, (min(xs), max(xs))


def test_a_long_upright_face_wholly_on_the_cells_is_left_whole():
    assert tile_clip.clip_to_cells([(14.0, 10.5), (16.0, 10.5), (16.0, 10.5)], {(x, z) for x in range(13, 18) for z in (10, 11)}) is None
