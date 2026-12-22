"""sea-edge-overlap: how far a map's own sea sheet reaches past each edge, cell by cell along the edge, for the game's border fill.

Let's Go's sea sheet of a map often runs a tile or two past the map's edge (Route 14's reaches 1.8 tiles past its right edge and past its bottom). The game's border
fill draws its own sea quads (the owner's water look) from the first cell past the edge, so the two translucent sheets lay over each other at one level and ended
in straight seams. The scenery entry now says, for each side, the runs of cells along the edge whose sheet covers the first `reach` cells past it (`sea_reach`:
{side: [[first, last, reach], ...]}); the fill leaves those cells to the sheet. Only whole cells count (the floor of the sheet's reach). Standard library."""
import math

import over_neighbour
import scenery_kinds
import world_fit

FLAT = 0.02


def runs(by_cell):
    """[[first, last, reach], ...] for a {cell along the edge: reach} map, equal neighbours joined."""
    out = []
    for c in sorted(by_cell):
        r = by_cell[c]
        if r < 1:
            continue
        if out and out[-1][1] == c - 1 and out[-1][2] == r:
            out[-1][1] = c
        else:
            out.append([c, c, r])
    return out


def reach_of(triangles, w, h):
    """The `sea_reach` of flat water triangles ((x, y, z) x3, tiles; `triangles` already the water ones) of a w x h map: {side: runs}, empty sides left out."""
    by = {'left': {}, 'right': {}, 'up': {}, 'down': {}}
    for t in triangles:
        ys = [v[1] for v in t]
        if max(ys) - min(ys) > FLAT:
            continue
        xs = [v[0] for v in t]
        zs = [v[2] for v in t]
        cx, cz = round(sum(xs) / 3), round(sum(zs) / 3)
        spans = []
        if 0 <= cz < h:
            spans.append(('right', cz, math.floor(max(xs) - (w - 0.5))))
            spans.append(('left', cz, math.floor(-0.5 - min(xs))))
        if 0 <= cx < w:
            spans.append(('down', cx, math.floor(max(zs) - (h - 0.5))))
            spans.append(('up', cx, math.floor(-0.5 - min(zs))))
        for side, cell, r in spans:
            if r >= 1 and r > by[side].get(cell, 0):
                by[side][cell] = r
    return {s: runs(c) for s, c in by.items() if runs(c)}


def apply(out, entry, fm, log=print, mid=''):
    """Set entry['sea_reach'] from the map's own scene files as they are now (after every pass that cuts or lays water); drop the key when there is none."""
    import os
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    tris = []
    for e in entry.get('scenes', []):
        f = os.path.join(out, os.path.basename(e['path']))
        if not os.path.exists(f) or not over_neighbour.is_glb(f):
            continue
        for _, mat, t in world_fit.glb_triangles(f, materials=True):
            if scenery_kinds.kind((mat or '').split('|')[0]) == 'water':
                tris.append(t)
    got = reach_of(tris, w, h)
    if got:
        entry['sea_reach'] = got
        log('%s: sea reach: its own sea sheet covers cells past the edge on %s, the border fill leaves them to it' % (mid, ', '.join(sorted(got))))
    else:
        entry.pop('sea_reach', None)
    return got
