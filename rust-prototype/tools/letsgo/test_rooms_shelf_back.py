"""store-counters (5F): a shelf walked round has a back (room_cover.close_back).

A shelf whose back plane is open (the model shows the shelves from the front only) gets one plain back panel in its own material, facing away
from the front, over its whole width and height; a shelf that has its back is left alone, byte for byte."""
import os
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import room_cover  # noqa: E402

NAMES, COMPS = ["POSITION", "NORMAL", "TEXCOORD_0"], [3, 3, 2]


def quad(a, b, c, d, n, uv=(0.25, 0.75)):
    v = [tuple(p) + tuple(n) + uv for p in (a, b, c, d)]
    return [(v[0], v[1], v[2]), (v[0], v[2], v[3])]


def shelf(path, back):
    """A shelf 1 wide, 1.6 high, 0.4 deep, made facing +z: a front board face and a top; the back plane at z=0 only when `back`."""
    tris = quad((0, 0, 0.4), (1, 0, 0.4), (1, 1.6, 0.4), (0, 1.6, 0.4), (0, 0, 1))
    tris += quad((0, 1.6, 0.4), (1, 1.6, 0.4), (1, 1.6, 0), (0, 1.6, 0), (0, 1, 0))
    tris += quad((0, 0, 0.1), (0, 1.6, 0.1), (0, 1.6, 0), (0, 0, 0), (-1, 0, 0))
    if back:
        tris += quad((1, 0, 0), (0, 0, 0), (0, 1.6, 0), (1, 1.6, 0), (0, 0, -1))
    j = {"asset": {"version": "2.0"}, "materials": [{"name": "shelf_wood"}]}
    room_cover._write_glb(path, j, b"", [({"material": 0}, NAMES, COMPS, tris)], "shelf")


class ShelfBack(unittest.TestCase):
    def read(self, path):
        _, _, prims = room_cover._glb_prims(path)
        return [t for p in prims for t in p[4]], prims

    def test_an_open_back_gets_a_plain_panel_of_the_pieces_own_material(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "shelf.glb")
            shelf(path, back=False)
            self.assertLess(room_cover.back_cover(self.read(path)[0]), 0.1)
            before = len(self.read(path)[0])
            self.assertIsNotNone(room_cover.close_back(path))
            tris, prims = self.read(path)
            self.assertEqual(len(tris), before + 2)
            self.assertGreaterEqual(room_cover.back_cover(tris), 0.99)
            self.assertEqual({p[1] for p in prims}, {"shelf_wood"})
            # the panel faces -z at the back plane and spans the piece's width and height
            panel = tris[-2:]
            zs = {round(v[2], 3) for t in panel for v in t}
            xs = sorted({round(v[0], 3) for t in panel for v in t})
            ys = sorted({round(v[1], 3) for t in panel for v in t})
            self.assertEqual((zs, xs, ys), ({0.0}, [0.0, 1.0], [0.0, 1.6]))
            self.assertTrue(all(abs(v[5] + 1) < 1e-6 for t in panel for v in t), "its normals face -z")

    def test_a_shelf_with_its_back_is_left_alone(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "shelf.glb")
            shelf(path, back=True)
            raw = open(path, "rb").read()
            self.assertIsNone(room_cover.close_back(path))
            self.assertEqual(open(path, "rb").read(), raw)

    def test_a_half_height_back_is_not_a_back(self):
        # the Celadon 5F model: its back panel stands over the upper half only
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "shelf.glb")
            shelf(path, back=False)
            tris, prims = self.read(path)
            half = quad((1, 0.8, 0), (0, 0.8, 0), (0, 1.6, 0), (1, 1.6, 0), (0, 0, -1))
            room_cover._write_glb(path, {"asset": {"version": "2.0"}, "materials": [{"name": "shelf_wood"}]}, b"", [({"material": 0}, NAMES, COMPS, tris + half)], "shelf")
            self.assertLess(room_cover.back_cover(self.read(path)[0]), 0.9)
            self.assertIsNotNone(room_cover.close_back(path))


if __name__ == "__main__":
    unittest.main()
