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
LIP = 0.25          # over a cell the neighbour walks, where this map's piece is cut, nothing of it stays more than this over the ground (riser_skirt.CENTRE_STEP)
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


def walked_past_edge(fm, maps):
    """The cells past `fm`'s edge, in its frame, that a neighbour's player walks on."""
    out = set()
    wa, ha = len(fm['tiles'][0]), len(fm['tiles'])
    for c in fm.get('connections') or []:
        nb = maps.get(c['map'])
        if nb is None:
            continue
        wb, hb, off = len(nb['tiles'][0]), len(nb['tiles']), c.get('offset', 0)
        for zb in range(hb):
            for xb in range(wb):
                if area_rules.walkable(nb, xb, zb):
                    out.add({'down': (xb + off, ha + zb), 'up': (xb + off, zb - hb), 'left': (xb - wb, zb + off), 'right': (wa + xb, zb + off)}[c.get('direction', 'down')])
    return out


def no_lips(level_of, walked, ground, rise=RISE):
    """viridian-west-exit-lips: `level_of` with the level of every walked cell that has a piece to cut brought down to LIP over the neighbour's ground: cut at
    `rise`, a block left its lower part standing on the walked cell as a torn step. `ground`: wet_rules.GroundAt of this map's files, before the cut."""
    out = dict(level_of)
    for c in walked & set(level_of):
        x, z = c
        tris = [t for i in (x - 1, x) for j in (z - 1, z) for t in ground.cells.get((i, j), ())]
        if any(abs(v[0] - x) <= 0.5 and abs(v[2] - z) <= 0.5 and v[1] > level_of[c] + 1e-6 for t in tris for v in t):
            out[c] = level_of[c] - rise + LIP
    return out


def drawn_levels(level_of):
    """indigo-floating-steps: {cell: float('-inf')} for every cell of `level_of` (the cells a neighbour draws itself, `levels`): a stair, paving or stone piece of this
    map over such a cell goes whatever its height (no RISE test) and whatever the cell wears: the neighbour's own ground is the floor there, and a tread of this map's
    own stairs standing over it floats. (What stays is a piece the neighbour's files lack and FireRed has there: a bridge deck over water, a building: neither stands over a
    cell the neighbour draws.)"""
    return {c: float('-inf') for c in level_of}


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
