"""D-1460: a Pokemon kind is converted once: one call of char2glb.convert writes the plain and the shiny file, measured once, and each file is
the bytes two calls made. A made-up model (two triangles on one bone) in the form gfbmdl.load gives; the readers are stood in for, the
converter runs to its end."""
import struct

import char2glb
import gfbmdl
import gf2glb


def model(shiny, corner=1.0):
    fmt = next(k for k, v in gf2glb.FS.items() if v[0] == 'f')
    data = struct.pack('<9f', 0, 0, 0, corner, 0, 0, 0, 2, 0)
    mesh = dict(attrs=[dict(type=0, fmt=fmt, count=3)], data=data, polys=[dict(material=0, faces=[0, 1, 2])])
    return dict(bones=[dict(name='root', parent=-1, rot=(0, 0, 0), trans=(0, 0, 0), scale=(1, 1, 1), rigid=False)],
                meshes=[mesh], groups=[dict(bone=0, mesh=0)], textures=['body_rare'] if shiny else ['body'],
                materials=[dict(name='body', shader='PokeDefaultShader', switches={}, values={'ColorUVScaleU': 2.0 if shiny else 1.0},
                                maps={}, textures=[], wraps={}, colors={})])


def run(tmp_path, monkeypatch, rare_corner=1.0):
    models = {b'P': model(False), b'S': model(True, rare_corner)}
    files = [(0, b'\x20\x00\x00\x00P'), (1, b'\x20\x00\x00\x00S')]
    monkeypatch.setattr(gfbmdl, 'load', lambda d: models[d[4:]])
    idle = dict(frames=2, fps=30, bones={'root': dict(trans=[(0, (0.0, 0.0, 0.0)), (1, (0.0, 0.5, 0.0))], rot=[], scale=[])})
    measured = []
    real = char2glb.turn_envelope
    monkeypatch.setattr(char2glb, 'turn_envelope', lambda *a: (measured.append(1), real(*a))[1])
    kw = dict(clips={'Idle': idle}, size_rule=lambda h: 1.0, files=files, texdir=str(tmp_path / 'tex'))
    two = [str(tmp_path / 'two.glb'), str(tmp_path / 'two_shiny.glb')]
    char2glb.convert('zz.gfpak', two[0], **kw)
    char2glb.convert('zz.gfpak', two[1], shiny=True, **kw)
    measured.clear()
    one = [str(tmp_path / 'one.glb'), str(tmp_path / 'one_shiny.glb')]
    info = char2glb.convert('zz.gfpak', one[0], shiny_out=one[1], **kw)
    read = lambda p: open(p, 'rb').read()
    assert info.get('shiny_error') is None and info['height'] == 1.0
    assert [read(p) for p in one] == [read(p) for p in two]
    assert read(one[0]) != read(one[1])
    return len(measured)


def test_one_conversion_writes_both_files_and_measures_once(tmp_path, monkeypatch):
    assert run(tmp_path, monkeypatch) == 1


def test_a_shiny_model_of_another_shape_is_measured_by_itself(tmp_path, monkeypatch):
    """Five of the 209 packs hold a shiny model whose mesh differs: it gets its own measures."""
    assert run(tmp_path, monkeypatch, rare_corner=3.0) == 2
