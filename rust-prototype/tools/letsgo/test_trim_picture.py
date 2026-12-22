"""BUG-ff9383fb (Vermilion's quay under white and orange bars): a walked quad never wears the picture of a trim strip (the kerb's, 512 x 128): the cell takes the nearest floor's.
Made-up cells: no game file. Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_trim_picture.py"""
import os
import struct
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import harbour_rules as hr  # noqa: E402

KERB = 'tile03_01_area09'
PLANKS = 'roadbrige01_area09'


def ktx2(w, h):
    return b'\xabKTX 20\xbb\r\n\x1a\n' + struct.pack('<4I', 37, 1, w, h)


def test_a_strip_four_times_as_wide_as_high_is_a_trim_and_a_square_or_two_to_one_picture_is_not():
    assert hr.is_trim(ktx2(512, 128))
    assert not hr.is_trim(ktx2(256, 128))
    assert not hr.is_trim(ktx2(256, 256))


def test_the_cell_beside_a_kerb_and_planks_wears_the_planks_even_when_the_kerb_is_nearer(monkeypatch):
    fm = dict(tiles=['....'], behaviors=[0] * 4)
    p = os.path.join(tempfile.mkdtemp(), 'floor.glb')
    hr.write_walk(p, [((1, 0), KERB), ((3, 0), PLANKS)], {}, [], [[0.0] * 4], 1)      # no ground on cell 2 (nor 0): cell 1, the kerb, is as near as cell 3
    monkeypatch.setattr(hr, 'trim_materials', lambda rates: {KERB})
    quads, _, _ = hr.plan_walk(fm, [p], [[0.0] * 4], [[False] * 4], 1)
    assert ((2, 0), PLANKS) in quads and all(m != KERB for _, m in quads), quads
