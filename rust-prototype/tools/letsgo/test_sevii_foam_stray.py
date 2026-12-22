"""sevii-foam-nine (1.3.2): a few of Let's Go's foam triangles anywhere on a made Sevii map's sea turned Kanto's foam off for every shore; the wet rules then took
them off as open water and laid nothing (Outcast Island: 764 taken off, no strip). Each shore edge is now judged by the foam that is left."""
import json
import os
import tempfile

import wet_rules
from test_bank_ring import wave_file
from test_wet_rules import fm_of

ISLAND = ['WWWWWWW',
          'WWWWWWW',
          'WW...WW',
          'WW...WW',
          'WWWWWWW',
          'WWWWWWW',
          'WWWWWWW']
NORTH = [((x, 1), (0, 1)) for x in (2, 3, 4)]


def edges():
    return wet_rules.pond_edges(ISLAND, wet_rules.island_ponds(ISLAND))


def foam_quad(folder, name, x0, x1, z0, z1):
    import gf2glb
    g = gf2glb.GLB()
    mi = g.material('wave_com|sea03_com', None, False, True, color=(1, 1, 1, 1.0), extras=dict(kind=6, shader='FieldWaterShader02', tex=[], cloud=-1))
    pos = [(x0, -0.47, z0), (x1, -0.47, z0), (x1, -0.47, z1), (x0, -0.47, z1)]
    prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * 4, 'VEC3'), TEXCOORD_0=g.acc([(0.0, 0.0)] * 4, 'VEC2')),
                indices=g.acc([0, 2, 1, 0, 3, 2], 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
    g.j['meshes'].append(dict(primitives=[prim]))
    g.j['nodes'].append(dict(name='w', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    g.save(os.path.join(folder, name))


def run(x0, x1, z0, z1):
    """The wet step over one made island whose only model foam is the quad; the entry's foam rows after it."""
    folder = tempfile.mkdtemp()
    wave_file(folder, 'pallet_1.glb')
    assert wet_rules.freeze_sevii_donor(folder, log=lambda s: None)
    foam_quad(folder, 'sea.glb', x0, x1, z0, z1)
    json.dump(dict(res=1, width=7, height=7, grid=[[0.0] * 8 for _ in range(8)], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
    json.dump({'t': dict(sevii=True, scenes=[dict(path='letsgo/sea.glb', sha256='old')])}, open(os.path.join(folder, 'scenery.json'), 'w'))
    said = []
    wet_rules.apply(folder, 't', fm_of(ISLAND), log=said.append)
    strips = wet_rules.foam_triangles([os.path.join(folder, 't_foam.glb')])
    return folder, strips, said


def covered(strips):
    return {e for e in edges() if wet_rules.edge_served(e[0], e[1], strips)}


def test_one_stray_foam_far_out_at_sea_leaves_no_shore_edge_bare():
    folder, strips, said = run(0.8, 1.1, 4.8, 5.1)
    assert wet_rules.foam_triangles([os.path.join(folder, 'sea.glb')]) == [], 'the stray one stood in open water and is taken off'
    assert covered(strips) == set(edges()), 'a strip on every shore edge: %s' % said
    assert len(strips) == 2 * len(edges())


def test_a_shore_that_keeps_its_own_foam_gets_no_second_strip_and_the_others_get_theirs():
    folder, strips, said = run(1.5, 4.5, 1.15, 1.45)
    kept = wet_rules.foam_triangles([os.path.join(folder, 'sea.glb')])
    assert covered(kept) == set(NORTH), 'the real strip stands: %s' % said
    assert covered(strips) >= set(edges()) - set(NORTH), 'every other edge gets one: %s' % said
    assert len(strips) == 2 * (len(edges()) - len(NORTH)), 'none laid on the kept one'


POND = ['.......', '.WWWWW.', '.WWWWW.', '.WWWWW.', '.......']
POND_CELLS = [(x, z) for z, row in enumerate(POND) for x, c in enumerate(row) if c == 'W']


def run_pond(quad):
    """The wet step over a made Kanto pond; `quad` is the model's only foam (None: it has none)."""
    folder = tempfile.mkdtemp()
    if quad:
        foam_quad(folder, 'pond.glb', *quad)
    else:
        foam_quad(folder, 'pond.glb', 40.0, 40.3, 40.0, 40.3)      # a model with a foam material, nowhere near the pond
    json.dump(dict(res=1, width=7, height=5, grid=[[0.0] * 8 for _ in range(6)], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
    json.dump({'t': dict(scenes=[dict(path='letsgo/pond.glb', sha256='old')])}, open(os.path.join(folder, 'scenery.json'), 'w'))
    said = []
    wet_rules.apply(folder, 't', fm_of(POND), log=said.append, ponds=POND_CELLS)
    return wet_rules.foam_triangles([os.path.join(folder, 't_foam.glb')]), said


def test_a_pond_edge_is_judged_by_the_foam_left_after_the_cut_not_by_a_piece_across_the_pond():
    # Route 10, 47 edges: a piece of the model's foam across the pond's middle counted for the edges it crossed, was taken off as open water, and nothing was laid there.
    strips, said = run_pond((2.5, 3.5, 0.55, 3.45))
    assert covered_pond(strips) == set(wet_rules.pond_edges(POND, POND_CELLS)), 'a strip on every edge of the pond: %s' % said


def test_a_pond_that_had_no_foam_gets_none():
    strips, said = run_pond(None)
    assert strips == [], said


def covered_pond(strips):
    return {e for e in wet_rules.pond_edges(POND, POND_CELLS) if wet_rules.edge_served(e[0], e[1], strips)}
