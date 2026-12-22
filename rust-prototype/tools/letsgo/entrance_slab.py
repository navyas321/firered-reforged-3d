"""gate-entrance-slab: a building's doorway fill is a thin slab in the doorway, not a box standing in the room behind it.

Let's Go draws the dark inside of a gate house's doorway as one box (material gate01_05_com, the node named ..._entrance): the door's width and height and the
room's whole depth (1 to 3 tiles). Seen from outside through the open doorway it reads as the dark room; seen with the house faded round the hero (the camera
behind the building) it stands as a solid black block as wide as the gate, in front of the wall's inner face (Viridian Forest's gate, Route 16's gates).
The rule: the box's depth along the way in (the axis of the nearest door cell of the map, the box's face on the door's side) is squashed to SLAB tiles about
that face. The door's face, the width and the height do not move; the piece stays in its scene file, so it fades with the house. A box that shares its mesh with other pieces (the gate02 doorways' frame) and a box already as thin
stay; a box with no door cell of the map within NEAR tiles is not touched. Same result twice: after the squash the box is already as thin as SLAB.
Standard library and numpy."""
import glb_stage
import hashlib
import json
import os
import struct

import cave_mouth
import glb_merge
import wet_rules

SLAB = 0.3          # the depth kept
NEAR = 4.0          # the nearest door cell of the map lies within this of the box's middle
MATERIAL = 'gate01_05_com'


def plan(lo, hi, doors):
    """(axis, pivot, k) for a box with corners `lo`, `hi` (x, y, z in tiles) and the map's door cells `doors` ((x, z) each), or None when no squash is wanted."""
    mid = ((lo[0] + hi[0]) / 2, (lo[2] + hi[2]) / 2)
    near = min(doors, key=lambda d: (d[0] - mid[0]) ** 2 + (d[1] - mid[1]) ** 2, default=None)
    if near is None or ((near[0] - mid[0]) ** 2 + (near[1] - mid[1]) ** 2) ** 0.5 > NEAR:
        return None
    dx, dz = near[0] - mid[0], near[1] - mid[1]
    axis, off = (0, dx) if abs(dx) > abs(dz) else (2, dz)
    low, high = lo[axis], hi[axis]
    if off < 0:
        pivot = low
    else:
        pivot = high
    at = near[0] if axis == 0 else near[1]
    if low < at < high:      # the door cell must be outside the box on that axis, else it is no way in from there
        return None
    depth = high - low
    if depth <= SLAB + 0.01:
        return None
    return axis, pivot, SLAB / depth


def boxes(path):
    """[(accessor index, world lo, world hi)] for every primitive of the scene file drawn in the doorway material."""
    import numpy as np
    j, b = glb_merge.read(path)
    mats = cave_mouth._world_matrices(j)
    found = {}
    for ni, node in enumerate(j['nodes']):
        if 'mesh' not in node:
            continue
        prims = j['meshes'][node['mesh']]['primitives']
        if len(prims) != 1:      # a mesh with other pieces beside the box (the gate02 doorway's frame) is no lone fill: not touched
            continue
        for prim in prims:
            if 'material' not in prim or not (j['materials'][prim['material']].get('name') or '').startswith(MATERIAL):
                continue
            ai = prim['attributes']['POSITION']
            vals = glb_merge.accessor_values(j, b, ai)[0]
            pts = np.array(vals, dtype=float).reshape(-1, 3)
            w = (np.c_[pts, np.ones(len(pts))] @ mats[ni].T)[:, :3]
            found[ai] = (tuple(w.min(0)), tuple(w.max(0)))
    return [(ai, lo, hi) for ai, (lo, hi) in sorted(found.items())]


def write_squashed(path, moves):
    """The scene file at `path` written again with the vertices of each accessor in `moves` ({accessor: (axis, pivot, k)}) squashed (cave_mouth.squashed), in the
    units the file holds them in; every other byte is kept and those accessors' bounds are written again."""
    import numpy as np
    j, b = glb_merge.read(path)
    b = bytearray(b)
    mats = cave_mouth._world_matrices(j)
    done = set()
    for ni, node in enumerate(j['nodes']):
        if 'mesh' not in node:
            continue
        for prim in j['meshes'][node['mesh']]['primitives']:
            ai = prim['attributes']['POSITION']
            if ai not in moves or ai in done:
                continue
            done.add(ai)
            axis, pivot, k = moves[ai]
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
                new = cave_mouth.squashed(world, axis, pivot, k)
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


def apply(out, mid, fm, log=print, maps=None):
    """The rule on one map of `out` (the map's own manifest, wet_rules.MANIFEST): each scene file with a doorway box deeper than SLAB is written again, its
    sha256 set in the entry. True when a file was written."""
    mpath = os.path.join(out, wet_rules.MANIFEST)
    manifest = json.load(open(mpath, encoding='utf-8'))
    entry = manifest[mid]
    doors = [tuple(wp['at']) for wp in fm.get('warps') or [] if wp.get('at')]
    if not doors:
        return False
    wrote = 0
    for s in entry['scenes']:
        path = os.path.join(out, os.path.basename(s['path']))
        if not s.get('building') or not os.path.exists(path):
            continue
        moves = {}
        for ai, lo, hi in boxes(path):
            got = plan(lo, hi, doors)
            if got is not None:
                moves[ai] = got
        if not moves:
            continue
        write_squashed(path, moves)
        s['sha256'] = hashlib.sha256(open(path, 'rb').read()).hexdigest()
        wrote += 1
        log('%s: %d doorway box(es) of %s set into the doorway (depth %.2f tile)' % (mid, len(moves), os.path.basename(path), SLAB))
    if not wrote:
        return False
    with open(mpath + '.part', 'w', encoding='utf-8') as fh:
        json.dump(manifest, fh, indent=1)
    glb_stage.again(os.replace, mpath + '.part', mpath)
    return True
