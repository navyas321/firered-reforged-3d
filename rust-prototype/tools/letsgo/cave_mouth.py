"""BUG-3d511dda: a cave mouth that stands on the floor of an underground room is set into the wall at its door.

Let's Go's cave mouth (the gate of Route 2's hill) is a tunnel about 4 tiles wide and 3.9 deep: its door at one end, the tunnel running back into the hill. Set at the
way out of a small underground room (Diglett's Cave's two ends: floor 6 cells wide, one wall row behind the door) its legs and walls stand on cells one walks on and
the hero walks through them. The rule: when a mouth's scene file covers a cell one walks on (scenery_proof.standing_cells: the census's own half-cell measure, a
walk reaches the cell, a door's cells and the importer's own floor apart), the file is written again with its depth squashed about the door's face, by the first
of MOUTH_DEPTHS at which no cell one walks on has anything of the mouth over it. The door's face does not move, the mouth keeps its width and height: the hero
comes out of it as before, the room's floor is free. A mouth that covers no such cell (every other cave's) is not touched. Same result twice: after the squash
nothing of the mouth is over a walked cell, so the second run finds nothing to do."""
import glb_stage
import hashlib
import json
import math
import os
import struct

import area_rules
import glb_merge
import scenery_kinds
import scenery_proof
import terrain
import wet_rules
import world_fit

MOUTH_DEPTHS = (0.7, 0.55, 0.4, 0.3, 0.25)       # the depth kept, the first that frees the floor is taken
NEAR = 3.0                                        # a mouth's stand-in tile lies within this of its file's box


def _world_matrices(j):
    import numpy as np
    nodes = j['nodes']
    parent = {c: i for i, n in enumerate(nodes) for c in n.get('children', [])}
    cache = {}

    def of(i):
        if i not in cache:
            m = np.array(world_fit.node_matrix(nodes[i]), dtype=float)
            cache[i] = of(parent[i]) @ m if i in parent else m
        return cache[i]
    return [of(i) for i in range(len(nodes))]


def squashed(p, axis, pivot, k):
    """The point `p` (x, y, z in tiles) with its coordinate on `axis` (0 x, 2 z) moved to `k` times its distance from `pivot`."""
    q = list(p)
    q[axis] = pivot + (p[axis] - pivot) * k
    return tuple(q)


def squash_tris(tris, axis, pivot, k):
    return [tuple(squashed(v, axis, pivot, k) for v in t) for t in tris]


def door_side(fm, tile):
    """(axis, pivot) of the mouth at the stand-in `tile`: the axis (0 x, 2 z) along which one comes out of the room to the tile, and the coordinate of the tile's
    far face (the door's face: the tunnel stands on the room's side of it). None when no cell beside the tile is one walks on, or two are on different sides."""
    side = [(dx, dz) for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)) if area_rules.walkable(fm, tile[0] + dx, tile[1] + dz)]
    if len(side) != 1:
        return None
    dx, dz = side[0]
    return (0, tile[0] - dx * 0.5) if dx else (2, tile[1] - dz * 0.5)


MOUTH_ACROSS = 0.5      # the share of its width a mouth keeps where the cliff stands in front of its door


