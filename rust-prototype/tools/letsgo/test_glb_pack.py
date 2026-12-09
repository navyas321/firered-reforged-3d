"""find-gf2glb-memory-peak: GLB packs each accessor straight into a typed array and writes its pieces into the file without joining
them, and the file is byte for byte the file the old way wrote (struct.pack of every value, one buffer copied into the file).
bntx.export skips only a picture in a format it does not read: any other error (a MemoryError) stops it."""
import itertools
import json
import re
import os
import struct
import sys
import tempfile

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bntx, gf2glb, mips  # noqa: E402


class OldGLB(gf2glb.GLB):
    """The GLB of before the fix (view, acc and save as they were), to compare bytes with."""
    def __init__(self):
        super().__init__()
        self.bin = bytearray()

    def view(self, b, target=None):
        while len(self.bin) % 4: self.bin.append(0)
        v = dict(buffer=0, byteOffset=len(self.bin), byteLength=len(b))
        if target: v['target'] = target
        self.bin += b
        self.j['bufferViews'].append(v)
        return len(self.j['bufferViews']) - 1

    def acc(self, vals, kind, comp=5126, target=34962, minmax=False):
        width = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}[kind]
        ch = {5126: 'f', 5125: 'I'}[comp]
        flat = list(itertools.chain.from_iterable(vals)) if width > 1 else list(vals)
        a = dict(bufferView=self.view(struct.pack('<%d%s' % (len(flat), ch), *flat), target),
                 componentType=comp, count=len(vals), type=kind)
        if minmax:
            rows = vals if width > 1 else [(v,) for v in vals]
            a['min'] = [min(c) for c in zip(*rows)] if rows else []
            a['max'] = [max(c) for c in zip(*rows)] if rows else []
        self.j['accessors'].append(a)
        return len(self.j['accessors']) - 1

    def save(self, path):
        # as next/0.17.0 wrote it after #793 (scenery-textures-decoded): the used textures only, the light ramps clamped, one buffer
        self.keep_used_textures()
        mips.clamp_ramps(self.j)
        while len(self.bin) % 4: self.bin.append(0)
        self.j['buffers'] = [dict(byteLength=len(self.bin))]
        js = json.dumps(self.j, separators=(',', ':')).encode()
        js += b' ' * ((4 - len(js) % 4) % 4)
        out = struct.pack('<III', 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(self.bin))
        out += struct.pack('<II', len(js), 0x4E4F534A) + js + struct.pack('<II', len(self.bin), 0x004E4942) + self.bin
        open(path, 'wb').write(out)


def fill(g, image):
    """The calls convert makes, with values that round to float32 in every way (and a -0.0, a tie for the smallest), and an odd-sized view."""
    pos = [(0.1 * i, -0.0 if i == 3 else -1e-7 * i, 1e30 / (i + 1)) for i in range(50)]
    g.acc(pos, 'VEC3', minmax=True)
    g.acc([(1 / 3, 2 / 3, 0.5, 1.0)] * 7, 'VEC4')
    g.acc([(0.0, 0.0)], 'VEC2')
    g.acc([], 'VEC2', minmax=True)
    g.view(image)                        # a picture: 5 bytes, so the next view is padded
    g.acc([0, 1, 2, 4294967295, 7], 'SCALAR', comp=5125, target=34963)
    g.acc([0.25, -3.5], 'SCALAR', target=None, minmax=True)
    g.view(bytearray(b'\x01\x02\x03'), 34962)


def test_the_file_is_the_bytes_the_old_glb_wrote():
    d = tempfile.mkdtemp()
    outs = []
    for cls in (OldGLB, gf2glb.GLB):
        g = cls()
        fill(g, b'\x89PNG\x00')
        path = os.path.join(d, cls.__name__ + '.glb')
        g.save(path)
        outs.append(open(path, 'rb').read())
    assert outs[0] == outs[1]


def test_a_picture_with_its_mip_chain_and_a_clamped_ramp_are_the_bytes_the_one_buffer_wrote():
    """#793 x #759: a picture goes in as a KTX2 file with its whole mip chain (mips.picture through view) and a light ramp's sampler is
    clamped at save (mips.clamp_ramps): written as pieces, the file is the one #793's single buffer wrote, byte for byte."""
    from PIL import Image
    d = tempfile.mkdtemp()
    pictures = []
    for name, size in (('base_col', (16, 8)), ('ramp_lym', (32, 4)), ('unused', (8, 8))):
        im = Image.new('RGBA', size)
        im.putdata([((x * 37 + y * 11) % 256, (x * 5) % 256, (y * 70) % 256, 255 - x) for y in range(size[1]) for x in range(size[0])])
        pictures.append(os.path.join(d, name + '.png'))
        im.save(pictures[-1])
    outs = []
    for cls in (OldGLB, gf2glb.GLB):
        g = cls()
        fill(g, b'\x89PNG\x00')
        base, ramp, _ = (g.image(p) for p in pictures)
        g.j['materials'].append(dict(name='lit', pbrMetallicRoughness=dict(baseColorTexture=dict(index=base)),
                                     extras=dict(lg=dict(kind=3, tex=[base, ramp, -1, -1, -1]))))      # kind 3: slot 1 is a light ramp
        path = os.path.join(d, cls.__name__ + '.glb')
        g.save(path)
        outs.append(open(path, 'rb').read())
    assert outs[0] == outs[1]
    data = outs[1]
    n = struct.unpack_from('<I', data, 12)[0]
    j = json.loads(data[20:20 + n])
    binary = data[28 + n:]
    assert [im['mimeType'] for im in j['images']] == [mips.MIME] * 3 and len(j['textures']) == 2, 'every picture as KTX2; the two used textures'
    for im in j['images']:
        v = j['bufferViews'][im['bufferView']]
        assert mips.is_ktx2(binary[v['byteOffset']:v['byteOffset'] + v['byteLength']]), im['name']
    v = j['bufferViews'][j['images'][0]['bufferView']]
    assert [lv.shape[:2] for lv in mips.levels_of(binary[v['byteOffset']:v['byteOffset'] + v['byteLength']])] == [(8, 16), (4, 8), (2, 4), (1, 2), (1, 1)], 'the whole chain'
    ramp_tex = j['textures'][j['materials'][0]['extras']['lg']['tex'][1]]
    assert j['samplers'][ramp_tex['sampler']]['wrapS'] == mips.CLAMP_TO_EDGE == j['samplers'][ramp_tex['sampler']]['wrapT']


