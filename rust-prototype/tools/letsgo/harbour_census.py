"""The harbour census (design VERMILION-harbour-fix, "What was measured"): per FireRed cell, what a map's drawn files show.

usage: harbour_census.py <letsgo assets dir> [map id ...]     (default: vermilion ssanne_exterior)

Each cell is sampled 8 x 8. The classes (a cell counts once per class):
  A  walkable, and a water surface is the top surface of most of its samples
  B  walkable, and a standing thing (building, tree, fence, prop) is the top surface of most of its samples
  D  FireRed water, drawn as land (ground, paving, bridge, walk kinds are the top surface of most of its samples)
  E  FireRed water, with the harbour's own sea (`<map>_sea.glb`) drawn over Let's Go's sea (water of another file under it): two seas. (Let's Go's own
     wave layer over its sea, and the water round its sea rocks, are one design and not counted: the first reading counted them, 456 cells.)
  F  walkable, and the sample is a hole of the height map (the game draws its fall-back ground there)
and D_near: the D cells within two cells of a walkable cell (what an invisible wall is).
A count that is not zero is what the fix rules (R1 to R6) are measured by; the same classes belong in world_gaps_report.py.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import area_rules  # noqa: E402
import scenery_kinds  # noqa: E402
import terrain  # noqa: E402
import world_fit  # noqa: E402

N = 8


def census(assets, mid, fm):
    """{class: [cells]} for one map; `fm` is the map's world row (tiles, cells ...)."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    man = json.load(open(os.path.join(assets, 'scenery.json'), encoding='utf-8'))[mid]
    heights = json.load(open(os.path.join(assets, os.path.basename(man['heights'])), encoding='utf-8'))
    res = N
    layers = {}                 # (j, i) -> [(y, class, file)]
    for e in man['scenes']:
        path = os.path.join(assets, os.path.basename(e['path']))
        if not os.path.exists(path) or os.path.getsize(path) == 0:
            continue
        for _nodes, name, tri in world_fit.glb_triangles(path, materials=True):
            k = scenery_kinds.kind(name)
            if scenery_kinds.is_water(name):
                cls = 'water'
            elif k in scenery_kinds.STANDING:
                cls = 'standing'
            elif k in ('ground', 'paving', 'bridge', 'walk', 'rock') or scenery_kinds.is_walk(name) or scenery_kinds.is_bridge(name):
                cls = 'land'
            else:
                continue
            for j, i, y in terrain.cover(tri[0], tri[1], tri[2], res, w * res, h * res):
                layers.setdefault((j, i), []).append((round(float(y), 2), cls, os.path.basename(e['path'])))
    out = {c: [] for c in 'ABDEF'}
    hole_rows = heights.get('holes') or []
    hres = heights['res']
    for z in range(h):
        for x in range(w):
            ch = fm['tiles'][z][x]
            walk = area_rules.walkable(fm, x, z)
            water = ch == 'W'
            top = {'water': 0, 'standing': 0, 'land': 0, None: 0}
            surfaces = set()
            for dj in range(res):
                for di in range(res):
                    cell = layers.get((z * res + dj, x * res + di), [])
                    if not cell:
                        top[None] += 1
                        continue
                    y, cls, _ = max(cell)
                    top[cls] += 1
                    for yy, c, f in cell:
                        if c == 'water':
                            surfaces.add((yy, f))
            half = res * res / 2
            if walk and top['water'] > half:
                out['A'].append((x, z))
            if walk and top['standing'] > half:
                out['B'].append((x, z))
            if water and top['land'] + top['standing'] > half:
                out['D'].append((x, z))
            files = {f for _, f in surfaces}
            if water and any(f.endswith('_sea.glb') for f in files) and any(not f.endswith('_sea.glb') for f in files):
                out['E'].append((x, z))
            if walk and hole_rows:
                n = 0
                for dj in range(hres):
                    for di in range(hres):
                        if hole_rows[z * hres + dj][x * hres + di] == '1':
                            n += 1
                if n > hres * hres / 2:
                    out['F'].append((x, z))
    near = []
    walk_cells = {(x, z) for z in range(h) for x in range(w) if area_rules.walkable(fm, x, z)}
    for x, z in out['D']:
        if any((x + dx, z + dz) in walk_cells for dx in range(-2, 3) for dz in range(-2, 3)):
            near.append((x, z))
    out['D_near'] = near
    return out


def main(argv):
    import import_letsgo_field as field
    assets = argv[1]
    maps = argv[2:] or ['vermilion', 'ssanne_exterior']
    world = field.world()
    for mid in maps:
        c = census(assets, mid, world[mid])
        print(mid, ' '.join('%s=%d' % (k, len(v)) for k, v in sorted(c.items())), flush=True)
        for k, v in sorted(c.items()):
            print('  %s first: %s' % (k, v[:6]))


def ship_rooms_in(plans, say=lambda line: None):
    """The count over some room plans (the file's `rooms` table): cabin doors, portholes kept and stairs of every S.S. ANNE room."""
    total = {'cabin door': 0, 'porthole': 0, 'stairs': 0}
    for name in sorted(n for n in plans if n.startswith('SSAnne_')):
        # a stairs piece is named by the way its stair warps go (rooms.rs plan_kind, D-965): "stairs up" or "stairs down", or plain "stairs" (no warp onto it)
        count = {k: sum(1 for p in plans[name] if p['kind'] == k or (k == 'stairs' and p['kind'] in ('stairs up', 'stairs down'))) for k in total}
        for k, v in count.items():
            total[k] += v
        say('  %-24s doors %2d  portholes %2d  stairs %d' % (name, count['cabin door'], count['porthole'], count['stairs']))
    return total


def ship_faults(got, held):
    """What the census holds against a count: the faults as lines, none for a count as good as the held one (W10: this is the census's rule)."""
    faults = []
    if got['cabin door'] < held['doors_at_least']:
        faults.append('cabin doors %d, at least %d held' % (got['cabin door'], held['doors_at_least']))
    if got['stairs'] < held['stairs_at_least']:
        faults.append('stairs %d, at least %d held' % (got['stairs'], held['stairs_at_least']))
    if got['porthole'] > held['portholes_at_most']:
        faults.append('portholes %d, at most %d held' % (got['porthole'], held['portholes_at_most']))
    return faults


def ship_rooms(proto):
    """S12: the S.S. ANNE's rooms, one line each, from the room plans the game draws (room-plans.json): the ways through drawn as a made door, the
    portholes kept (S4 takes none from a wall that holds a door), and the stairs. A count that gets worse is a fault."""
    plans = json.load(open(os.path.join(proto, 'room-plans.json'), encoding='utf-8'))['rooms']
    total = ship_rooms_in(plans, lambda line: print(line, flush=True))
    print('ship rooms: doors %d, portholes kept %d, stairs %d' % (total['cabin door'], total['porthole'], total['stairs']), flush=True)
    return total


if __name__ == '__main__':
    main(sys.argv)
    ship_rooms(os.path.normpath(os.path.join(HERE, '..', '..')))
