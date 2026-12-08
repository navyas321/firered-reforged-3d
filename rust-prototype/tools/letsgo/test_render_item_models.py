"""Tests of render_item_models: a small coloured model written as a glb is drawn, fitted, shaded and listed.
Run: python -I test_render_item_models.py"""
import json
import os
import struct
import sys
import tempfile
import unittest

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import render_item_models as r


def glb(path, pos, idx, colour):
    pos = np.array(pos, np.float32)
    idx = np.array(idx, np.uint16)
    blob = pos.tobytes() + idx.tobytes()
    blob += b'\0' * (-len(blob) % 4)
    j = {'asset': {'version': '2.0'}, 'scene': 0, 'scenes': [{'nodes': [0]}], 'nodes': [{'mesh': 0, 'name': 'm'}],
         'meshes': [{'primitives': [{'attributes': {'POSITION': 0}, 'indices': 1, 'material': 0}]}],
         'materials': [{'pbrMetallicRoughness': {'baseColorFactor': colour}}],
         'accessors': [{'bufferView': 0, 'componentType': 5126, 'count': len(pos), 'type': 'VEC3'},
                       {'bufferView': 1, 'componentType': 5123, 'count': idx.size, 'type': 'SCALAR'}],
         'bufferViews': [{'buffer': 0, 'byteOffset': 0, 'byteLength': pos.nbytes}, {'buffer': 0, 'byteOffset': pos.nbytes, 'byteLength': idx.nbytes}],
         'buffers': [{'byteLength': len(blob)}]}
    js = json.dumps(j).encode()
    js += b' ' * (-len(js) % 4)
    total = 12 + 8 + len(js) + 8 + len(blob)
    open(path, 'wb').write(b'glTF' + struct.pack('<II', 2, total) + struct.pack('<I', len(js)) + b'JSON' + js + struct.pack('<I', len(blob)) + b'BIN\0' + blob)


CUBE = [(x, y, z) for x in (-1, 1) for y in (-1, 1) for z in (-1, 1)]
CUBE_IDX = [0, 1, 3, 0, 3, 2, 4, 6, 7, 4, 7, 5, 0, 4, 5, 0, 5, 1, 2, 3, 7, 2, 7, 6, 0, 2, 6, 0, 6, 4, 1, 5, 7, 1, 7, 3]


class Render(unittest.TestCase):
    def test_model_is_drawn_centred_in_its_colour_on_a_clear_ground(self):
        with tempfile.TemporaryDirectory() as d:
            p = os.path.join(d, 'cube.glb')
            glb(p, CUBE, CUBE_IDX, [1.0, 0.0, 0.0, 1.0])
            im = np.asarray(r.render(p))
        self.assertEqual(im.shape, (r.SIZE, r.SIZE, 4))
        self.assertEqual(im[0, 0, 3], 0, 'the corner is clear')
        mid = im[r.SIZE // 2, r.SIZE // 2]
        self.assertEqual(mid[3], 255)
        self.assertTrue(mid[0] > 60 and mid[1] == 0 and mid[2] == 0, 'drawn red and shaded: %s' % mid)
        covered = (im[..., 3] > 0).mean()
        self.assertTrue(0.15 < covered < 0.7, 'fitted with a margin: %s' % covered)

    def test_fit_puts_the_bounding_sphere_in_the_unit_disc(self):
        t = np.random.RandomState(1).normal(size=(2000, 3))
        t /= np.linalg.norm(t, axis=1)[:, None]
        c, k = r.fit(t)
        self.assertAlmostEqual(float(np.linalg.norm((t - c) * k, axis=1).max()), 1.0, places=6)

    def test_run_lists_the_pictures_and_keeps_the_2d_listing(self):
        with tempfile.TemporaryDirectory() as d:
            os.makedirs(os.path.join(d, 'models', 'ball_poke'))
            glb(os.path.join(d, 'models', 'ball_poke', 'ball_poke.glb'), CUBE, CUBE_IDX, [0.2, 0.4, 1.0, 1.0])
            os.makedirs(os.path.join(d, 'letsgo_items'))
            json.dump({'items': {'potion': {'file': 'letsgo_items/potion.png'}}, 'size': 128}, open(os.path.join(d, 'letsgo_items', 'items.json'), 'w'))
            listing = r.run(d)
            doc = json.load(open(os.path.join(d, 'letsgo_items', 'items.json')))
            self.assertEqual(list(listing), ['pokeball'])
            self.assertEqual(doc['render'], {'pokeball': 'letsgo_items/render/pokeball.png'})
            self.assertIn('potion', doc['items'])
            self.assertTrue(os.path.exists(os.path.join(d, doc['render']['pokeball'])))


if __name__ == '__main__':
    unittest.main()
