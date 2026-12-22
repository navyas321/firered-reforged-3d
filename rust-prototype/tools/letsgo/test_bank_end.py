"""pallet-bank-end: the bank's end piece matched to the lip and its toe squared (bank_end.py) on a made-up piece. No game files."""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bank_end as be  # noqa: E402


def end_piece():
    """Pallet's block05_area02 as read from the made file: x 4.14 to 5.14, z 15.04 to 15.44, top 0.35, the toe going from x 4.96 (z 15.08) to 5.14 (z 15.44)."""
    return [[(4.14, 0.35, 15.04), (4.14, 0.35, 15.44), (4.96, 0.35, 15.08)], [(4.96, 0.35, 15.08), (4.14, 0.35, 15.44), (5.14, 0.35, 15.44)],
            [(4.14, 0.0, 15.04), (4.96, 0.0, 15.08), (4.14, 0.0, 15.44)]]


class BankEnd(unittest.TestCase):
    def test_the_top_is_raised_to_a_lip_a_step_over_it_and_the_toe_is_squared(self):
        out = be.square_toe(end_piece(), 0.5)
        tops = {v[1] for t in out for v in t if v[1] > 0.3}
        self.assertEqual(tops, {0.5}, 'the cap top matched to the lip')
        self.assertEqual(min(v[1] for t in out for v in t), 0.0, 'the foot stays where it was')
        self.assertEqual({v[0] for t in out for v in t if v[2] == 15.08}, {5.14}, 'the toe is one line, not a diagonal')

    def test_a_lip_far_over_it_or_none_over_it_is_left_alone_for_the_height(self):
        self.assertEqual({v[1] for t in be.square_toe(end_piece(), 0.9) for v in t if v[1] > 0.3}, {0.35}, 'a 0.55 step is no lip to match')
        self.assertEqual({v[1] for t in be.square_toe(end_piece(), 0.35) for v in t if v[1] > 0.3}, {0.35})

    def test_nothing_else_moves(self):
        before, after = end_piece(), be.square_toe(end_piece(), 0.5)
        self.assertEqual(len(before), len(after))
        self.assertEqual([(v[0], v[2]) for t in before for v in t if v[0] == 4.14], [(v[0], v[2]) for t in after for v in t if v[0] == 4.14], 'the far end keeps its place')


# --- the glb edit: bytes in, bytes out, on a made-up file with a corner the end piece shares with its neighbour ---
import json  # noqa: E402
import struct  # noqa: E402


def rim_glb():
    """A neighbour piece (x 3.14 to 4.14) and the end piece (x 4.14 to 4.96, top 0.35, toe from x 4.79 to 4.96) of one material, sharing the corner vertices at x 4.14,
    in raw hundredths under a node scale of 0.01; a normal for every vertex."""
    pts = [(3.14, 0.35, 15.14), (4.14, 0.35, 15.14), (3.14, 0.35, 15.19), (4.14, 0.35, 15.19),      # 0-3: the neighbour's cap and the shared corner (1, 3)
           (4.79, 0.35, 15.14), (4.79, 0.35, 15.19), (4.96, 0.35, 15.17), (4.96, 0.0, 15.13)]      # 4-7: the end piece's cap, its toe, a foot
    raw = [(x * 100, y * 100, z * 100) for x, y, z in pts]
    idx = [0, 1, 2, 2, 1, 3,      # neighbour: two triangles
           1, 4, 3, 3, 4, 5, 4, 6, 5, 4, 7, 6]      # end piece: the cap and the toe
    binary = bytearray()
    views, accessors = [], []

    def add(data, count, kind, comp):
        views.append(dict(buffer=0, byteOffset=len(binary), byteLength=len(data)))
        binary.extend(data)
        accessors.append(dict(bufferView=len(views) - 1, componentType=comp, count=count, type=kind))
        return len(accessors) - 1
    pos = add(b''.join(struct.pack('<3f', *p) for p in raw), len(raw), 'VEC3', 5126)
    nor = add(b''.join(struct.pack('<3f', 0, 1, 0) for _ in raw), len(raw), 'VEC3', 5126)
    ind = add(struct.pack('<%dH' % len(idx), *idx), len(idx), 'SCALAR', 5123)
    j = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(mesh=0, scale=[0.01, 0.01, 0.01])], buffers=[dict(byteLength=len(binary))], bufferViews=views,
             accessors=accessors, materials=[dict(name='block05_area02|x')], meshes=[dict(primitives=[dict(attributes={'POSITION': pos, 'NORMAL': nor}, indices=ind, material=0)])])
    js = json.dumps(j, separators=(',', ':')).encode()
    js += b' ' * (-len(js) % 4)
    body = struct.pack('<I4s', len(js), b'JSON') + js + struct.pack('<I4s', len(binary), b'BIN\0') + bytes(binary)
    return b'glTF' + struct.pack('<II', 2, 12 + len(body)) + body


def read_world(glb):
    n = struct.unpack_from('<I', glb, 12)[0]
    j = json.loads(glb[20:20 + n])
    size = struct.unpack_from('<I', glb, 20 + n)[0]
    b = glb[28 + n:28 + n + size]
    prim = j['meshes'][0]['primitives'][0]

    def acc(i, fmt, k):
        a = j['accessors'][i]
        v = j['bufferViews'][a['bufferView']]
        return list(struct.iter_unpack('<' + fmt, b[v['byteOffset']:v['byteOffset'] + a['count'] * struct.calcsize('<' + fmt)])) if k else None
    pos = [tuple(c * 0.01 for c in p) for p in acc(prim['attributes']['POSITION'], '3f', 1)]
    nor = acc(prim['attributes']['NORMAL'], '3f', 1)
    ia = j['accessors'][prim['indices']]
    idx = [i[0] for i in acc(prim['indices'], 'I' if ia['componentType'] == 5125 else 'H', 1)]
    return pos, nor, idx


class BankEndGlb(unittest.TestCase):
    BOX = (4.1, 5.0, 14.95, 15.35)

    def test_the_end_piece_is_raised_and_squared_on_copies_and_the_neighbours_corner_stays(self):
        before = rim_glb()
        after = be.square_glb(before, 'block05_area02', self.BOX, 0, 0.5)
        self.assertNotEqual(before, after)
        pos0, nor0, idx0 = read_world(before)
        pos1, nor1, idx1 = read_world(after)
        self.assertEqual(idx1[:6], idx0[:6], 'the neighbour keeps its own vertices')
        for k in set(idx0[:6]):
            self.assertAlmostEqual(pos1[k][1], pos0[k][1], places=5, msg='the neighbour stays at 0.35, its shared corner too')
        end = idx1[6:]
        self.assertTrue(all(k >= len(pos0) for k in end), 'the end piece stands on copies')
        self.assertEqual(len(nor1), len(pos1), 'every copy has its normal')
        tops = {round(pos1[k][1], 3) for k in end if pos1[k][1] > 0.3}
        self.assertEqual(tops, {0.5}, 'the cap is at the lip')
        self.assertEqual({round(pos1[k][0], 3) for k in end if abs(pos1[k][2] - 15.19) < 0.02 and pos1[k][0] > 4.6}, {4.96}, 'the toe is one line')

    def test_a_file_with_no_triangle_in_the_box_is_returned_as_it_is(self):
        glb = rim_glb()
        self.assertIs(be.square_glb(glb, 'block05_area02', (20, 21, 20, 21), 0, 0.5), glb)
        self.assertIs(be.square_glb(glb, 'cliff01_com', self.BOX, 0, 0.5), glb)


if __name__ == '__main__':
    unittest.main()
