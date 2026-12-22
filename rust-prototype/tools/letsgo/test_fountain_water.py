"""BUG-079e801d (Celadon's fountain): the water in a basin stands on blocked cells that FireRed does not call water; the wet rules,
which keep a pond's sheet and waves on FireRed's water cells, leave the basin's own."""
import json
import os
import tempfile

import gf2glb
import wet_rules
from test_wet_rules import fm_of, ground_scene, water_cover, water_scene

WAVE = dict(kind=gf2glb.KIND_WAVE, shader='FieldWaterShader02', tex=[], cloud=-1)


def ring(folder, x0, x1, y):
    g = gf2glb.GLB()
    mi = g.material('fountain01_area06', None, False, True, color=(0.8, 0.7, 0.5, 1.0))
    pos = [(x0, y, -0.5), (x1, y, -0.5), (x1, y, -0.4), (x0, y, -0.4), (x0, y, 0.4), (x1, y, 0.4), (x1, y, 0.5), (x0, y, 0.5)]
    idx = [0, 2, 1, 0, 3, 2, 4, 6, 5, 4, 7, 6]
    prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc([(0.0, 1.0, 0.0)] * len(pos), 'VEC3')),
                indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
    g.j['meshes'].append(dict(primitives=[prim]))
    g.j['nodes'].append(dict(name='fountain', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    path = os.path.join(folder, 'fountain.glb')
    g.save(path)
    return path


def test_the_water_in_a_fountains_basin_stays_though_its_cells_are_no_water():
    tiles = ['WWW.##.']
    folder = tempfile.mkdtemp()
    ground = ground_scene(folder, range(7), [[0.0] * 9])
    pond = water_scene(folder, [0, 1, 2], -0.2, name='pond.glb')
    basin = water_scene(folder, [4, 5], 0.29, name='basin.glb')
    wave = water_scene(folder, [4, 5], 0.3, material='wave_com', extras=WAVE, name='wave.glb')
    fountain = ring(folder, 3.5, 5.5, 0.65)
    files = [ground, pond, basin, wave, fountain]
    json.dump(dict(res=1, width=7, height=1, grid=[[0.0] * 9], ponds=[], buildings=[]), open(os.path.join(folder, 't_height.json'), 'w'))
    json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in files])}, open(os.path.join(folder, 'scenery.json'), 'w'))
    wet_rules.apply(folder, 't', fm_of(tiles), log=lambda s: None)
    for cell in ((4, 0), (5, 0)):
        assert abs(water_cover([basin], cell) - 1.0) < 1e-6, ('the sheet', cell, water_cover([basin], cell))
    import world_fit
    for path in (wave,):
        assert len(list(world_fit.glb_triangles(path))) == 4, ('the wave', len(list(world_fit.glb_triangles(path))))