def recessed(fm, tile):
    """(axis, pivot, k) for the mouth at the cell `tile` whose door FireRed sets back in its cliff: a blocked cell stands a row or two out before the door,
    a column aside (Kindle Road's way to the Ember Spa, BUG-02976d80). The gate is over four cells wide, so that cliff covered half of it: it is narrowed
    across about its door. None for a mouth in a flat face of the cliff, or a way two cells wide."""
    if any(v != int(v) for v in tile):
        return None
    side = door_side(fm, (int(tile[0]), int(tile[1])))
    if side is None:
        return None
    axis, face = side
    out = 1 if tile[axis // 2] > face else -1      # the way from the wall to where one walks: the far side of the door's face
    x, z = int(tile[0]), int(tile[1])
    for r in (1, 2):
        for s in (-1, 1):
            cx, cz = (x + out * r, z + s) if axis == 0 else (x + s, z + out * r)
            if 0 <= cz < len(fm['tiles']) and 0 <= cx < len(fm['tiles'][0]) and fm['tiles'][cz][cx] == 'X':
                return (2 - axis, float(tile[1 - axis // 2]), MOUTH_ACROSS)
    return None


def _tris(path, cave=True):
    return [(mat, tri) for _, mat, tri in world_fit.glb_triangles(path, materials=True)
            if scenery_kinds.is_standing(mat, cave) and not scenery_kinds.is_floor_face(mat, terrain.tri_normal_y(tri), cave)]


def _samples(tri_lists, ground_at):
    """{cell: {samples}} of the standing triangles `tri_lists` (the census's own sampler)."""
    out = {}
    for tris in tri_lists:
        for _, tri in tris:
            g = ground_at(sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3)
            for sx, sz in world_fit.low_samples(tri, g):
                out.setdefault((sx // world_fit.SUB, sz // world_fit.SUB), set()).add((sx, sz))
    return out


def plan(files, mouth, fm, maps, ground_at, tile):
    """What the rule does to the mouth scene `mouth` of `files` on the map `fm`: None (nothing), or the (axis, pivot, k) to write it with. The mouth is judged with
    every other scene of the map as the census judges the map."""
    side = door_side(fm, tile)
    if side is None:
        return None
    axis, pivot = side
    door = {tuple(c) for e in world_fit.entries(fm, maps) for c in e['cells']}
    others = [_tris(f) for f in files if f != mouth]
    own = _tris(mouth)
    reach = area_rules.reached(fm, maps)

    def under(tris):
        return {c for c, ss in _samples([tris], ground_at).items() if area_rules.walkable(fm, *c) and c in reach and c not in door}

    flagged = set(scenery_proof.standing_cells(fm, maps, _samples(others + [own], ground_at), door))
    if not flagged & under(own):
        return None
    for k in MOUTH_DEPTHS:
        if not under(squash_tris_labelled(own, axis, pivot, k)):
            return axis, pivot, k
    return None


def squash_tris_labelled(tris, axis, pivot, k):
    return [(m, tuple(squashed(v, axis, pivot, k) for v in t)) for m, t in tris]


def write_squashed(path, axis, pivot, k):
    """The scene file at `path` written again with the z (or x) of every vertex squashed (`squashed`), in the units the file holds them in; every other byte is kept and
    the accessors' bounds are written again."""
    import numpy as np
    j, b = glb_merge.read(path)
    b = bytearray(b)
    mats = _world_matrices(j)
    done = set()
    for ni, node in enumerate(j['nodes']):
        if 'mesh' not in node:
            continue
        for prim in j['meshes'][node['mesh']]['primitives']:
            ai = prim['attributes']['POSITION']
            if ai in done:
                continue
            done.add(ai)
            acc = j['accessors'][ai]
            view = j['bufferViews'][acc['bufferView']]
            if view.get('byteStride', 12) != 12 or acc['type'] != 'VEC3' or acc['componentType'] != 5126:
                continue
            start = view.get('byteOffset', 0) + acc.get('byteOffset', 0)
            values = list(struct.unpack_from('<%df' % (acc['count'] * 3), b, start))
            m = mats[ni]
            inv = np.linalg.inv(m)
            for i in range(acc['count']):
                world = tuple(float(c) for c in (m @ np.array([values[3 * i], values[3 * i + 1], values[3 * i + 2], 1.0]))[:3])
                new = squashed(world, axis, pivot, k)
                back = inv @ np.array([new[0], new[1], new[2], 1.0])
                values[3 * i:3 * i + 3] = [float(back[0]), float(back[1]), float(back[2])]
            struct.pack_into('<%df' % (acc['count'] * 3), b, start, *values)
            cols = list(zip(values[0::3], values[1::3], values[2::3]))
            acc['min'] = [min(c[i] for c in cols) for i in range(3)]
            acc['max'] = [max(c[i] for c in cols) for i in range(3)]
    js = json.dumps(j, separators=(',', ':')).encode()
    js += b' ' * ((4 - len(js) % 4) % 4)
    data = struct.pack('<III', 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(b)) + struct.pack('<II', len(js), 0x4E4F534A) + js + struct.pack('<II', len(b), 0x004E4942) + bytes(b)
    tmp = path + '.part'
    with open(tmp, 'wb') as f:
        f.write(data)
    glb_stage.again(os.replace, tmp, path)


def _tile_of(entry, path, fm):
    """The stand-in tile of the cave mouth drawn in `path`: of the entry's cave stand-ins (fit.standins), the one nearest the file's box."""
    xs, zs = [], []
    for _, mat, tri in world_fit.glb_triangles(path, materials=True):
        xs += [v[0] for v in tri]
        zs += [v[2] for v in tri]
    if not xs:
        return None
    best = None
    for s in entry.get('fit', {}).get('standins', []):
        if s.get('kind') != 'cave':
            continue
        t = tuple(s['tile'])
        d = max(min(xs) - t[0], t[0] - max(xs), min(zs) - t[1], t[1] - max(zs), 0.0)
        if d <= NEAR and (best is None or d < best[0]):
            best = (d, t)
    return best[1] if best else None


def _narrow_recessed(out, mid, fm, manifest, mpath, log):
    """`recessed` over one outdoor map's mouth scenes."""
    entry = manifest[mid]
    wrote = 0
    for s in entry['scenes']:
        path = os.path.join(out, os.path.basename(s['path']))
        tile = _tile_of(entry, path, fm) if s.get('mouth') and not s.get('narrowed') and os.path.exists(path) else None
        got = None if tile is None else recessed(fm, tile)
        if got is None:
            continue
        write_squashed(path, *got)
        s['narrowed'] = True
        s['sha256'] = hashlib.sha256(open(path, 'rb').read()).hexdigest()
        wrote += 1
        log('%s: the cave mouth at %s stands back in the cliff: narrowed to %.2f of its width' % (mid, list(tile), got[2]))
    if not wrote:
        return False
    with open(mpath + '.part', 'w', encoding='utf-8') as fh:
        json.dump(manifest, fh, indent=1)
    glb_stage.again(os.replace, mpath + '.part', mpath)
    return True


def apply(out, mid, fm, log=print, maps=None):
    """The rule on one map of `out` (the map's own manifest, wet_rules.MANIFEST): each scene named a mouth of an underground map that covers a walked cell is written
    again squashed, its sha256 set in the entry. True when a file was written."""
    mpath = os.path.join(out, wet_rules.MANIFEST)
    manifest = json.load(open(mpath, encoding='utf-8'))
    entry = manifest[mid]
    if fm.get('map_type') != 'MAP_TYPE_UNDERGROUND':
        return _narrow_recessed(out, mid, fm, manifest, mpath, log)
    hpath = os.path.join(out, mid + '_height.json')
    if not entry.get('cave') or fm.get('map_type') != 'MAP_TYPE_UNDERGROUND' or not os.path.exists(hpath) or not any(s.get('mouth') for s in entry['scenes']):
        return False
    hj = json.load(open(hpath, encoding='utf-8'))
    walls = area_rules.with_closed_ledges_as_wall(fm)[0]
    ground_at = lambda x, z: terrain.sample(hj['res'], hj['grid'], x, z)     # noqa: E731
    paths = [os.path.join(out, os.path.basename(s['path'])) for s in entry['scenes']]
    paths = [p for p, s in zip(paths, entry['scenes']) if os.path.exists(p) and not scenery_proof.is_importer_floor(s['path'])]
    wrote = 0
    for s in entry['scenes']:
        if not s.get('mouth'):
            continue
        path = os.path.join(out, os.path.basename(s['path']))
        tile = _tile_of(entry, path, walls) if os.path.exists(path) else None
        if tile is None:
            continue
        got = plan(paths, path, walls, maps or {}, ground_at, tile)
        if got is None:
            continue
        axis, pivot, k = got
        write_squashed(path, axis, pivot, k)
        s['sha256'] = hashlib.sha256(open(path, 'rb').read()).hexdigest()
        wrote += 1
        log('%s: cave mouth set into the wall: the mouth at %s covered cells one walks on, its depth is now %.2f of what it was' % (mid, list(tile), k))
    if not wrote:
        return False
    with open(mpath + '.part', 'w', encoding='utf-8') as fh:
        json.dump(manifest, fh, indent=1)
    glb_stage.again(os.replace, mpath + '.part', mpath)
    return True
