"""Landmarks drawn once at their entry: a census of an import folder (a tool, no gate).

Let's Go draws a Pokemon Center, a Mart and a Gym with their own wall materials (bldg_pc_wall..., bldg_shop_wall..., bldg_gym_wall...).
Each town of FireRed has one entry (a warp into <town>_center, <town>_mart, <town>_gym) per landmark. The importer must draw each landmark
ONCE, at its entry: not twice (a leftover copy of the model's own landmark standing on another building or beyond the map's edge) and not
none. This counts the drawn copies of each kind in a town's files and sets them beside the entries FireRed has.

usage: python -I landmark_census.py <world.json> <assets/letsgo folder> [town ...]
"""
import glob
import math
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

KINDS = (('bldg_pc_', 'pc', 'center'), ('bldg_shop_', 'shop', 'mart'), ('bldg_gym_', 'gym', 'gym'))
GAP = 1.5       # tiles: wall triangles of one landmark lie within this of each other; two landmarks stand further apart


def kind_of(material):
    """'pc', 'shop' or 'gym' for the wall material of a landmark (bldg_pc_wall01_com ...), else None."""
    m = (material or '').split('|')[0].lower()
    if 'wall' not in m:
        return None
    return next((k for pre, k, _ in KINDS if m.startswith(pre) or m.startswith('com' + pre)), None)


def clusters(points, gap=GAP):
    """The groups of points (x, z) that lie within `gap` of one another, chained: one group is one drawn building."""
    pts = list(points)
    parent = list(range(len(pts)))

    def find(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i
    cell = {}
    for i, (x, z) in enumerate(pts):
        cell.setdefault((math.floor(x / gap), math.floor(z / gap)), []).append(i)
    for (cx, cz), members in cell.items():
        for dx in (-1, 0, 1):
            for dz in (-1, 0, 1):
                for j in cell.get((cx + dx, cz + dz), ()):
                    for i in members:
                        if i < j and math.hypot(pts[i][0] - pts[j][0], pts[i][1] - pts[j][1]) <= gap:
                            parent[find(i)] = find(j)
    groups = {}
    for i in range(len(pts)):
        groups.setdefault(find(i), []).append(pts[i])
    return list(groups.values())


def drawn_copies(triangles):
    """{kind: number of buildings drawn} from [(material, (x, z))] (one middle per wall triangle)."""
    by_kind = {}
    for material, mid in triangles:
        k = kind_of(material)
        if k:
            by_kind.setdefault(k, []).append(mid)
    return {k: len(clusters(p)) for k, p in by_kind.items()}


def entries_of(town_map):
    """{kind: number of entries} the town's warps have into its centre, mart and gym."""
    out = {}
    for wp in town_map.get('warps', ()):
        for _, k, word in KINDS:
            if word in wp['map']:
                out[k] = out.get(k, 0) + 1
    return out


def verdict(entries, drawn):
    """(landmarks FireRed has, drawn once, drawn more than once, not drawn): the census's line for one town."""
    once = sum(1 for k, n in entries.items() if drawn.get(k, 0) == 1 and n == 1)
    more = sorted(k for k, n in entries.items() if drawn.get(k, 0) > n)
    none = sorted(k for k, n in entries.items() if drawn.get(k, 0) == 0)
    return sum(entries.values()), once, more, none


def town_triangles(folder, town):
    import world_fit
    out = []
    for p in sorted(glob.glob(os.path.join(folder, town + '_*.glb'))):
        if not re.fullmatch(re.escape(town) + r'_\d+\.glb', os.path.basename(p)):
            continue
        for _, material, tri in world_fit.glb_triangles(p, materials=True):
            if kind_of(material):
                out.append((material, (sum(q[0] for q in tri) / 3, sum(q[2] for q in tri) / 3)))
    return out


def main(argv):
    import json
    world = {m['id']: m for m in json.load(open(argv[1], encoding='utf-8'))['maps']}
    folder = argv[2]
    towns = argv[3:] or sorted(t for t, m in world.items() if m.get('map_type') in ('MAP_TYPE_TOWN', 'MAP_TYPE_CITY') and entries_of(m)
                               and os.path.exists(os.path.join(folder, t + '_0.glb')))
    total = [0, 0]
    for t in towns:
        have, once, more, none = verdict(entries_of(world[t]), drawn_copies(town_triangles(folder, t)))
        print(f'{t}: {have} landmarks, {once} drawn once' + (f', drawn more than once: {more}' if more else '') + (f', not drawn: {none}' if none else ''))
        total[0] += have
        total[1] += once
    print(f'TOTAL {total[0]} landmarks, {total[1]} drawn once')


if __name__ == '__main__':
    main(sys.argv)
