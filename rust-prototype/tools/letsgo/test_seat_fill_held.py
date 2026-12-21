"""Import clock 1.3.1: a thing a map places on many cells (Viridian Forest's trees) was opened, parsed and its triangles listed again for every cell by
`standing_glb.seat_fill`. With the map's `held` dict the file is opened once and what the mesh says by itself is made once; the seat and the file written for each
cell are the same, and the held file is never changed. Made-up thing, no game files."""
import os
import struct
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import standing_glb  # noqa: E402
import terrain  # noqa: E402

TRUNK = 'area02_tree2_tree_miki|stem01_com'
ROCK = 'rock01_com_grass01_com|rock01_com'


def thing(folder):
    """A tree with its foot at (0, 0), a boulder, and a second tree at x 1."""
    pos = [(0.0, 0.0, 0.0), (0.2, 0.0, 0.0), (0.0, 2.0, 0.0), (0.2, 0.0, 0.0), (0.2, 2.0, 0.0), (0.0, 2.0, 0.0),
           (1.0, 0.0, 0.0), (1.2, 0.0, 0.0), (1.0, 2.0, 0.0), (-0.2, 0.0, 0.2), (0.3, 0.0, 0.2), (0.0, 0.6, 0.2)]
    pb = b''.join(struct.pack('<3f', *v) for v in pos)
    ib = struct.pack('<9I', *range(9)) + struct.pack('<3I', 9, 10, 11)
    j = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(name='g', mesh=0)],
             meshes=[dict(primitives=[dict(attributes=dict(POSITION=0), indices=1, material=0), dict(attributes=dict(POSITION=0), indices=2, material=1)])],
             materials=[dict(name=TRUNK, extras=dict(lg=dict(shader='FieldObjectShader'))), dict(name=ROCK, extras=dict(lg=dict(shader='FieldObjectShader')))],
             accessors=[dict(bufferView=0, componentType=5126, count=len(pos), type='VEC3', min=[0, 0, 0], max=[1.2, 2, 0.2]),
                        dict(bufferView=1, componentType=5125, count=9, type='SCALAR'), dict(bufferView=2, componentType=5125, count=3, type='SCALAR')],
             bufferViews=[dict(buffer=0, byteOffset=0, byteLength=len(pb)), dict(buffer=0, byteOffset=len(pb), byteLength=36),
                          dict(buffer=0, byteOffset=len(pb) + 36, byteLength=12)],
             buffers=[dict(byteLength=len(pb) + len(ib))])
    g = standing_glb.Glb.__new__(standing_glb.Glb)
    g.j, g.bin, g.shader_of = j, bytearray(pb + ib), {}
    path = os.path.join(folder, 'thing.glb')
    g.save(path)
    return path


def bumpy():
    grid = [[0.0 if x >= 25 or (x * 3 + z) % 4 == 0 else 0.05 * ((x * 7 + z * 5) % 9) for x in range(40)] for z in range(12)]
    return lambda x, z: terrain.sample(1, grid, x, z)


POINTS = [(2.6, 3.0, 1.0, 1.0), (5.0, 5.0, 1.0, 1.0), (7.3, 4.0, 0.8, 1.0), (9.0, 2.0, 1.0, 1.5), (4.0, 3.0, 1.2, 1.0), (12.5, 6.0, 1.0, 1.0), (3.0, 9.0, 1.0, 1.0), (30.0, 5.0, 1.0, 1.0), (33.0, 7.0, 0.9, 1.0)]


def run(held):
    folder = tempfile.mkdtemp()
    path = thing(folder)
    ground = bumpy()
    out = []
    for n, pt in enumerate(POINTS * 2):      # (every cell twice: the second asks the same cell again)
        got, y = standing_glb.seat_fill(path, pt, ground, os.path.join(folder, 'at_%d.glb' % n), held=held)
        out.append((os.path.basename(got), y, open(got, 'rb').read()))
    return out, path


def test_every_cells_seat_and_file_are_the_same_with_the_file_held():
    plain, _ = run(None)
    held = {}
    got, path = run(held)
    assert [(a, b, c) for a, b, c in got] == [(a, b, c) for a, b, c in plain]
    assert any(name != 'thing.glb' for name, _, _ in plain) and any(name == 'thing.glb' for name, _, _ in plain), 'some cells move pieces, some do not'
    fresh = standing_glb.Glb(path)
    shared = held[path]
    assert shared.j['accessors'] == fresh.j['accessors'] and bytes(shared.bin) == bytes(fresh.bin), 'the held file is never changed'


def test_the_file_is_opened_once_for_all_cells():
    opened = []
    real = standing_glb.Glb.__init__

    def counting(self, path):
        opened.append(path)
        real(self, path)
    standing_glb.Glb.__init__ = counting
    try:
        run(None)
        many = len(opened)
        opened.clear()
        run({})
    finally:
        standing_glb.Glb.__init__ = real
    assert many == 2 * len(POINTS) and len(opened) == 1, (many, len(opened))
