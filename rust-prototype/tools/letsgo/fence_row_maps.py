"""The maps whose bare fence cells the triangle rule (area_rules.fence_cells_nothing_touches) reaches, read from a folder of made Let's Go files
(`assets/letsgo` of a shipped install): each map's height file holds the cover the importer set, its numbered scene files the triangles.
`bare(folder, fm)` is the rule's cells for one map with the triangles; `bare_by_box(folder, fm)` the same under the old box test."""
import glob
import json
import os

import area_rules
import register_areas
import world_fit


def _scenes(folder, mid):
    return [fp for fp in sorted(glob.glob(os.path.join(folder, mid + '_[0-9]*.glb')))]


def _inputs(folder, fm):
    mid = fm['id']
    hp = os.path.join(folder, mid + '_height.json')
    scenes = _scenes(folder, mid)
    if not os.path.exists(hp) or not scenes:
        return None
    cover = json.load(open(hp, encoding='utf-8'))['cover']
    mat_tris = [t for fp in scenes for t in world_fit.glb_triangles(fp, materials=True)]
    return cover, mat_tris


def bare(folder, fm):
    got = _inputs(folder, fm)
    return None if got is None else area_rules.fence_cells_nothing_touches(fm, got[0], area_rules.standing_triangles(got[1]))


def bare_by_box(folder, fm):
    got = _inputs(folder, fm)
    return None if got is None else area_rules.fence_cells_nothing_touches(fm, got[0], area_rules.standing_boxes(got[1]))


def maps_reached(folder):
    """{map id: (cells by triangle, cells by box)} for every map with files in `folder` whose triangle rule names a cell the old box test did not
    OR names any cell at all."""
    out = {}
    for mid, fm in sorted(register_areas.world().items()):
        tri = bare(folder, fm)
        if tri:
            out[mid] = (tri, bare_by_box(folder, fm))
    return out


if __name__ == '__main__':
    import sys
    for mid, (tri, box) in maps_reached(sys.argv[1]).items():
        print(mid, 'triangle', tri, 'box', box)
