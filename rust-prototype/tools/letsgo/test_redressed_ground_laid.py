"""A rock face the importer re-dresses as ground (its top, `flat`) is ground like any other to the lay pass: it takes the walked height over a laid
sample. Left out, the sample was taken from the cut and the rock kept the model's own height, up to LAY_FAR off the walk (route 22: 2483 samples to
lay, 80 pieces laid)."""
import json
import struct
from fractions import Fraction

import gf2glb
import import_letsgo_field as imp

ROCK = 'cliff01_com_grass01_com'


def made(name=ROCK, shader='FieldCliffShader01'):
    """One level quad (x, z in 0..4) of a cliff's top at height 2, its normals up."""
    pts = [(0.0, 2.0, 0.0), (0.0, 2.0, 4.0), (4.0, 2.0, 0.0), (4.0, 2.0, 4.0)]
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=7, fmt=3, count=4)]
    data = b''.join(struct.pack('<3f3f2f4B', *p, 0.0, 1.0, 0.0, p[0] / 4, p[2] / 4, 0, 0, 0, 255) for p in pts)
    mesh = dict(attrs=attrs, data=data, polys=[dict(material=0, faces=[0, 1, 2, 2, 1, 3])])
    mat = dict(name=name, shader=shader, switches={}, values={}, textures=[], samplers=[], colors={}, maps=[])
    bone = dict(name='x', parent=-1, trans=(0.0, 0.0, 0.0), rot=(0.0, 0.0, 0.0), scale=(1.0, 1.0, 1.0))
    return dict(groups=[dict(mesh=0, bone=0)], meshes=[mesh], materials=[mat], bones=[bone], textures=[], shaders=[])


def drawn(tmp_path, monkeypatch, name=ROCK, shader='FieldCliffShader01', empty=False, **how):
    """convert to its end; every drawn corner (x, y, z)."""
    m = made(name, shader)
    monkeypatch.setattr(gf2glb.gfbmdl, 'load', lambda *_: m)
    tmp_path.mkdir(exist_ok=True)
    src = tmp_path / 'm.gfbmdl'
    src.write_bytes(b'a made cliff top')
    out = str(tmp_path / 'out.glb')
    gf2glb.convert(str(src), str(tmp_path), out, **how)
    if empty:
        return []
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


PAVE = 'road01_com_stone01_com'


def paved(**more):
    """A lay over x, z in 0..2 of the made quad, the walk at 0.5, the sheet's height the model's own (2); one sample per half of it in z."""
    squares = [(Fraction(0), Fraction(2), Fraction(0), Fraction(2)), (Fraction(0), Fraction(2), Fraction(2), Fraction(4))]
    return dict(dict(squares=squares, ground=lambda name: True, up=0.5, y=lambda x, z: 0.5 if x < 2 else None, layer=lambda x, z: 2.0, tol=0.05), **more)


def on_the_walk(corners):
    """The laid half is on the walk and nothing of it is left anywhere else; the other half is there too."""
    return any(x == 0.0 and y == 0.5 for x, y, z in corners) and not any(x < 2.0 and y != 0.5 for x, y, z in corners) and any(x == 4.0 for x, y, z in corners)


MOVES = dict(
    none=dict(),
    offset_up=dict(lift=lambda x, z: 1.0),
    offset_down=dict(lift=lambda x, z: -1.0),
    own_lift=dict(lift=lambda x, z: 0.5, thing_lift=lambda x, z: 0.7, is_ground=lambda name: False),
    edge_blend=dict(band=lambda x, z: 0.25 * x, band_ground=lambda name: True),
    bent_edge=dict(lift=lambda x, z: 1.0, band=lambda x, z: 0.3 * z, band_ground=lambda name: True),
)


def test_paving_of_a_moved_map_is_laid_and_not_dropped(tmp_path, monkeypatch):
    for way, how in MOVES.items():
        lay = paved()
        corners = drawn(tmp_path / way, monkeypatch, name=PAVE, shader='FieldGroundShader01', lay=lay, **how)
        assert on_the_walk(corners), (way, sorted(set(corners)))
        assert lay['covered'] == set(lay['squares']), way


def test_stepping_stones_of_a_moved_map_are_laid(tmp_path, monkeypatch):
    stones = paved()
    del stones['layer']
    corners = drawn(tmp_path, monkeypatch, name=PAVE, shader='FieldGroundShader01', stones=stones, lift=lambda x, z: 1.0)
    assert any(x == 0.0 and y == 0.5 for x, y, z in corners), sorted(set(corners))


def test_a_laid_sample_no_face_covers_goes_back_to_the_sheet(tmp_path, monkeypatch):
    """A laid sample is never left with neither: a face that lies over the sheet's height is dropped, one written off covers nothing."""
    for way, how, layer in (('over', {}, 1.0), ('not written', dict(drop=lambda name, info: True), 2.0)):
        lay = paved(samples=[(0, 0), (0, 1)])
        lay['layer'] = lambda x, z, h=layer: h
        drawn(tmp_path / way, monkeypatch, name=PAVE, shader='FieldGroundShader01', lay=lay, empty=True, **how)
        md = dict(lay=lay, cut_mark=[[False], [False]])
        assert imp.give_back(md) == 2 and md['cut_mark'] == [[True], [True]], way
    lay = paved(samples=[(0, 0), (0, 1)], covered=set())
    lay['covered'].add(lay['squares'][1])
    md = dict(lay=lay, cut_mark=[[False], [False]])
    assert imp.give_back(md) == 1 and md['cut_mark'] == [[True], [False]]


def test_what_the_cut_left_of_a_ground_face_is_laid_and_covers_its_samples(tmp_path, monkeypatch):
    """The samples that stay the game's are cut out of the model's ground first; the rest of each face it cut still lies over laid samples. Left out of
    the laying, those samples went back to the sheet while the face stayed drawn over them: the two in one place."""
    lay = paved()
    corners = drawn(tmp_path, monkeypatch, name=PAVE, shader='FieldGroundShader01', lay=lay, open_cut=[(3.0, 4.0, 0.0, 4.0)], cut_ground=lambda n, ny: True)
    assert lay.get('covered') == set(lay['squares'])
    assert any(x == 0.0 and y == 0.5 for x, y, z in corners) and not any(x < 2.0 and y != 0.5 for x, y, z in corners), sorted(set(corners))
    assert not any(x > 3.0 for x, y, z in corners), 'the cut stays open'
