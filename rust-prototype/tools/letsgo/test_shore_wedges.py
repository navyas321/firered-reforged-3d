"""BUG-2c5fff1e (Route 21): a grass slab of three by two cells in open sea, and a model ground that reaches past it in the bank's own material: what
hangs over the sea is cut at the bank, the slab's ground stays whole, a plank over the water stays. Made-up files."""
import os
import tempfile

import gf2glb
import one_sea_files
import world_fit


def glb(path, quads):
    """One flat quad (x0, x1, z0, z1, y) a (material name, ...) pair."""
    g = gf2glb.GLB()
    prims = []
    for name, (x0, x1, z0, z1, y) in quads:
        mi = g.material(name, None, False, False, color=(0.5, 0.5, 0.5, 1.0))
        pos = [(x0, y, z0), (x0, y, z1), (x1, y, z1), (x1, y, z0)]
        attrs = dict(POSITION=g.acc(pos, 'VEC3', minmax=True), TEXCOORD_0=g.acc([(p[0], p[2]) for p in pos], 'VEC2'))
        prims.append(dict(attributes=attrs, indices=g.acc([0, 1, 2, 0, 2, 3], 'SCALAR', comp=5125, target=34963), material=mi, mode=4))
    g.j['meshes'].append(dict(primitives=prims))
    g.j['nodes'].append(dict(name='n', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    g.save(path)


def area(tris, inside=None):
    total = 0.0
    for t in tris:
        (ax, az), (bx, bz), (cx, cz) = [(p[0], p[2]) for p in t]
        total += abs((bx - ax) * (cz - az) - (cx - ax) * (bz - az)) / 2
    return total


def test_the_ground_in_the_banks_material_ends_where_the_bank_stands():
    out = tempfile.mkdtemp()
    path = os.path.join(out, 't_0.glb')
    # the slab: cells x 2..4, z 2..3, so it spans x 1.5..4.5 and z 1.5..3.5; the sand reaches 0.36 past its west edge
    glb(path, [('bank_sand|p', (1.14, 4.5, 1.5, 3.5, 0.0)), ('plank|p', (0.0, 1.5, 2.0, 3.0, 0.0))])
    wet = {(x, z) for x in range(7) for z in range(6) if not (2 <= x <= 4 and 2 <= z <= 3)}
    assert one_sea_files.trim_shore(path, wet, {'bank_sand'}) > 0
    tris = {}
    for _, m, t in world_fit.glb_triangles(path, materials=True):
        tris.setdefault(m.split('|')[0], []).append(t)
    assert min(p[0] for t in tris['bank_sand'] for p in t) >= 1.5 - 1e-5
    assert abs(area(tris['bank_sand']) - 6.0) < 1e-4, 'the slab of three by two cells stays whole'
    assert abs(area(tris['plank']) - 1.5) < 1e-4, 'a plank over the water is no bank'


def test_a_side_and_a_file_with_nothing_over_the_sea_are_not_written():
    out = tempfile.mkdtemp()
    path = os.path.join(out, 't_0.glb')
    glb(path, [('bank_sand|p', (1.5, 4.5, 1.5, 3.5, 0.0))])
    before = open(path, 'rb').read()
    wet = {(x, z) for x in range(7) for z in range(6) if not (2 <= x <= 4 and 2 <= z <= 3)}
    assert one_sea_files.trim_shore(path, wet, {'bank_sand'}) == 0
    assert open(path, 'rb').read() == before
