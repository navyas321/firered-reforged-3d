"""import-hot-spots: faster readers of the importer that must give the SAME result as the ones they replace. The old functions are copied here as they were; each
test feeds old and new the same made-up input and asks for equal output (exact float equality, not almost)."""
import json
import math
import os
import random
import struct
import sys
import tempfile
import unittest

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import terrain  # noqa: E402
import world_fit  # noqa: E402
from world_fit import mat_mul, node_matrix  # noqa: E402


def glb_triangles_old(path, materials=False, pictures=False):
    """[(node name path, [(x, y, z) * 3])] for every triangle, in the file's world (no map origin)."""
    b = open(path, 'rb').read()
    n = struct.unpack_from('<I', b, 12)[0]
    j = json.loads(b[20:20 + n])
    bin_start = 20 + n + 8
    def acc(i):
        a = j['accessors'][i]; v = j['bufferViews'][a['bufferView']]
        off = bin_start + v.get('byteOffset', 0) + a.get('byteOffset', 0)
        comp = {'SCALAR': 1, 'VEC3': 3}[a['type']]
        fmt = {5126: 'f', 5125: 'I', 5123: 'H', 5121: 'B'}[a['componentType']]
        size = struct.calcsize(fmt)
        stride = v.get('byteStride', size * comp)
        return [struct.unpack_from('<%d%s' % (comp, fmt), b, off + k * stride) for k in range(a['count'])]
    out = []
    children = {c for nd in j['nodes'] for c in nd.get('children', [])}
    roots = j['scenes'][j.get('scene', 0)]['nodes'] if 'scenes' in j else [i for i in range(len(j['nodes'])) if i not in children]
    stack = [(r, [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]], '') for r in roots]
    while stack:
        i, parent, names = stack.pop()
        nd = j['nodes'][i]
        m = mat_mul(parent, node_matrix(nd))
        names = names + '/' + nd.get('name', '')
        if 'mesh' in nd:
            for p in j['meshes'][nd['mesh']]['primitives']:
                pos = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in acc(p['attributes']['POSITION'])]
                idx = [k[0] for k in acc(p['indices'])] if 'indices' in p else list(range(len(pos)))
                for t in range(0, len(idx) - 2, 3):
                    tri = [pos[idx[t]], pos[idx[t + 1]], pos[idx[t + 2]]]
                    if materials:
                        mat = j['materials'][p['material']].get('name', '') if 'material' in p else ''
                        out.append((names, mat if pictures else mat.split('|')[0], tri))
                    else:
                        out.append((names, tri))
        for c in nd.get('children', []):
            stack.append((c, m, names))
    return out






def cover_old(a, b, c, res, W, H):
    xs = (np.array([a[0], b[0], c[0]]) + 0.5) * res - 0.5
    zs = (np.array([a[2], b[2], c[2]]) + 0.5) * res - 0.5
    x0, x1 = max(0, int(math.floor(xs.min()))), min(W - 1, int(math.ceil(xs.max())))
    z0, z1 = max(0, int(math.floor(zs.min()))), min(H - 1, int(math.ceil(zs.max())))
    if x0 > x1 or z0 > z1:
        return
    d = (zs[1] - zs[2]) * (xs[0] - xs[2]) + (xs[2] - xs[1]) * (zs[0] - zs[2])
    if abs(d) < 1e-9:
        return
    for j in range(z0, z1 + 1):
        for i in range(x0, x1 + 1):
            l1 = ((zs[1] - zs[2]) * (i - xs[2]) + (xs[2] - xs[1]) * (j - zs[2])) / d
            l2 = ((zs[2] - zs[0]) * (i - xs[2]) + (xs[0] - xs[2]) * (j - zs[2])) / d
            l3 = 1 - l1 - l2
            if l1 < -1e-4 or l2 < -1e-4 or l3 < -1e-4:
                continue
            yield j, i, l1 * a[1] + l2 * b[1] + l3 * c[1]


def _glb(nodes, meshes, materials, binary, views, accessors, roots=None):
    j = dict(asset=dict(version='2.0'), nodes=nodes, meshes=meshes, materials=materials, bufferViews=views, accessors=accessors, buffers=[dict(byteLength=len(binary))])
    if roots is not None:
        j['scenes'] = [dict(nodes=roots)]
    js = json.dumps(j).encode()
    js += b' ' * ((4 - len(js) % 4) % 4)
    bn = bytes(binary) + b'\0' * ((4 - len(binary) % 4) % 4)
    return struct.pack('<III', 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(bn)) + struct.pack('<II', len(js), 0x4E4F534A) + js + struct.pack('<II', len(bn), 0x004E4942) + bn


