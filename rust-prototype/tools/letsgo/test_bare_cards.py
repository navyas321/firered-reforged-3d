"""safari-exits-sunk (BUG-b04c2799): over a walked cell no card lies between RED's feet and his waist, whatever is under it. The whole convert step on a
made-up model: a flat card of Let's Go's flower-and-grass decoration (no ground material by its name) half a tile over the walked height."""
import json
import struct

import pytest

import gf2glb
import import_letsgo_field as ilf

CARD = 'grassdecoration01_com2'      # the Safari Zone's: not ground by its name, so no cut of the ground ever asked it
LAWN = 'grass01_com'


def mat(name, card):
    return dict(name=name, shader='FieldGrassShader02' if card else 'FieldGroundShader01', switches=dict(DiscardEnable=card),
                values=dict(BlendMode=0, UVSet01=1) if card else {}, textures=[], samplers=[], colors={}, maps=[])


def made(x0, height, ground, card=CARD):
    """A card 0.8 tile square from tile x0 - 0.4 at `height` tiles, and, with `ground`, a lawn under the whole map. Model units: 100 a tile."""
    quads = [(0, x0 - 0.4, x0 + 0.4, -0.4, 0.4, height)] + ([(1, -0.5, 2.5, -0.5, 0.5, 0.0)] if ground else [])
    pts, polys = [], []
    for k, a, b, c, d, y in quads:
        base = len(pts)
        pts += [(a * 100, y * 100, c * 100), (a * 100, y * 100, d * 100), (b * 100, y * 100, c * 100), (b * 100, y * 100, d * 100)]
        polys.append(dict(material=k, faces=[base + i for i in (0, 1, 2, 2, 1, 3)]))
    data = b''.join(struct.pack('<3f', *p) for p in pts)
    mesh = dict(attrs=[dict(type=0, fmt=0, count=3)], data=data, polys=polys)
    return dict(groups=[dict(mesh=0, bone=0)], meshes=[mesh], materials=[mat(card, True), mat(LAWN, False)],
                bones=[dict(name='x', parent=-1, trans=(0.0, 0.0, 0.0), rot=(0.0, 0.0, 0.0), scale=(1.0, 1.0, 1.0))], textures=[], shaders=[])


def card_triangles(tmp_path, monkeypatch, tile, x, height, ground, card=CARD):
    """The card's triangles in the written file; the card lies over cell `x` of a row whose cell 1 is `tile`."""
    monkeypatch.setattr(gf2glb.gfbmdl, 'load', lambda *_: made(x, height, ground, card))
    src = tmp_path / 'm.gfbmdl'
    src.write_bytes(repr((x, height, ground, card)).encode())      # convert keeps a model read by its file's bytes
    out = str(tmp_path / 'out.glb')
    row = 'X' + tile + 'X'
    fm = dict(id='made_up', tiles=[row], connections=[], warps=[], signs=[], props=[], npcs=[], map_type='MAP_TYPE_ROUTE', cells=[0] * 3,
              behaviors=[0] * 3, tilesets=['primary/general', 'primary/general'])
    grid = [[0.0] * 3]
    gf2glb.convert(str(src), str(tmp_path), out, cut_ground=lambda n, ny: ilf.seam_cut_material(n), card_over=ilf.card_over_test(dict(res=1), fm, grid, 0.0, 0.0))
    head = open(out, 'rb').read()
    j = json.loads(head[20:20 + struct.unpack('<I', head[12:16])[0]])
    names = [mt['name'].split('|')[0] for mt in j['materials']]
    return sum(j['accessors'][p['indices']]['count'] // 3 for mm in j.get('meshes', []) for p in mm['primitives'] if names[p['material']] == card)


@pytest.mark.parametrize('ground', (True, False), ids=('ground-under-it', 'none-under-it'))
def test_a_card_at_reds_knees_over_a_walked_cell_goes(tmp_path, monkeypatch, ground):
    assert card_triangles(tmp_path, monkeypatch, '.', 1.0, 0.45, ground) == 0


@pytest.mark.parametrize('tile, x, height', (('g', 1.0, 0.45), ('X', 1.0, 0.45), ('.', 1.0, 0.05), ('.', 1.0, 1.5)),
                         ids=('tall-grass', 'blocked-cell', 'lying-on-the-ground', 'over-his-head'))
def test_every_other_card_stays(tmp_path, monkeypatch, tile, x, height):
    assert card_triangles(tmp_path, monkeypatch, tile, x, height, True) == 2


def test_a_grass_blade_card_floating_over_a_blocked_cell_goes(tmp_path, monkeypatch):
    """BUG-0f3e1708 (Route 10 south): a `grass01_com_plane02` card 0.28 over blocked ground, a green blade at RED's waist beside the path."""
    blade = 'grass01_com_plane02'
    assert card_triangles(tmp_path, monkeypatch, 'X', 1.0, 0.28, True, blade) == 0
    assert card_triangles(tmp_path, monkeypatch, 'X', 1.0, 0.05, True, blade) == 2, 'lying on the ground'
    assert card_triangles(tmp_path, monkeypatch, 'g', 1.0, 0.28, True, blade) == 2, 'tall grass keeps its cards'
