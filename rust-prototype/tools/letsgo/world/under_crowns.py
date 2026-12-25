"""The cells a tree's crown covers at a person's height (layers/crowns.py keeps a person off them): a drawn part of a `tree` material that
crosses the cell's middle between knee and head above the ground there. Let's Go's cut tree (`iaigiri`) is the game's own thing and none."""
import json
import os

import numpy as np

from layers import crowns
from world import unseen

LOW, HIGH = 0.5, 1.5      # cells above the ground
MIDDLE = (0.47, 0.53)


def cells(drawn, walked, heights=None):
    """Sorted [(x, z)] of `walked` under a crown. `drawn`: [(material, (n, 3, 3) triangles in cells)] (unseen.parts, unseen.stood);
    `heights`: the zone's, in hundredths, else flat ground."""
    trees = [t for name, t in drawn if len(t) and 'tree' in name.lower() and 'iaigiri' not in name.lower()]
    if not trees:
        return []
    t = np.concatenate(trees)
    lo, hi = t.min(1), t.max(1)
    out = []
    for x, z in walked:
        px, pz = x + MIDDLE[0], z + MIDDLE[1]
        ground = heights[z][x] / 100 if heights else 0.0
        k = (lo[:, 0] <= px) & (hi[:, 0] >= px) & (lo[:, 2] <= pz) & (hi[:, 2] >= pz) & (hi[:, 1] >= ground + LOW) & (lo[:, 1] <= ground + HIGH)
        a, b, c = t[k, 0], t[k, 1], t[k, 2]
        d = (b[:, 2] - c[:, 2]) * (a[:, 0] - c[:, 0]) + (c[:, 0] - b[:, 0]) * (a[:, 2] - c[:, 2])
        ok = d != 0      # an upright card covers no cell
        a, b, c, d = a[ok], b[ok], c[ok], d[ok]
        s = ((b[:, 2] - c[:, 2]) * (px - c[:, 0]) + (c[:, 0] - b[:, 0]) * (pz - c[:, 2])) / d
        u = ((c[:, 2] - a[:, 2]) * (px - c[:, 0]) + (a[:, 0] - c[:, 0]) * (pz - c[:, 2])) / d
        inside = np.minimum(np.minimum(s, u), 1 - s - u) >= -1e-6
        y = (s * a[:, 1] + u * b[:, 1] + (1 - s - u) * c[:, 1])[inside]
        if ((y >= ground + LOW) & (y <= ground + HIGH)).any():
            out.append((x, z))
    return sorted(out)


def clear_layers(world, name, zone, rows, own=True):
    """Moves the people of `name`'s written layers off the cells under a crown, `rows` its placed pieces; -> [(event, from, to)]."""
    path = os.path.join(world, 'layers', name + '.json')
    if not os.path.isfile(path):
        return []
    with open(path, encoding='utf-8') as f:
        top = json.load(f)
    layers = [top] + top.get('also', [])
    walked = unseen.rows_of(zone, layers)[0]
    people = {tuple(c) for layer in layers for k, c in layer.get('cells', {}).items() if k.startswith('npc:')}
    if not people:
        return []
    glb = os.path.join(world, 'models', name + '.glb')
    drawn = unseen.parts(glb) if own and os.path.isfile(glb) else []
    read = {}
    for row in rows:
        if row['model'] not in read:
            read[row['model']] = unseen.parts(os.path.join(world, row['model']))
        drawn += [(material, unseen.stood(t, row)) for material, t in read[row['model']]]
    moved = crowns.clear(layers, walked, cells(drawn, people | walked, zone.get('heights')), [c for d in zone.get('doors', []) for c in d['cells']])
    if moved:
        with open(path, 'w', encoding='utf-8', newline='\n') as f:
            json.dump(top, f, separators=(',', ':'))
    return moved
