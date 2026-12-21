"""route22-slabs (huge flat brown slabs over Route 22's paths are Route 23's): EACH MAP DRAWS ITS OWN CELLS. A ground or rock piece of THIS map that lies past its
edge over a cell the NEIGHBOUR draws itself (a cell one walks on, or a blocked cell its height file covers, cover >= COVERED) and more than RISE above the
neighbour's ground there is cut away over that cell (wet_rules.cut_ground, by the cells' edges); what stands on ground that went goes with it (take_trees: a tree, a
hedge, a boulder); and where the cut leaves this map's level piece on the border line standing over the neighbour's ground, the border gets its face
(riser_skirt.border_faces, only for the borders that were cut).

`neighbour_ground_squares` only cuts over cells the neighbour draws the GAME's ground on (every sample a hole); where the neighbour draws its own model's ground no
square exists. The pass runs after all maps are made, on the neighbour's final height file, so the order of the two maps does not matter (Route 22 is table order 3,
Route 23 is 39; the Saffron connection, 43, over Route 7, 26)."""
import hashlib
import json
import os

import area_rules
import terrain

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


def border_face_file(out, mid, fm, entry, maps, heights, neighbours, log=print):
    """The faces of the borders of `mid` with `neighbours` (the ones a cut was made against), read after the cut, written to `<mid>_border.glb` and entered
    into `entry`'s scenes. riser_skirt.border_faces does the reading (a step over 0.25 between the two maps' ground along the line where they are not both open);
    its `standing` probe is given the files as they are after the cut. Returns the number of faces."""
    import riser_skirt
    read = riser_skirt.read_map(out, mid, entry, fm)
    if read is None:
        return 0
    m, looks, files = read
    made = {n: dict(res=heights.get(n)['res'], grid=heights.get(n)['grid']) for n in neighbours}
    only = dict(fm, connections=[c for c in fm['connections'] if c['map'] in made])

    def standing(x, z, lo, hi):
        return any(lo + riser_skirt.BORDER_INTERIOR < h < hi - riser_skirt.BORDER_INTERIOR for t in m.solid.at(x, z) for h in [riser_skirt._height_at(t, x, z)] if h is not None)
    faces = riser_skirt.border_faces(only, m.grid, m.res, maps, made, standing)
    if not faces:
        return 0
    import wet_rules
    fallback = lambda face: wet_rules.bank_material(files, face[4])
    groups = {}
    for face in faces:
        pick = looks.of(face, fallback)
        if pick is not None:
            groups.setdefault(pick, []).append(face)
    if not groups:
        return 0
    dst = os.path.join(out, '%s_border.glb' % mid)
    info = riser_skirt.write_skirt(dst, [((f, name), fs, looks.rate((f, name))) for (f, name), fs in groups.items()])
    entry['scenes'] = [e for e in entry['scenes'] if os.path.basename(e['path']) != os.path.basename(dst)]
    entry['scenes'].append(dict(path='letsgo/%s' % os.path.basename(dst), source='the face of the border where a neighbour\'s cells were cut (route22-slabs)',
                                sha256=hashlib.sha256(open(dst, 'rb').read()).hexdigest(), **info))
    log('%s: %d border face(s) where the neighbour\'s cells were cut' % (mid, sum(len(fs) for fs in groups.values())))
    return sum(len(fs) for fs in groups.values())