class GlbTrianglesSame(unittest.TestCase):
    def made(self, folder, seed, strided, short_indices):
        rng = random.Random(seed)
        binary = bytearray()
        views, accessors, meshes = [], [], []
        for m in range(2):
            n = 9 + m * 3
            pts = [(rng.uniform(-30, 30), rng.uniform(-5, 20), rng.uniform(-30, 30)) for _ in range(n)]
            if strided:
                data = b''.join(struct.pack('<3f', *p) + b'\0' * 4 for p in pts)
                views.append(dict(buffer=0, byteOffset=len(binary), byteLength=len(data), byteStride=16))
            else:
                data = b''.join(struct.pack('<3f', *p) for p in pts)
                views.append(dict(buffer=0, byteOffset=len(binary), byteLength=len(data)))
            binary += data
            accessors.append(dict(bufferView=len(views) - 1, componentType=5126, count=n, type='VEC3'))
            pos = len(accessors) - 1
            idx = [rng.randrange(n) for _ in range(3 * (n - 2))]
            fmt, ct = ('<%dH', 5123) if short_indices else ('<%dI', 5125)
            data = struct.pack(fmt % len(idx), *idx)
            while len(binary) % 4:
                binary.append(0)
            views.append(dict(buffer=0, byteOffset=len(binary), byteLength=len(data)))
            binary += data
            accessors.append(dict(bufferView=len(views) - 1, componentType=ct, count=len(idx), type='SCALAR'))
            prim = dict(attributes=dict(POSITION=pos), indices=len(accessors) - 1, material=m)
            if m == 1:
                del prim['indices']
                accessors[pos]['count'] = n - n % 3
            meshes.append(dict(primitives=[prim]))
            while len(binary) % 4:
                binary.append(0)
        nodes = [dict(name='root', children=[1, 2], translation=[1.5, -2.25, 3.125], rotation=[0.1, 0.7, 0.2, 0.67], scale=[1.5, 0.75, 2.0]),
                 dict(name='a', mesh=0, matrix=[1.1, 0, 0, 0, 0, 0.9, 0.3, 0, 0, -0.3, 0.9, 0, 4.5, 1.0, -6.25, 1]),
                 dict(name='b', mesh=1, translation=[0.3, 0.1, 0.2], children=[3]),
                 dict(name='c', mesh=0, scale=[2, 2, 2])]
        path = os.path.join(folder, 'm%d.glb' % seed)
        open(path, 'wb').write(_glb(nodes, meshes, [dict(name='grass01_com|grass01_com'), dict(name='cliff04_com_soil09_com|soil09_com')], binary, views, accessors, roots=[0] if seed % 2 else None))
        return path

    def test_old_and_new_give_the_same_triangles_to_the_last_bit(self):
        folder = tempfile.mkdtemp()
        for seed in range(6):
            path = self.made(folder, seed, strided=seed % 3 == 0, short_indices=seed % 2 == 0)
            for materials in (False, True):
                for pictures in (False, True):
                    a = glb_triangles_old(path, materials=materials, pictures=pictures)
                    b = world_fit.glb_triangles(path, materials=materials, pictures=pictures)
                    self.assertTrue(len(a) > 5)
                    self.assertEqual(a, b)
                    self.assertTrue(all(type(c) is float for _, *r in b for t in r[-1:] for v in t for c in v))


