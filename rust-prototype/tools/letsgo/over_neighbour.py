"""route22-slabs (huge flat brown slabs over Route 22's paths are Route 23's): EACH MAP DRAWS ITS OWN CELLS. A ground or rock piece of THIS map that lies past its
edge over a cell the NEIGHBOUR draws itself (a cell one walks on, or a blocked cell its height file covers, cover >= COVERED) and more than RISE above the
neighbour's ground there is cut away over that cell (wet_rules.cut_ground, by the cells' edges); what stands on ground that went goes with it (take_trees: a tree, a
hedge, a boulder). The step the cut leaves on the border line gets its face from riser_skirt.apply (riser_skirt.border_faces), the ONE place a border's face is
made: every border once, by the later map of the pair, on the files as the water pass left them.

`neighbour_ground_squares` only cuts over cells the neighbour draws the GAME's ground on (every sample a hole); where the neighbour draws its own model's ground no
square exists. The pass runs after all maps are made, on the neighbour's final height file, so the order of the two maps does not matter (Route 22 is table order 3,
Route 23 is 39; the Saffron connection, 43, over Route 7, 26)."""
import json
import os

import area_rules
import scenery_kinds
import terrain
import view_set
import world_fit

RISE = 0.6          # a piece this far above the neighbour's ground is no ground of that map (a step is 0.5)
COVERED = 0.5       # a blocked cell the neighbour's height file covers at least this much is drawn by the neighbour itself


def _drawn_by_neighbour(nb, h, xb, zb):
    if area_rules.walkable(nb, xb, zb):
        return True
    cover = h.get('cover')
    return bool(cover) and zb < len(cover) and xb < len(cover[zb]) and cover[zb][xb] >= COVERED


def levels(fm, maps, heights, rise=RISE, owners=None):
    """{cell (x, z) in `fm`'s frame, past its edge: the level above which a ground or rock piece goes} for every cell a neighbour draws itself. `heights`: anything with
    .get(map id) -> its height file or None. `owners`, when given, is filled with {cell: the neighbour's id}. A neighbour with no height file gives nothing."""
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
                if not _drawn_by_neighbour(nb, h, xb, zb):
                    continue
                cell = {'down': (xb + off, ha + zb), 'up': (xb + off, zb - hb), 'left': (xb - wb, zb + off), 'right': (wa + xb, zb + off)}[c['direction']]
                top = max(terrain.sample(h['res'], h['grid'], xb + dx, zb + dz) for dx in (-0.5, 0.0, 0.5) for dz in (-0.5, 0.0, 0.5))
                if cell not in out or top + rise < out[cell]:
                    out[cell] = top + rise
                    if owners is not None:
                        owners[cell] = c['map']
    return out


def paved_cells(files, up=0.5):
    """indigo-floating-steps: the cells (x, z) a map draws PAVING on: an up-facing triangle (normal y over `up`) of a paving material (scenery_kinds kind 'paving')
    of its made files lies on them (a triangle counts for every cell its box reaches, as wet_rules.GroundAt)."""
    import math
    out = set()
    for f in files:
        for _, mat, t in world_fit.glb_triangles(f, materials=True):
            own = (mat or '').split('|')[0]
            if scenery_kinds.kind(own) != 'paving':
                continue
            a, b, c = t
            ny = (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2])
            area2 = math.sqrt(sum(q * q for q in ((b[1] - a[1]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[1] - a[1]),
                                                  (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]),
                                                  (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]))))
            if area2 == 0 or abs(ny) / area2 <= up:
                continue
            for cx in range(int(math.floor(min(v[0] for v in t) + 0.5 + 1e-6)), int(math.ceil(max(v[0] for v in t) + 0.5 - 1e-6))):
                for cz in range(int(math.floor(min(v[2] for v in t) + 0.5 + 1e-6)), int(math.ceil(max(v[2] for v in t) + 0.5 - 1e-6))):
                    out.add((cx, cz))
    return out


def paved_levels(fm, maps, paved, owners=None):
    """indigo-floating-steps: {cell (x, z) in `fm`'s frame, past its edge: float('-inf')} for every cell a CONNECTED neighbour draws paving on (`paved`: {map id: the
    set of cells paved_cells gives, in that map's frame}) and walks on or draws itself (`_drawn_by_neighbour` is the levels() test, kept by the caller: only cells
    of `levels` are given). A stair or paving piece of this map over such a cell goes whatever its height (no RISE test): the neighbour's paving is the floor there,
    and a tread of this map's own stairs standing over it floats. `owners`, when given, is filled with {cell: the neighbour's id}."""
    if fm.get('indoor') or fm.get('map_type') == 'MAP_TYPE_UNDERGROUND':
        return {}
    wa, ha = len(fm['tiles'][0]), len(fm['tiles'])
    out = {}
    for c in fm.get('connections') or []:
        nb = maps.get(c['map'])
        cells = paved.get(c['map'])
        if nb is None or not cells:
            continue
        wb, hb, off = len(nb['tiles'][0]), len(nb['tiles']), c['offset']
        for xb, zb in cells:
            if not (0 <= xb < wb and 0 <= zb < hb):
                continue
            cell = {'down': (xb + off, ha + zb), 'up': (xb + off, zb - hb), 'left': (xb - wb, zb + off), 'right': (wa + xb, zb + off)}[c['direction']]
            out[cell] = float('-inf')
            if owners is not None:
                owners[cell] = c['map']
    return out


def unconnected_levels(fm, maps, mid, owners=None):
    """route6-under-saffron: {cell (x, z) in `fm`'s frame, outside `fm`'s own cells: float('-inf')} for every cell of a map the game DRAWS beside this one although FireRed
    does not connect the two (view_set.drawn_not_connected: the set presentation::in_view draws, placed by the same graph walk; Saffron Connection lands on Route 6's north
    edge, their gates between). The two maps' heights have no common level across a gate: EVERYTHING of this map's past its edge that stands over such a cell goes (no
    RISE test), except over its water cells (its sea is drawn there and what this map shows of the far shore stays). `owners`, when given, is filled with {cell: the other map's id}."""
    if fm.get('indoor') or fm.get('map_type') == 'MAP_TYPE_UNDERGROUND':
        return {}
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    out = {}
    for nid, (ox, oz) in view_set.drawn_not_connected(maps, mid):
        nb = maps[nid]
        if nb.get('map_type') == 'MAP_TYPE_UNDERGROUND':
            continue
        for zb in range(len(nb['tiles'])):
            for xb in range(len(nb['tiles'][0])):
                if nb['tiles'][zb][xb] == 'W':
                    continue        # a water cell: that map draws its own sea there and the far shore of this map's view stays (nothing is opened)
                cell = (xb + ox, zb + oz)
                if 0 <= cell[0] < w and 0 <= cell[1] < h or cell in out:
                    continue
                out[cell] = float('-inf')
                if owners is not None:
                    owners[cell] = nid
    return out


class Heights:
    """The height files of `out`, each read once and only when asked for."""

    def __init__(self, out):
        self.out, self.got = out, {}

    def get(self, mid):
        if mid not in self.got:
            path = os.path.join(self.out, mid + '_height.json')
            self.got[mid] = json.load(open(path, encoding='utf-8')) if os.path.exists(path) else None
        return self.got[mid]


def is_glb(path):
    """Whether the file starts with the glb magic (a made-up file of a test that has none is left alone; every other fault stops the run)."""
    with open(path, 'rb') as f:
        return f.read(4) == b'glTF'
