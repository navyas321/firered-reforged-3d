"""The two plans on one made-up map: the ground's writer (finish_ground) writes the heights of the cells RED walks; the plan of the banks reads them and
writes none."""
import json
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import harbour_rules as hr  # noqa: E402
import wet_rules  # noqa: E402
import world_fit  # noqa: E402
from test_ground_one_height import WATER, firered, run  # noqa: E402
from test_shore_map import flat, mesh_file  # noqa: E402
from test_wet_rules import water_scene  # noqa: E402

ROWS = ['......', '..WW..', '......']
LAWN_AT, SHEET = 0.25, -0.2
LAWN = 'grass01_com_soil01_com|soil01_com_soil'


def hr_shift(path, dz):
    import shore
    jj, b, start = hr._read(path)
    for node in jj['nodes']:
        node['translation'] = [0.0, 0.0, dz]
    shore._put(path, jj, bytearray(b), start)


def test_the_banks_stand_to_the_height_the_grounds_writer_wrote_and_change_no_walked_sample():
    quads = [('grass01_com', -0.5, 5.5, -0.5, 0.5, LAWN_AT, LAWN_AT), ('grass01_com', -0.5, 5.5, 1.5, 2.5, LAWN_AT, LAWN_AT),
             ('grass01_com', -0.5, 1.5, 0.5, 1.5, LAWN_AT, LAWN_AT), ('grass01_com', 1.5, 3.5, 0.5, 1.5, -0.6, -0.6),
             ('grass01_com', 3.5, 5.5, 0.5, 1.5, LAWN_AT, LAWN_AT), (WATER, 1.5, 3.5, 0.5, 1.5, SHEET, SHEET)]
    got = run(firered(ROWS), quads)
    res, grid = got['res'], got['grid']
    folder = tempfile.mkdtemp()
    ground = mesh_file(os.path.join(folder, 'ground.glb'), [(LAWN, [flat(-0.5, 5.5, -0.5, 0.5, LAWN_AT), flat(-0.5, 5.5, 1.5, 2.5, LAWN_AT),
                                                                      flat(-0.5, 1.5, 0.5, 1.5, LAWN_AT), flat(3.5, 5.5, 0.5, 1.5, LAWN_AT)])])
    # the model's sheet as the water pass reads one (row 1 of the map: water_scene lays its quads at z -0.5..0.5, moved down a row)
    water = water_scene(folder, [2, 3], SHEET)
    hr_shift(water, 1.0)
    wet = [[x, z, 0.0] for x, z in sorted(got['md']['wet'])]
    json.dump(dict(res=res, width=6, height=3, grid=grid, ponds=[], buildings=[], wet_raised=wet), open(os.path.join(folder, 't_height.json'), 'w'))
    json.dump({'t': dict(scenes=[dict(path='letsgo/' + os.path.basename(p)) for p in (ground, water)])}, open(os.path.join(folder, 'scenery.json'), 'w'))
    lines = []
    assert wet_rules.apply(folder, "t", firered(ROWS), log=lines.append), lines
    after = json.load(open(os.path.join(folder, 't_height.json')))['grid']
    walked = [(j, i) for z, row in enumerate(ROWS) for x, c in enumerate(row) if c == '.' for j in range(z * res, (z + 1) * res) for i in range(x * res, (x + 1) * res)]
    assert [(j, i) for j, i in walked if after[j][i] != grid[j][i]] == []
    faces = [t for _, _, t in world_fit.glb_triangles(os.path.join(folder, 't_bank.glb'), materials=True)]
    assert faces
    for t in faces:
        top = max(v[1] for v in t)
        assert abs(top - LAWN_AT) < 0.01, (top, t)
