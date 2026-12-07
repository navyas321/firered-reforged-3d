#!/usr/bin/env python3
"""Census of the outdoor stand-in buildings of a Let's Go import (receipts #7, the owner's finds of 2026-12-05).

  stand_in_census.py ASSETS_LETSGO_DIR [--map route4] [--json out.json]

Reads <dir>/scenery.json, every map's building scenes (letsgo/<map>_<n>.glb with `building`) and <map>_height.json, and lists:
  below-ground  every part of a building with a vertex lower than the fitted ground (how the Route 4 Center's floor sticks out);
                `buried` = the whole part is under it, `cuts` = it crosses the ground
  open-sheet    every material of a building drawn from one side only whose triangles form no closed shell (the Route 2 gate's
                door leaf): its edges that belong to one triangle only, as a share of all
Nothing is changed. The importer's rules (area_rules.buried_parts, gf2glb's sheet materials) are what remove what this finds.
"""
import argparse, json, os, sys
from collections import defaultdict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))

EPS = 0.02          # a vertex this far under the ground is under it
OPEN_SHARE = 0.5    # a material is a sheet when more than this share of its edges belong to one triangle only


def sample(res, grid, x, z):
    H, W = len(grid), len(grid[0])
    gx = min(max((x + 0.5) * res - 0.5, 0), W - 1)
    gz = min(max((z + 0.5) * res - 0.5, 0), H - 1)
    x0, z0 = int(gx), int(gz)
    x1, z1 = min(x0 + 1, W - 1), min(z0 + 1, H - 1)
    fx, fz = gx - x0, gz - z0
    top = grid[z0][x0] * (1 - fx) + grid[z0][x1] * fx
    bottom = grid[z1][x0] * (1 - fx) + grid[z1][x1] * fx
    return top * (1 - fz) + bottom * fz


def below_ground(tris, ground):
    """tris: [(name, material, [(x,y,z)*3])] -> {material: (lowest vertex minus ground, highest, vertices under, vertices)}."""
    out = defaultdict(lambda: [9e9, -9e9, 0, 0])
    for _n, mat, tri in tris:
        for v in tri:
            d = v[1] - ground(v[0], v[2])
            r = out[mat]
            r[0] = min(r[0], d); r[1] = max(r[1], d); r[3] += 1
            if d < -EPS:
                r[2] += 1
    return {m: tuple(r) for m, r in out.items()}


def open_share(tris):
    """Share of a material's edges that belong to one triangle only (0 = closed shell, 1 = loose sheet)."""
    edges = defaultdict(int)
    q = lambda v: (round(v[0], 3), round(v[1], 3), round(v[2], 3))
    for _n, _m, tri in tris:
        a, b, c = (q(v) for v in tri)
        for e in ((a, b), (b, c), (c, a)):
            edges[tuple(sorted(e))] += 1
    return sum(1 for n in edges.values() if n == 1) / len(edges) if edges else 0.0


def census(assets, only=None):
    import world_fit
    sc = json.load(open(os.path.join(assets, 'scenery.json'), encoding='utf-8'))
    maps = sc.get('maps', sc)
    found = []
    for mp, e in sorted(maps.items()):
        if only and mp != only:
            continue
        hp = os.path.join(assets, os.path.basename(e['heights']))
        if not os.path.exists(hp):
            continue
        h = json.load(open(hp, encoding='utf-8'))
        ground = lambda x, z, h=h: sample(h['res'], h['grid'], x, z)
        for s in e['scenes']:
            if not s.get('building'):
                continue
            path = os.path.join(assets, os.path.basename(s['path']))
            tris = world_fit.glb_triangles(path, materials=True)
            for mat, (lo, hi, under, n) in sorted(below_ground(tris, ground).items()):
                if under:
                    found.append(dict(census='below-ground', map=mp, scene=os.path.basename(s['path']), material=mat, lowest=round(lo, 2),
                                      highest=round(hi, 2), vertices_under=under, vertices=n, buried=hi <= EPS))
            by_mat = defaultdict(list)
            for t in tris:
                by_mat[t[1]].append(t)
            for mat, ts in sorted(by_mat.items()):
                share = open_share(ts)
                if share > OPEN_SHARE:
                    found.append(dict(census='open-sheet', map=mp, scene=os.path.basename(s['path']), material=mat, triangles=len(ts), open_edges=round(share, 2)))
    return found


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('assets')
    ap.add_argument('--map')
    ap.add_argument('--json')
    a = ap.parse_args()
    found = census(a.assets, a.map)
    for f in found:
        print(f)
    n1 = sum(1 for f in found if f['census'] == 'below-ground')
    print(f'{n1} below-ground material rows, {len(found) - n1} open-sheet rows')
    if a.json:
        json.dump(found, open(a.json, 'w', encoding='utf-8', newline='\n'), indent=1)


if __name__ == '__main__':
    main()
