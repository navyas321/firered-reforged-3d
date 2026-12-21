"""route22-slabs (BUG: huge flat brown slabs over Route 22's paths are Route 23's): a ground or rock piece of THIS map that lies past its edge over a cell the
NEIGHBOUR lets one walk on, and more than RISE above the neighbour's ground there, is cut away over that cell (wet_rules.cut_ground, by cells' edges).

`neighbour_ground_squares` only cuts over cells the neighbour draws the GAME's ground on (every sample a hole); where the neighbour draws its own model's ground no
square exists, and this map's cliff and rock pieces (Route 23's, 5.9 to 6.9 over Route 22's 3.3 to 4.5) ran on over it. It runs after every map is made, on the
files as written, so the neighbour's height file is final whichever map was made first (Route 22 is table order 3, Route 23 is 39; the Saffron connection, 43,
over Route 7, 26: the neighbour is the earlier one in both, and a later one is read the same way here)."""
import area_rules
import terrain

RISE = 0.6      # a piece this far above the walk it lies over is no ground of that walk (a step is 0.5)


def levels(fm, maps, heights, rise=RISE):
    """{cell (x, z) in `fm`'s frame, past its edge: the level above which a ground or rock piece goes} for every cell a neighbour lets one walk on.
    `heights`: {map id: its height file}. A neighbour with no height file gives nothing (its ground is not known)."""
    if fm.get('indoor') or fm.get('map_type') == 'MAP_TYPE_UNDERGROUND':
        return {}
    wa, ha = len(fm['tiles'][0]), len(fm['tiles'])
    out = {}
    for c in fm.get('connections') or []:
        nb, h = maps.get(c['map']), heights.get(c['map'])
        if nb is None or h is None or nb.get('indoor') or nb.get('map_type') == 'MAP_TYPE_UNDERGROUND':
            continue
        wb, hb, off = len(nb['tiles'][0]), len(nb['tiles']), c['offset']
        for zb in range(hb):
            for xb in range(wb):
                if not area_rules.walkable(nb, xb, zb):
                    continue
                cell = {'down': (xb + off, ha + zb), 'up': (xb + off, zb - hb), 'left': (xb - wb, zb + off), 'right': (wa + xb, zb + off)}[c['direction']]
                top = max(terrain.sample(h['res'], h['grid'], xb + dx, zb + dz) for dx in (-0.5, 0.0, 0.5) for dz in (-0.5, 0.0, 0.5))
                out[cell] = min(out.get(cell, top + rise), top + rise)
    return out