def test_a_view_given_a_bytearray_keeps_what_it_was_given():
    g = gf2glb.GLB()
    b = bytearray(b'abcd')
    g.view(b)
    b[:] = b'wxyz'
    path = os.path.join(tempfile.mkdtemp(), 'a.glb')
    g.save(path)
    assert open(path, 'rb').read().endswith(b'abcd')


def made_up_model():
    """Two groups on one mesh and one on another; vertices of a normal (half floats), a position (floats) and a colour (bytes)."""
    import random
    rnd = random.Random(7)

    def mesh(n):
        data = b''.join(struct.pack('<3e3f4B', *[rnd.uniform(-1, 1) for _ in range(3)], *[rnd.uniform(-500, 500) for _ in range(3)],
                                    *[rnd.randrange(256) for _ in range(4)]) for _ in range(n))
        faces = [k for t in range(n - 2) for k in (t, t + 1, t + 2)]
        return dict(attrs=[dict(type=1, fmt=1, count=3), dict(type=0, fmt=0, count=3), dict(type=7, fmt=3, count=4)], data=data,
                    polys=[dict(material=0, faces=faces[: len(faces) // 2]), dict(material=1, faces=faces[len(faces) // 2:])])
    return dict(meshes=[mesh(40), mesh(9)], groups=[dict(bone=0, mesh=0), dict(bone=1, mesh=0), dict(bone=1, mesh=1)],
                materials=[dict(name='ground'), dict(name='house_wall')],
                bones=[dict(name='root', parent=-1), dict(name='town', parent=0)])


def test_positions_read_alone_are_the_whole_decode_s_and_shared_parts_are_the_same():
    import area_rules, world_fit
    m = made_up_model()
    for mesh in m['meshes']:
        assert gf2glb.decode_positions(mesh) == (gf2glb.decode_vertices(mesh)[0], gf2glb.decode_vertices(mesh)[1][0])
    root = (-8.86, 0.09, 0.01)
    placed = world_fit.Placed(m, root, gf2glb.decode_positions)
    assert world_fit.parts(m, root, gf2glb.decode_vertices, placed) == world_fit.parts(m, root, gf2glb.decode_vertices)
    assert area_rules.model_parts(m, root, False, gf2glb.decode_vertices, placed) == area_rules.model_parts(m, root, False, gf2glb.decode_vertices)


def test_bntx_export_skips_only_a_format_it_does_not_read(monkeypatch, capsys):
    unread = dict(name='odd', fmt=0x7701, w=1, h=1, block_h=1, data=b'')
    monkeypatch.setattr(bntx, 'textures', lambda d: iter([unread]))
    assert bntx.export(b'', tempfile.mkdtemp()) == []
    assert capsys.readouterr().out == '  skip odd 0x7701 unsupported format 0x7701' + chr(10), 'the skip is said, with why'

    def out_of_memory(t):
        raise MemoryError()
    good = dict(name='sea04_com', fmt=0x1a06, w=4, h=4, block_h=1, data=bytes(8))
    monkeypatch.setattr(bntx, 'textures', lambda d: iter([good]))
    monkeypatch.setattr(bntx, 'to_image', out_of_memory)
    with pytest.raises(MemoryError):
        bntx.export(b'', tempfile.mkdtemp())


def test_a_value_past_float32_or_not_finite_stops_the_accessor_by_name():
    """array('f') would store 1e39 as inf (struct.pack('<f') raised OverflowError) and an inf or nan as it is: every float32 accessor
    value must be finite, and the first that is not is named with what it was."""
    g = gf2glb.GLB()
    g.acc([(1.0, 2.0, 3.0), (-4.5, 0.0, 1e38)], 'VEC3', minmax=True)
    for bad, shown in ((1e39, '1e+39'), (float('inf'), 'inf'), (float('nan'), 'nan')):
        with pytest.raises(OverflowError, match='value 4 of a VEC3 accessor ' + re.escape('(%s)' % shown) + ' is not a finite float32'):
            gf2glb.GLB().acc([(1.0, 2.0, 3.0), (0.0, bad, 0.0)], 'VEC3')
    with pytest.raises(OverflowError, match=r'value 1 of a SCALAR accessor \(-1e\+39\)'):
        gf2glb.GLB().acc([0.5, -1e39], 'SCALAR')
    # Indices (5125) are not floats: they are left to array('I') as before.
    gf2glb.GLB().acc([0, 1, 2], 'SCALAR', comp=5125, target=34963)
