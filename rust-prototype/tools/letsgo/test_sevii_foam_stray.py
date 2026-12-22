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


def test_foam_that_lies_only_on_the_land_beside_a_kept_pond_serves_no_edge_and_the_edge_takes_a_strip():
    # BUG-82ee5a9a (Kindle Road (1,127), Trainer Tower (45,29)): the foam counted for the edge lay on the land side of the line; the cut of a kept pond's sheet and
    # waves to its water cells took all of it afterwards, and the shore was left bare. The whole step, to its end.
    import harbour_rules as hr
    from test_wet_rules import ground_scene, water_scene
    tiles = ['..WWW.']
    folder = tempfile.mkdtemp()
    dry = ground_scene(folder, [0, 1, 5], [[0.0] * 8])
    bed = os.path.join(folder, 'bed.glb')
    hr.write_walk(bed, [((2, 0), 'grass01_com')], {}, [], [[-2.0] * 8], 1)
    water = water_scene(folder, [2, 3], -0.5)      # cell 4 is left for the step to draw: the pond keeps its bed, so its waves are cut to the water
    foam_quad(folder, 'waves.glb', 1.2, 1.48, -0.5, 0.5)
    foam = os.path.join(folder, 'waves.glb')
    json.dump(dict(res=1, width=6, height=1, grid=[[0.0] * 8], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
    json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in (dry, bed, water, foam)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
    assert wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None, ponds={(2, 0), (3, 0), (4, 0)})
    scenes = json.load(open(os.path.join(folder, 'scenery.json')))['t']['scenes']
    left = wet_rules.foam_triangles([os.path.join(folder, os.path.basename(e['path'])) for e in scenes])
    assert any(t[7][0] < 1.75 and t[7][1] > 1.52 for t in left), 'foam stands on the water side of the west shore'
