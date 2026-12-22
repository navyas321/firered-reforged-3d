"""route7-flat-lawn: a lawn card at the top of a drop hung out over the path below. The whole convert step on a made-up model: a card on level lawn whose
corner reaches out over the cut, half a tile above the walked height there, goes whole; the same card level with the ground stays."""
import json
import os
import struct
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gf2glb  # noqa: E402
import import_letsgo_field as field  # noqa: E402

CARD = 'grass01_com_plane02'


def made(corners):
    """One mesh of one card (two triangles, `corners` (x, y, z) in model units) of a grass card material."""
    data = b''.join(struct.pack('<3f', *p) for p in corners)
    mesh = dict(attrs=[dict(type=0, fmt=0, count=3)], data=data, polys=[dict(material=0, faces=[0, 1, 2, 2, 1, 3])])
    mat = dict(name=CARD, shader='FieldGrassShader02', switches=dict(DiscardEnable=True), values=dict(BlendMode=0, UVSet01=1), textures=[], samplers=[], colors={}, maps=[])
    return dict(groups=[dict(mesh=0, bone=0)], meshes=[mesh], materials=[mat], bones=[dict(name='x', parent=-1, trans=(0.0, 0.0, 0.0), rot=(0.0, 0.0, 0.0), scale=(1.0, 1.0, 1.0))], textures=[], shaders=[])


def run(tmp_path, monkeypatch, walked):
    """convert with the right half of the card over the cut and the walked height `walked` there; returns how many triangles of the card are written."""
    card = [(0.0, 0.0, 0.0), (0.0, 0.0, 1.0), (1.2, 0.0, 0.0), (1.2, 0.0, 1.0)]      # its middle is left of the cut, its right corners over it
    m = made(card)
    monkeypatch.setattr(gf2glb.gfbmdl, 'load', lambda *_: m)
    src = tmp_path / 'm.gfbmdl'
    src.write_bytes(b'x')
    out = str(tmp_path / 'out.glb')
    fm = dict(tiles=['....'] * 3)
    md = dict(res=1)
    grid = [[walked] * 4 for _ in range(3)]
    hangs = field.card_hang_test(md, fm, grid, 0.0, 0.0)
    scale = field.SCALE
    cut = [(0.9 / scale * scale, 5.0, -1.0, 2.0)]
    gf2glb.convert(str(src), str(tmp_path), out, open_cut=cut, cut_ground=lambda n, ny: True, card_hangs=lambda x, y, z: hangs(x, y, z))
    head = open(out, 'rb').read()
    j = json.loads(head[20:20 + struct.unpack('<I', head[12:16])[0]])
    return sum(j['accessors'][p['indices']]['count'] // 3 for mm in j.get('meshes', []) for p in mm['primitives'])


def test_a_card_that_hangs_over_the_cut_goes_whole_and_one_lying_on_the_ground_stays(tmp_path, monkeypatch):
    assert run(tmp_path, monkeypatch, -0.5) == 0, 'half a tile over the path below: the whole card goes'
    assert run(tmp_path, monkeypatch, 0.0) == 2, 'level with the walked ground: a card stays whole by its middle'
