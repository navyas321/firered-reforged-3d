"""Route 11's north bank: Let's Go's water begins half a cell further out than FireRed's, so its wave stood there, and the cut to the shore half left a
ragged ribbon of it 0.4 off the bank. W6 took that ribbon for the edge's foam and laid no strip. Foam that does not come near the shore line serves no edge:
it is taken and a strip is laid on the line. The wet rules' step run to its end on a made-up pond. No game files."""
import json
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import wet_rules  # noqa: E402
import gf2glb  # noqa: E402  (found through wet_rules' own path)

POND = ['.......', '.WWWWW.', '.WWWWW.', '.WWWWW.', '.......']


def foam_file(path, quads):
    g = gf2glb.GLB()
    mi = g.material('wave_com', None, False, True, color=(1, 1, 1, 1.0), extras=dict(kind=gf2glb.KIND_WAVE, shader='FieldWaterShader02', tex=[], cloud=-1))
    pos, idx = [], []
    for x0, x1, z0, z1 in quads:
        base = len(pos)
        pos += [(x0, -0.47, z0), (x1, -0.47, z0), (x1, -0.47, z1), (x0, -0.47, z1)]
        idx += [base, base + 2, base + 1, base, base + 3, base + 2]
    prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * len(pos), 'VEC3'), TEXCOORD_0=g.acc([(p[0], p[2]) for p in pos], 'VEC2')),
                indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
    g.j['meshes'].append(dict(primitives=[prim]))
    g.j['nodes'].append(dict(name='foam', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    g.save(path)


def run(quads):
    out = tempfile.mkdtemp()
    pieces = [(x0 + k * 0.5, x0 + (k + 1) * 0.5, z0, z1) for x0, x1, z0, z1 in quads for k in range(int((x1 - x0) * 2))]      # short pieces, as Let's Go's wave is
    foam_file(os.path.join(out, 'made_0.glb'), pieces)
    with open(os.path.join(out, 'made_height.json'), 'w') as f:
        json.dump(dict(res=2, grid=[[0.0] * 14 for _ in range(10)], holes=['0' * 14] * 10), f)
    with open(os.path.join(out, wet_rules.MANIFEST), 'w') as f:
        json.dump(dict(made=dict(scenes=[dict(path='letsgo/made_0.glb', sha256='')])), f)
    fm = dict(id='made', tiles=POND, connections=[], behaviors=[0] * 35, warps=[], map_type='MAP_TYPE_ROUTE')
    wet_rules.apply(out, 'made', fm, log=lambda *a: None)

    def zs(name):
        path = os.path.join(out, name)
        return [(f[7][2], f[7][3], f[0]) for f in wet_rules.foam_triangles([path])] if os.path.exists(path) else []
    return zs('made_0.glb'), zs('made_foam.glb')


def mid(rows):
    """The rows away from the pond's two ends (the west and east edges have corners of their own)."""
    return [t for t in rows if 1.6 < t[2] < 4.4]


def test_a_wave_standing_off_the_shore_is_taken_and_the_edge_gets_a_strip_on_its_line():
    # the north shore line is z = 0.5: a wave from 0.9 to 1.4 (Route 11's); the south line is z = 3.5 and its wave reaches it
    model, strips = run([(0.5, 5.5, 0.9, 1.4), (0.5, 5.5, 3.1, 3.5)])
    assert not [t for t in mid(model) if t[1] <= 1.5], 'the ribbon off the north bank is gone: %s' % model
    assert [t for t in mid(model) if t[0] >= 3.0], 'the wave at the south bank stays'
    assert [t for t in mid(strips) if t[0] <= 0.5 + 1e-6], 'a strip lies on the north line: %s' % strips
    assert not [t for t in mid(strips) if t[0] >= 3.0], 'none on the south line, which has its wave'


def test_a_wave_near_the_shore_stays_and_no_strip_is_laid():
    model, strips = run([(0.5, 5.5, 0.6, 1.0), (0.5, 5.5, 3.0, 3.4)])
    assert [t for t in mid(model) if t[1] <= 1.5] and mid(strips) == [], (model, strips)
