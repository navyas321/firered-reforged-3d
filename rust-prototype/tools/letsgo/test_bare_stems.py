"""Route 17 (maps-read 12-22): stems stand with no crown. A tree of several stems hangs its crown from one of them; where the water rule takes that one, the others under
the crown were left bare. Made-up thing, no game files."""
import os
import struct
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import standing_glb  # noqa: E402
import wet_rules  # noqa: E402

TRUNK = 'area02_tree2_tree_miki|stem01_com'
LEAF = 'tree006_sha|tree20_01_com__tree23_02_com__tree'


def upright(x, y0=0.0, y1=1.0):
    return [(x, y0, 0.0), (x + 0.1, y0, 0.0), (x, y1, 0.0), (x + 0.1, y0, 0.0), (x + 0.1, y1, 0.0), (x, y1, 0.0)]


def card(x0, x1):
    return [(x0, 1.2, -0.3), (x1, 1.2, -0.3), (x0, 1.2, 0.3), (x1, 1.2, -0.3), (x1, 1.2, 0.3), (x0, 1.2, 0.3)]


def grove(folder):
    """Stems at x 0 and 0.8 under one crown that hangs from the first; a tree of its own at x 3 with its crown; a stem at x 5 under no crown."""
    stems = upright(0.0) + upright(0.8) + upright(3.0) + upright(5.0)
    crowns = card(-0.2, 1.2) + card(2.6, 3.4)
    pos = stems + crowns
    pb = b''.join(struct.pack('<3f', *v) for v in pos)
    ib = struct.pack('<%dI' % len(pos), *range(len(pos)))
    j = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(name='g', mesh=0)],
             meshes=[dict(primitives=[dict(attributes=dict(POSITION=0), indices=1, material=0), dict(attributes=dict(POSITION=0), indices=2, material=1)],
                          extras=dict(lg_crowns=[[len(stems), 6, 0], [len(stems) + 6, 6, 12]]))],
             materials=[dict(name=TRUNK, extras=dict(lg=dict(shader='FieldObjectShader'))), dict(name=LEAF, extras=dict(lg=dict(shader='FieldTreeShader')))],
             accessors=[dict(bufferView=0, componentType=5126, count=len(pos), type='VEC3', min=[-1, 0, -1], max=[6, 2, 1]),
                        dict(bufferView=1, componentType=5125, count=len(stems), type='SCALAR'), dict(bufferView=2, componentType=5125, count=len(crowns), type='SCALAR')],
             bufferViews=[dict(buffer=0, byteOffset=0, byteLength=len(pb)), dict(buffer=0, byteOffset=len(pb), byteLength=4 * len(stems)),
                          dict(buffer=0, byteOffset=len(pb) + 4 * len(stems), byteLength=4 * len(crowns))],
             buffers=[dict(byteLength=len(pb) + len(ib))])
    g = standing_glb.Glb.__new__(standing_glb.Glb)
    g.j, g.bin, g.shader_of = j, bytearray(pb + ib), {}
    path = os.path.join(folder, 'grove.glb')
    g.save(path)
    return path


def left(path):
    wet_rules.forget_tree_pieces()
    got, places, _ = standing_glb.Glb(path).pieces(0, standing_glb.I4)
    stems = sorted(round(places[p['foot']][0], 1) for p in got if p['foot'] is not None and not p['card'])
    return stems, sum(p['follows'] is not None for p in got)


def test_a_stem_under_a_taken_crown_goes_with_it_and_no_other_stem_does():
    path = grove(tempfile.mkdtemp())
    assert left(path) == ([0.0, 0.8, 3.0, 5.0], 4), 'the made-up grove'
    # water under all of it; ground drawn only from x 0.5 on: the first stem loses its ground, the second keeps it
    taken, _ = wet_rules.take_trees(path, {(x, 0): -0.5 for x in range(7)}, lambda x, z: [] if x < 0.5 else [0.0])
    assert left(path) == ([3.0, 5.0], 2), left(path)
    assert sorted(round(x, 1) for x, _ in taken) == [0.0, 0.8]


def test_an_update_makes_route_17_again_for_it():
    """The mend reached no player who updates: it had no row (clerk, 12-22)."""
    import json
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'a-bare-stem-goes-with-its-crown.json')
    with open(path, encoding='utf-8') as f:
        row = json.load(f)
    assert row['areas'] == ['route17'] and row['at'] == '1.4.1'
