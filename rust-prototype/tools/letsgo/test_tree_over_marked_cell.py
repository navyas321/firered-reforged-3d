"""A made tree over a marked sample runs through convert and take_trees to the end (the map run of 12-22 stopped in the wet step on
scenery_kinds.TreeCrownOwner: the lay pass named each face list by its place among the lists, not by its material, and cut the crowns)."""
import json
import struct
from fractions import Fraction

import gf2glb
import wet_rules
from test_tree_crowns import CROWN, CROWN_SHADER, TRUNK, TRUNK_SHADER, batch, place_tree, tree_shape

GROUND = 'grass01_com'


def made():
    """One batched mesh of one tree, its materials listed ground first: the crown is face list 0 and material 1, as in a Let's Go model,
    whose materials are not in the order of a mesh's face lists."""
    tris, cols, _ = batch([place_tree(tree_shape(), 0.0, (0.0, 0.0, 0.0))])
    # leaning over, as Let's Go's cards do: an upright card covers no area seen from above, and no line of the ground would cut it
    cols[0] = [(x + 0.3 * y, y, z + 0.2 * y, w) for x, y, z, w in cols[0]]
    attrs = [dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2), dict(type=4, fmt=0, count=2), dict(type=7, fmt=3, count=4)]
    data = b''.join(struct.pack('<3f2f2f4B', *cols[0][v][:3], *cols[3][v], *cols[4][v], *cols[7][v]) for v in range(len(cols[0])))
    names = [(GROUND, 'FieldObjectShader'), (CROWN, CROWN_SHADER), (TRUNK, TRUNK_SHADER)]
    polys = [dict(material=i, faces=[v for n, _, t in tris if n == names[i][0] for v in t]) for i in (1, 2)]
    mats = [dict(name=n, shader=s, switches={}, values={}, textures=[], samplers=[], colors={}, maps=[]) for n, s in names]
    bones = [dict(name='trees', parent=-1, trans=(0.0, 0.0, 0.0), rot=(0.0, 0.0, 0.0), scale=(1.0, 1.0, 1.0))]
    mesh = dict(attrs=attrs, data=data, polys=polys)
    return dict(groups=[dict(mesh=0, bone=0)], meshes=[mesh], materials=mats, bones=bones, textures=[], shaders=[]), len(cols[0])


def run(tmp_path, monkeypatch, **how):
    """convert, then the wet step's take_trees with the sea over every cell and no ground drawn: the tree goes, its crown with it."""
    m, n = made()
    monkeypatch.setattr(gf2glb.gfbmdl, 'load', lambda *_: m)
    src = tmp_path / 'm.gfbmdl'
    src.write_bytes(b'a made tree')      # (a file of its own: what is read of a model file is kept by its bytes)
    out = str(tmp_path / 'out.glb')
    gf2glb.convert(str(src), str(tmp_path), out, **how)
    head = open(out, 'rb').read()
    j = json.loads(head[20:20 + struct.unpack('<I', head[12:16])[0]])
    written = j['accessors'][j['meshes'][0]['primitives'][0]['attributes']['POSITION']]['count']
    gone, _ = wet_rules.take_trees(out, {(x, z): -100.0 for x in range(-60, 61) for z in range(-60, 61)}, lambda x, z: [])
    return n, written, gone


# what lies at x < 20 is marked: that line runs through the crown's cards
# the far side of the crown alone: the trunk stands outside it, so what is left of the tree still stands on its trunk
FAR = (Fraction(20), Fraction(100), Fraction(-100), Fraction(100))
MARKED = (Fraction(-100), Fraction(20), Fraction(-100), Fraction(100))


def test_the_lay_pass_does_not_cut_a_crown(tmp_path, monkeypatch):
    lay = dict(squares=[MARKED], ground=lambda name: name == GROUND, up=-2.0, y=lambda x, z: None)
    n, written, gone = run(tmp_path, monkeypatch, lay=lay)
    assert written == n, 'no corner is added: no face of the tree is ground'
    assert len(gone) == 1


def test_the_stepping_stones_pass_does_not_cut_a_crown(tmp_path, monkeypatch):
    stones = dict(squares=[MARKED], ground=lambda name: name == GROUND, up=-2.0, y=lambda x, z: None)
    n, written, gone = run(tmp_path, monkeypatch, stones=stones)
    assert written == n
    assert len(gone) == 1


def test_a_corner_a_cut_adds_to_a_crown_hangs_from_its_faces_trunk(tmp_path, monkeypatch):
    n, written, gone = run(tmp_path, monkeypatch, open_cut=[FAR], cut_ground=lambda name, ny: True)
    assert written > n, 'the made cut takes faces of the tree'
    assert gone, 'what is left of the tree goes whole'
