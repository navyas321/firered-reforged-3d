"""A cliff's top a tile up is no wall's foot: Victory Road 1F's own model, its floor and level faces read as the importer reads them, asked of the drop step's own
rule (skipped without the game files)."""
import os
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import terrain  # noqa: E402
from gf2glb import decode_vertices  # noqa: E402

CELLS = ((5, 5), (6, 4))


def test_victory_road_1fs_cliff_tops_over_walked_cells_go(tmp_path):
    romfs = os.environ.get('FIRERED_LETSGO_ROMFS')
    if not romfs or not os.path.isdir(romfs):
        pytest.skip('FIRERED_LETSGO_ROMFS is not set')
    import import_letsgo_field as imp
    import register_areas
    fm = register_areas.world()['victory_road_1f']
    models = imp.Models(romfs, str(tmp_path))
    seen = 0
    for row in imp.plan()['victory_road_1f']:
        rec = models.get(row['area'], row['model'], (row['root'][0], row['root'][1], imp.SCALE))
        m, (tx, tz, s) = rec['m'], rec['root']
        floors = terrain.floor_face_keys(m, rec['root'], imp.cave_floor(fm, m, rec['root']))
        level = terrain.floor_face_keys(m, rec['root'], normal=area_rules.LEVEL_TOP)
        for grp in m['groups']:
            cols = decode_vertices(m['meshes'][grp['mesh']])[1]
            for poly in m['meshes'][grp['mesh']]['polys']:
                f = poly['faces']
                for t in range(0, len(f) - 2, 3):
                    p = [cols[0][f[t + k]] for k in range(3)]
                    c = (sum(q[0] for q in p) / 3, sum(q[2] for q in p) / 3, max(q[1] for q in p), [(q[0], q[2]) for q in p])
                    cell = area_rules.cell_of(c[0] * s + tx, c[1] * s + tz)
                    key = (round(c[0], 3), round(c[1], 3), round(c[2], 3))
                    if cell not in CELLS or key not in level or key in floors or c[2] * s < 0.9:
                        continue
                    seen += 1
                    assert area_rules.wall_on_floor_goes(fm, cell, c, floors, s, tx, tz, level), (cell, [(q[0] * s + tx, q[2] * s + tz) for q in p])
    assert seen >= 4, seen


def test_the_importer_hands_the_level_faces_to_the_drop_step():
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8') as fh:
        src = fh.read()
    assert 'normal=area_rules.LEVEL_TOP' in src and 'floor_keys, s, tx, tz, level_keys)' in src and 'level_keys=level_keys):' in src
