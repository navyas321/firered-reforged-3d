"""A rock face the importer re-dresses as ground (its top, `flat`) is ground like any other to the lay pass: it takes the walked height over a laid
sample. Left out, the sample was taken from the cut and the rock kept the model's own height, up to LAY_FAR off the walk (route 22: 2483 samples to
lay, 80 pieces laid)."""
import json
import struct
from fractions import Fraction

import gf2glb

ROCK = 'cliff01_com_grass01_com'


def made():
    """One level quad (x, z in 0..4) of a cliff's top at height 2, its normals up."""
    pts = [(0.0, 2.0, 0.0), (0.0, 2.0, 4.0), (4.0, 2.0, 0.0), (4.0, 2.0, 4.0)]
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=7, fmt=3, count=4)]
    data = b''.join(struct.pack('<3f3f2f4B', *p, 0.0, 1.0, 0.0, p[0] / 4, p[2] / 4, 0, 0, 0, 255) for p in pts)
    mesh = dict(attrs=attrs, data=data, polys=[dict(material=0, faces=[0, 1, 2, 2, 1, 3])])
    mat = dict(name=ROCK, shader='FieldCliffShader01', switches={}, values={}, textures=[], samplers=[], colors={}, maps=[])
    bone = dict(name='x', parent=-1, trans=(0.0, 0.0, 0.0), rot=(0.0, 0.0, 0.0), scale=(1.0, 1.0, 1.0))
    return dict(groups=[dict(mesh=0, bone=0)], meshes=[mesh], materials=[mat], bones=[bone], textures=[], shaders=[])


def drawn(tmp_path, monkeypatch, **how):
    """convert to its end; every drawn corner (x, y, z)."""
    m = made()
    monkeypatch.setattr(gf2glb.gfbmdl, 'load', lambda *_: m)
    src = tmp_path / 'm.gfbmdl'
    src.write_bytes(b'a made cliff top')
    out = str(tmp_path / 'out.glb')
    gf2glb.convert(str(src), str(tmp_path), out, **how)
    b = open(out, 'rb').read()
    n = struct.unpack('<I', b[12:16])[0]
    j, binary = json.loads(b[20:20 + n]), b[28 + n:]
    got = []
    for mesh in j['meshes']:
        for p in mesh['primitives']:
            def rows(ai, fmt, size):
                a = j['accessors'][ai]
                view = j['bufferViews'][a['bufferView']]
                at = view.get('byteOffset', 0) + a.get('byteOffset', 0)
                return [struct.unpack_from(fmt, binary, at + k * size) for k in range(a['count'])]
            pos = rows(p['attributes']['POSITION'], '<3f', 12)
            got += [pos[i] for (i,) in rows(p['indices'], '<I', 4)]
    return got


def test_a_redressed_rock_top_takes_the_walked_height_over_a_laid_sample(tmp_path, monkeypatch):
    lay = dict(squares=[(Fraction(0), Fraction(2), Fraction(0), Fraction(4))], ground=lambda name: False, up=0.5, y=lambda x, z: 0.5 if x < 2 else None,
               layer=lambda x, z: 2.0, tol=0.05)
    corners = drawn(tmp_path, monkeypatch, flat=lambda name, xz, ny: True, lay=lay)
    assert any(x == 0.0 and y == 0.5 for x, y, z in corners), 'the corner inside the laid ground is on the walk'
    assert any(x == 4.0 and y == 2.0 for x, y, z in corners), 'what lies beside it keeps its height'
