"""fences-one-rule, design section 5: the Setup row's maps are the plan's own answer over the last release's made files, no import.

    python -B fence_plan_maps.py <assets/letsgo of an install> <world.json>

A map is named when the plan makes a run anew, takes a piece of the model's fence away, or a fence cell of it is in its walls file (the game's picket
stands there today)."""
import glob
import json
import os
import re
import sys

import area_rules
import fence_plan
import world_fit

RELEASED = ('pallet', 'route1')      # D-1338: released files no importer rule runs on; their fences stay with the game's scenery_fit


def pieces_of(folder, mid):
    """The model's fence pieces of a map's numbered scene files: the joined pieces of the triangles whose material names a fence, seen from above."""
    tris = []
    for path in glob.glob(os.path.join(folder, mid + '_*.glb')):
        if re.fullmatch(re.escape(mid) + r'_\d+\.glb', os.path.basename(path)):
            tris += [tuple((v[0], v[2]) for v in t) for _, m, t in world_fit.glb_triangles(path, materials=True) if 'fence' in (m or '').lower()]
    _, boxes = area_rules.fence_pieces(tris)
    return [dict(id=k, box=b) for k, b in sorted(boxes.items())]


def changes(fm, pieces, walls):
    """Whether the plan changes what the release shows on a map, and why: a list, empty for a map that stays."""
    got = fence_plan.fence_plan(fm, pieces, lambda x, z: 0.0)
    why = []
    if any(r['source'] == 'made' for r in got['runs']):
        why.append('made run')
    if got['taken']:
        why.append('piece taken')
    if set(got['cells']) & set(walls):
        why.append('cell in the walls file')
    return why


def main(folder, world):
    named = {}
    for fm in json.load(open(world, encoding='utf-8'))['maps']:
        mid = fm['id']
        if mid in RELEASED or fm.get('indoor') or fm.get('map_type') == 'MAP_TYPE_UNDERGROUND' or not os.path.exists(os.path.join(folder, mid + '_height.json')):
            continue
        walls = os.path.join(folder, mid + '_walls.json')
        walls = {tuple(c) for c in json.load(open(walls, encoding='utf-8')).get('cells', [])} if os.path.exists(walls) else set()
        why = changes(fm, pieces_of(folder, mid), walls)
        if why:
            named[mid] = why
    return named


if __name__ == '__main__':
    got = main(*sys.argv[1:3])
    for mid, why in sorted(got.items()):
        print(mid, ', '.join(why))
    print(json.dumps(sorted(got)))
