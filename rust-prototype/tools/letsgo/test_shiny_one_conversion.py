"""D-1460: a Pokemon kind is converted once: one call of char2glb.convert writes the plain and the shiny file, each whole and readable, the
shiny one with the shiny textures, and the model measured once. A made-up model (a triangle on one bone) in the form gfbmdl.load gives; the
readers are stood in for, the converter runs to its end."""
import json
import struct

import pytest
from PIL import Image

import char2glb
import gfbmdl
import gf2glb
import mips


def model(texture, corner=1.0):
    fmt = next(k for k, v in gf2glb.FS.items() if v[0] == 'f')
    data = struct.pack('<9f', 0, 0, 0, corner, 0, 0, 0, 2, 0)
    mesh = dict(attrs=[dict(type=0, fmt=fmt, count=3)], data=data, polys=[dict(material=0, faces=[0, 1, 2])])
    return dict(bones=[dict(name='root', parent=-1, rot=(0, 0, 0), trans=(0, 0, 0), scale=(1, 1, 1), rigid=False)],
                meshes=[mesh], groups=[dict(bone=0, mesh=0)], textures=[texture],
                materials=[dict(name='body', shader='PokeDefaultShader', switches={}, values={}, maps=[('Col0Tex', 0)], textures=[], wraps={}, colors={})])


def read_glb(path):
    """(json, binary) of a file that is whole: its stated length is its length, and every accessor has a count and a view."""
    with open(path, 'rb') as f:
        d = f.read()
    assert d[:4] == b'glTF' and struct.unpack_from('<I', d, 8)[0] == len(d), path
    n = struct.unpack_from('<I', d, 12)[0]
    j = json.loads(d[20:20 + n])
    assert all('count' in a and 'bufferView' in a for a in j['accessors']), path
    return j, d[28 + n:]


def picture(path):
    """The file's one picture, as it is stored."""
    j, blob = read_glb(path)
    assert len(j['images']) == 1, path
    view = j['bufferViews'][j['images'][0]['bufferView']]
    return blob[view.get('byteOffset', 0):view.get('byteOffset', 0) + view['byteLength']]


def run(tmp_path, monkeypatch, rare_corner=1.0):
    models = {b'P': model('body'), b'S': model('body_rare', rare_corner)}
    files = [(0, b'\x20\x00\x00\x00P'), (1, b'\x20\x00\x00\x00S')]
    monkeypatch.setattr(gfbmdl, 'load', lambda d: models[d[4:]])
    tex = tmp_path / 'tex'
    tex.mkdir()
    Image.new('RGBA', (4, 4), (255, 0, 0, 255)).save(tex / 'body.png')
    Image.new('RGBA', (4, 4), (0, 0, 255, 255)).save(tex / 'body_rare.png')
    idle = dict(frames=2, fps=30, bones={'root': dict(trans=[(0, (0.0, 0.0, 0.0)), (1, (0.0, 0.5, 0.0))], rot=[], scale=[])})
    measured = []
    real = char2glb.turn_envelope
    monkeypatch.setattr(char2glb, 'turn_envelope', lambda *a: (measured.append(1), real(*a))[1])
    plain, shiny = str(tmp_path / 'one.glb'), str(tmp_path / 'one_shiny.glb')
    info = char2glb.convert('zz.gfpak', plain, shiny_out=shiny, clips={'Idle': idle}, size_rule=lambda h: 1.0, files=files, texdir=str(tex))
    assert info.get('shiny_error') is None and info['height'] == 1.0
    stored = lambda name: mips.picture((tex / name).read_bytes())
    assert picture(plain) == stored('body.png') and picture(shiny) == stored('body_rare.png') and picture(plain) != picture(shiny)
    return len(measured)


def test_one_conversion_writes_both_files_and_measures_once(tmp_path, monkeypatch):
    assert run(tmp_path, monkeypatch) == 1


def test_a_shiny_model_of_another_shape_is_measured_by_itself(tmp_path, monkeypatch):
    """Five of the 209 packs hold a shiny model whose mesh differs: it gets its own measures."""
    assert run(tmp_path, monkeypatch, rare_corner=3.0) == 2


def test_memory_running_out_in_the_shiny_one_is_not_taken_for_a_bad_shiny(tmp_path, monkeypatch):
    """A broad except never swallows MemoryError: the kind is made again alone, never left without its shiny model."""
    real = char2glb.convert

    def convert(pack, out, **kw):
        if kw.get('shiny'):
            raise MemoryError()
        return real(pack, out, **kw)
    monkeypatch.setattr(char2glb, 'convert', convert)      # convert makes the shiny one by calling itself by name
    with pytest.raises(MemoryError):
        run(tmp_path, monkeypatch)
