"""G18 (museum-case-glass): a glass case's glass is a separate tree of parts in the model (the Pewter Museum's t003r0101: the frame `t003r0101_showcase_01`,
the glass `showcase_glass` + children, material glass01, not under the frame), and the cut by the frame alone is a bare frame. The rule: the glass-only
trees of the piece's own model that lie in the piece's box go with it (import_letsgo_rooms.glass_beside), whatever the model is called.
usage: python -m pytest test_museum_case_glass.py
"""
import glob
import json
import os
import struct
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402

PROTO = os.path.normpath(os.path.join(HERE, '..', '..'))
ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')


class Fake:
    """A model of bones [(name, parent, material name, (x0, x1, y0, y1, z0, z1) its one box)], each with the two triangles of its box's corners."""

    def __init__(self, bones):
        self.bones = bones
        self.mats = sorted({b[2] for b in bones})
        self.m = {'bones': [{'name': b[0], 'parent': b[1]} for b in bones], 'materials': [{'name': n} for n in self.mats]}

    folder = 't003r01'

    def name(self, i):
        return self.bones[i][0]

    def under(self, i):
        out = [i]
        for j, b in enumerate(self.bones):
            if b[1] == i:
                out += self.under(j)
        return out

    def triangles(self, bones, drop=()):
        out = []
        for i in bones:
            for j in self.under(i):
                x0, x1, y0, y1, z0, z1 = self.bones[j][3]
                pts = [(x0, y0, z0), (x1, y1, z1), (x1, y0, z0)]
                out.append((self.mats.index(self.bones[j][2]), (0, 1, 2), (pts, None), None))
        return out

    def extent(self, bones):
        pts = [t[2][0][v] for t in self.triangles(bones) for v in t[1]]
        if not pts:
            return None
        return tuple((min(p[a] for p in pts), max(p[a] for p in pts)) for a in range(3))


def case(glass_box=(0, 10, 0, 8, 0, 4), glass_mat='glass01_x'):
    return Fake([('obj', -1, 'wood01', (0, 0, 0, 0, 0, 0)),
                 ('t_showcase_01', 0, 'wood01', (0, 10, 0, 9, 0, 4)),
                 ('showcase_glass', -1, glass_mat, glass_box),
                 ('showcase_glass_00', 2, glass_mat, glass_box)])


def test_the_glass_tree_beside_the_frame_goes_with_it_by_rule():
    m = case()
    e = m.extent([1])
    assert rooms.glass_beside(m, [1], e) == [2], 'the topmost part of the glass-only tree, once'


def test_glass_outside_the_pieces_box_or_not_glass_stays_out():
    far = case(glass_box=(40, 50, 0, 8, 0, 4))
    assert rooms.glass_beside(far, [1], far.extent([1])) == []
    wood = case(glass_mat='wood02_x')
    assert rooms.glass_beside(wood, [1], wood.extent([1])) == []


def test_a_part_whose_own_tree_holds_the_glass_is_not_given_its_glass_twice():
    m = case()
    assert rooms.glass_beside(m, [2], m.extent([2])) == [], 'the glass tree itself is the piece: nothing beside it'
    assert rooms.glass_beside(m, [0], m.extent([0]) or ((0, 10), (0, 9), (0, 4))) == [2]


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
def test_the_museums_display_case_is_made_with_its_glass(tmp_path):
    with open(os.path.join(PROTO, 'rooms.json'), encoding='utf-8') as f:
        row = next(r for r in json.load(f)['rooms'] if r['map'] == 'PewterCity_Museum_1F')
    run = rooms.RoomRun(ROMFS, str(tmp_path / 'out'), PROTO, str(tmp_path / 'work'))
    rooms.make_rooms(run, [row], log=lambda *a: None)
    files = glob.glob(str(tmp_path / 'out' / '**' / '*museum_1f_display_case.glb'), recursive=True)
    assert files, 'the display case piece file'
    raw = open(files[0], 'rb').read()
    mats = json.loads(raw[20:20 + struct.unpack_from('<I', raw, 12)[0]])['materials']
    glass = [m for m in mats if m['name'].startswith('glass')]
    assert glass and all(m.get('alphaMode') == 'BLEND' for m in glass), [(m['name'], m.get('alphaMode')) for m in mats]


if __name__ == '__main__':
    sys.exit(pytest.main([__file__, '-q', '-p', 'no:cacheprovider']))