class GlbTrianglesKept(unittest.TestCase):
    def two_files(self):
        folder = tempfile.mkdtemp()
        a = GlbTrianglesSame().made(folder, 1, False, True)
        b = GlbTrianglesSame().made(folder, 2, False, True)
        return a, b

    def age(self, path, seconds=100):
        t = os.stat(path).st_mtime - seconds
        os.utime(path, (t, t))

    def test_a_rewritten_file_is_read_again_and_gives_its_new_triangles(self):
        a, b = self.two_files()
        self.age(a)
        first = world_fit.glb_triangles(a, materials=True)
        before = world_fit.PARSES
        world_fit.glb_triangles(a, materials=True)
        self.assertEqual(world_fit.PARSES, before, 'an old file is parsed once')
        data = open(b, 'rb').read()
        open(a, 'wb').write(data)                       # the pass rewrites the file (another size)
        again = world_fit.glb_triangles(a, materials=True)
        self.assertEqual(again, glb_triangles_old(b, materials=True))
        self.assertNotEqual(again, first)
        # rewritten with the SAME size, the file time set back to the old one is not a case a pass makes; the same size with a new time is
        t = os.stat(a).st_mtime - 50
        os.utime(a, (t, t))
        open(a, 'wb').write(open(b, 'rb').read())
        self.assertEqual(world_fit.glb_triangles(a, materials=True), glb_triangles_old(b, materials=True))

    def test_a_file_written_moments_ago_is_never_kept(self):
        a, b = self.two_files()
        world_fit.glb_triangles(a)
        before = world_fit.PARSES
        world_fit.glb_triangles(a)
        self.assertEqual(world_fit.PARSES, before + 1, 'two writes can share a file time: a young file is read every time')
        open(a, 'wb').write(open(b, 'rb').read())
        self.assertEqual(world_fit.glb_triangles(a), glb_triangles_old(b))

    def test_the_list_given_out_is_the_callers(self):
        a, _ = self.two_files()
        self.age(a)
        x = world_fit.glb_triangles(a)
        n = len(x)
        x.append('junk')
        x.sort(key=str)
        self.assertEqual(len(world_fit.glb_triangles(a)), n)

    def test_the_two_flags_are_two_entries(self):
        a, _ = self.two_files()
        self.age(a)
        self.assertEqual(world_fit.glb_triangles(a, materials=True, pictures=True), glb_triangles_old(a, materials=True, pictures=True))
        self.assertEqual(world_fit.glb_triangles(a), glb_triangles_old(a))
        self.assertEqual(world_fit.glb_triangles(a, materials=True), glb_triangles_old(a, materials=True))


class CutSubmergedSame(unittest.TestCase):
    def test_a_wall_in_the_pond_goes_a_flat_face_stays_and_only_the_wall_reads_its_cells(self):
        import area_rules
        import wet_rules
        pts = [(0, 0, 0), (1, 0, 0), (0, 0, 1),            # a flat face
               (0.2, 0.0, 0.2), (0.8, 0.0, 0.2), (0.5, 0.1, 0.2),    # a wall (steep: normal y near 0): in the pond
               (5.0, 0.0, 0.2), (5.8, 0.0, 0.2), (5.5, 0.1, 0.2)]   # a wall on land
        binary = b''.join(struct.pack('<3f', *p) for p in pts) + b''.join(struct.pack('<H', k) for k in range(9)) + b'\0\0'
        views = [dict(buffer=0, byteOffset=0, byteLength=12 * 9), dict(buffer=0, byteOffset=12 * 9, byteLength=18)]
        accessors = [dict(bufferView=0, componentType=5126, count=9, type='VEC3'), dict(bufferView=1, componentType=5123, count=9, type='SCALAR')]
        folder = tempfile.mkdtemp()
        path = os.path.join(folder, 'p.glb')
        open(path, 'wb').write(_glb([dict(name='n', mesh=0)], [dict(primitives=[dict(attributes=dict(POSITION=0), indices=1, material=0)])],
                                    [dict(name='cliff04_com|cliff04_com')], binary, views, accessors, roots=[0]))
        calls = []
        real = area_rules.cell_of
        area_rules.cell_of = lambda x, z: (calls.append(1), real(x, z))[1]
        try:
            dropped = wet_rules.cut_submerged(path, {(0, 0): 0.0, (1, 0): 0.0, (0, 1): 0.0, (1, 1): 0.0})
        finally:
            area_rules.cell_of = real
        self.assertEqual(dropped, 1)
        self.assertEqual(len(calls), 54, 'two steep faces read their 27 corner cells each; the flat face reads none (it was 81)')
        self.assertEqual(len(world_fit.glb_triangles(path)), 2)


class CoverSame(unittest.TestCase):
    def test_old_and_new_cover_the_same_samples_with_the_same_heights(self):
        rng = random.Random(7)
        seen = 0
        for _ in range(400):
            tri = [(rng.uniform(-3, 40), rng.uniform(-2, 12), rng.uniform(-3, 40)) for _ in range(3)]
            if rng.random() < 0.1:
                tri[2] = tri[0]                       # a sliver of no area
            if rng.random() < 0.2:
                tri = [(round(x * 4) / 4, y, round(z * 4) / 4) for x, y, z in tri]
            res = rng.choice([1, 2, 4])
            old = list(cover_old(*tri, res, 30 * res, 30 * res))
            new = list(terrain.cover(*tri, res, 30 * res, 30 * res))
            self.assertEqual(old, new)
            seen += len(old)
        self.assertTrue(seen > 1000)


if __name__ == '__main__':
    unittest.main()
