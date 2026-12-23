"""Rule T (reports/design-no-plan-1222.md section 5, BUG-fe5e733b): a tree ends in leaves. Let's Go's forest has no crown for its thick trunk (its camera never
shows the tops), so a trunk its leaves do not close is cut and given a crown made from leaf fans by rule. Pure geometry in tiles, y up: a triangle is three
(x, y, z) points."""
import glb_stage
import json
import math
import statistics
import os
import struct

import area_rules
import glb_merge
import scenery_kinds
import world_fit

MAPS = ('viridian_forest', 'berry_forest', 'pattern_bush')      # the forest model's maps: its trunks have no crown of their own
NEAR_AXIS = 1.0        # a leaf this near the trunk's axis, horizontally, hides its end from that side
UNDER_TOP = 0.5        # leaves count from this far under the trunk's top
SIDES_HIDDEN = 6       # of eight directions
CROWN_OVER_FOOT = 4.5  # a map with no closed tree: the crown's height over the foot
ROOT_UNDER_CUT = 0.3
TILT = math.radians(10)    # each fan of the ring leans its outer end down by this
RING = 6
WALKED_CLEAR = 2.0     # no made leaf lies lower than this over a walked cell
LEAST_HEIGHT = 2.0     # a trunk that ends lower than this over its foot is no tree's: nothing under a person's height is cut or crowned


def part(name):
    """'trunk', 'leaf' or None for a scene material "material|picture": by the picture, never by the shade table the material half names (a forest's
    grass cards, road fence and undergrowth all lie on a `shadowtable` material). The thick trunk wears the floor's picture and goes by both."""
    material, _, picture = (name or '').lower().rpartition('|')
    if 'wood' in picture or 'miki' in picture or (material == 'shadowtable02_t' and picture == 'floor01_forest'):
        return 'trunk'
    if any(w in picture for w in ('grass', 'plant', 'fence', 'floor')):
        return None
    return 'leaf' if 'leaf' in picture or 'tree' in picture else None


def axis_of(trunk):
    pts = [v for t in trunk for v in t]
    return (min(p[0] for p in pts) + max(p[0] for p in pts)) / 2, (min(p[2] for p in pts) + max(p[2] for p in pts)) / 2


def top_of(tris):
    return max(v[1] for t in tris for v in t)


def _covers(tri, x, z):
    (ax, _, az), (bx, _, bz), (cx, _, cz) = tri
    d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
    if abs(d) < 1e-12:
        return False
    a = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d
    b = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d
    return min(a, b, 1 - a - b) >= -1e-9


def closed(trunk, leaves, top=None):
    """Whether the leaves hide the trunk's end: leaf lies over the trunk's middle above its top, and within NEAR_AXIS of its axis in SIDES_HIDDEN of eight
    directions between UNDER_TOP under the top and above it. No height limit: a short stump is judged too."""
    top = top_of(trunk) if top is None else top
    x, z = axis_of(trunk)
    if not any(_covers(t, x, z) and max(v[1] for v in t) >= top for t in leaves):
        return False
    hidden = set()
    for t in leaves:
        for p in list(t) + [tuple(sum(v[k] for v in t) / 3 for k in range(3))]:
            dx, dz = p[0] - x, p[2] - z
            if p[1] >= top - UNDER_TOP and 1e-6 < math.hypot(dx, dz) <= NEAR_AXIS:
                hidden.add(int(math.floor((math.atan2(dz, dx) + math.pi) / (math.pi / 4))) % 8)
    return len(hidden) >= SIDES_HIDDEN


def fans(leaves):
    """The leaf fans: triangles joined by a shared place, each a list."""
    out = {}
    for tri, group in zip(leaves, area_rules._vertex_groups(leaves)):
        out.setdefault(group, []).append(tri)
    return list(out.values())


def highest_fan(leaves):
    return max(fans(leaves), key=top_of) if leaves else None


def fan_root(fan, axis):
    """The fan's own vertex nearest its tree's axis: where it grows from."""
    return min((v for t in fan for v in t), key=lambda v: (math.hypot(v[0] - axis[0], v[2] - axis[1]), v[1]))


def placement(fan, root, at, yaw, tilt):
    """The fan moved so that `root` lies at `at`, pointing to `yaw` (radians from +x toward +z), its outer end leant down by `tilt`."""
    pts = [v for t in fan for v in t]
    cx, cz = sum(p[0] for p in pts) / len(pts) - root[0], sum(p[2] for p in pts) / len(pts) - root[2]
    turn = yaw - math.atan2(cz, cx)
    out = []
    for t in fan:
        moved = []
        for v in t:
            x, y, z = v[0] - root[0], v[1] - root[1], v[2] - root[2]
            x, z = x * math.cos(turn) - z * math.sin(turn), x * math.sin(turn) + z * math.cos(turn)
            along, across = x * math.cos(yaw) + z * math.sin(yaw), -x * math.sin(yaw) + z * math.cos(yaw)
            along, y = along * math.cos(tilt) + y * math.sin(tilt), y * math.cos(tilt) - along * math.sin(tilt)
            moved.append((at[0] + along * math.cos(yaw) - across * math.sin(yaw), at[1] + y, at[2] + along * math.sin(yaw) + across * math.cos(yaw)))
        out.append(tuple(moved))
    return out


def middle(fan, root, at):
    """The upright fan over the trunk's middle: the fan moved so that its own middle, seen from above, lies on the axis and its root's height at `at`."""
    pts = [v for t in fan for v in t]
    cx, cz = (min(p[0] for p in pts) + max(p[0] for p in pts)) / 2, (min(p[2] for p in pts) + max(p[2] for p in pts)) / 2
    return [tuple((v[0] - cx + at[0], v[1] - root[1] + at[1] + ROOT_UNDER_CUT, v[2] - cz + at[2]) for v in t) for t in fan]


def over_walked(fm, ground, fan):
    """`fan` raised until no vertex over a walked cell lies under WALKED_CLEAR above that ground."""
    lack = 0.0
    for t in fan:
        for x, y, z in t:
            if area_rules.walkable(fm, *area_rules.cell_of(x, z)):
                lack = max(lack, ground(x, z) + WALKED_CLEAR - y)
    return [tuple((x, y + lack, z) for x, y, z in t) for t in fan] if lack > 0 else fan


def crown(fan, axis, fan_axis, cut, fm, ground):
    """The made crown: RING copies of the fan round the axis, their roots ROOT_UNDER_CUT under the cut and leant out, and one upright over the middle."""
    root = fan_root(fan, fan_axis)
    at = (axis[0], cut - ROOT_UNDER_CUT, axis[1])
    copies = [placement(fan, root, at, math.tau * k / RING, TILT) for k in range(RING)] + [middle(fan, root, at)]
    return [over_walked(fm, ground, c) for c in copies]


def plan(trees, fm, ground):
    """`trees`: [dict(trunk=[triangle], leaves=[triangle])] as they stand after every cut (D-1165's cut of low leaves runs first). For each, in order:
    None where its leaves already close it (nothing changes), else dict(cut=height the trunk ends at, crown=[fan copy], fan_of=index of the tree whose
    fan was taken). A tree with no leaf of its own takes the fan of the nearest tree that has one; None for every open tree of a map with no leaf at all."""
    tall = [bool(t['trunk']) and top_of(t['trunk']) - min(v[1] for tri in t['trunk'] for v in tri) >= LEAST_HEIGHT for t in trees]
    shut = [s and closed(t['trunk'], t['leaves']) for t, s in zip(trees, tall)]
    tops = [top_of(t['trunk']) for t, s in zip(trees, shut) if s]
    usual = statistics.median(tops) if tops else None
    # (an open tree's leaves are side fans; a closed tree's crown is one piece, taken only where no open tree has a fan)
    with_leaves = [i for i, t in enumerate(trees) if t['leaves'] and t['trunk'] and not shut[i]] or [i for i, t in enumerate(trees) if t['leaves'] and t['trunk']]
    out = []
    for i, t in enumerate(trees):
        if not tall[i] or shut[i] or not with_leaves:
            out.append(None)
            continue
        axis = axis_of(t['trunk'])
        src = i if t['leaves'] else min(with_leaves, key=lambda j: math.dist(axis, axis_of(trees[j]['trunk'])))
        foot = min(v[1] for tri in t['trunk'] for v in tri)
        cut = min(top_of(t['trunk']), usual if usual is not None else foot + CROWN_OVER_FOOT)
        out.append(dict(cut=cut, fan_of=src, crown=crown(highest_fan(trees[src]['leaves']), axis, axis_of(trees[src]['trunk']), cut, fm, ground)))
    return out


AXIS_JOIN = 0.6        # two pieces of trunk this near in plan are one tree's
LEAF_REACH = 2.0       # a leaf fan belongs to the nearest trunk within this


def _corners(j, b, i):
    values, width, _ = glb_merge.accessor_values(j, b, i)
    return [values[k:k + width] for k in range(0, len(values), width)]


def _walk(j):
    """(node, world matrix) of every node with a mesh."""
    stack = [(r, [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]) for r in j['scenes'][j.get('scene', 0)]['nodes']]
    while stack:
        i, parent = stack.pop()
        nd = j['nodes'][i]
        m = world_fit.mat_mul(parent, world_fit.node_matrix(nd))
        if 'mesh' in nd:
            yield nd, m
        stack += [(c, m) for c in nd.get('children', [])]


def _trees(faces):
    """`faces`: [(triangle, is trunk, where it is from)] of the tree materials. [dict(trunk, leaves)] and the leaf triangles' places by id."""
    trunk = [f for f in faces if f[1]]
    if not trunk:
        return []
    pieces = fans([f[0] for f in trunk])
    trees = []
    for piece in sorted(pieces, key=top_of, reverse=True):
        x, z = axis_of(piece)
        near = next((t for t in trees if math.hypot(x - t['axis'][0], z - t['axis'][1]) <= AXIS_JOIN), None)
        if near is None:
            trees.append(dict(axis=(x, z), trunk=list(piece), leaves=[]))
        else:
            near['trunk'] += piece
    for fan in fans([f[0] for f in faces if not f[1]]):
        x, z = axis_of(fan)
        best = min(trees, key=lambda t: math.hypot(x - t['axis'][0], z - t['axis'][1]))
        if math.hypot(x - best['axis'][0], z - best['axis'][1]) <= LEAF_REACH:
            best['leaves'] += fan
    return trees


def apply_glb(path, fm, ground, log=print):
    """Rule T on one written scene file, in place (a map's scene, or a fill's thing with its foot at 0 before it is seated): every tree its leaves do not close
    has its trunk ended at the plan's height (the vertices above it come down to it: a flat lid inside the crown) and its crown added as a node of its own.
    Returns how many trees were closed."""
    j, b = glb_merge.read(path)
    b = bytearray(b)
    faces, source, trunk_vertices = [], {}, {}
    read = {}

    def corners(i):      # each list is read once
        if i not in read:
            read[i] = _corners(j, b, i)
        return read[i]
    for nd, m in _walk(j):
        for prim in j['meshes'][nd['mesh']]['primitives']:
            name = j['materials'][prim['material']].get('name', '') if 'material' in prim else ''
            what = part(name)
            if what is None or scenery_kinds.kind(name, False) != 'tree' or 'indices' not in prim:
                continue
            pos = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in corners(prim['attributes']['POSITION'])]
            idx = [v[0] for v in corners(prim['indices'])]
            trunk = what == 'trunk'
            for t in range(0, len(idx) - 2, 3):
                tri = (pos[idx[t]], pos[idx[t + 1]], pos[idx[t + 2]])
                faces.append((tri, trunk))
                source[id(tri)] = (prim, idx[t:t + 3], m)
                if trunk:
                    for v in idx[t:t + 3]:
                        trunk_vertices[(prim['attributes']['POSITION'], v)] = (pos[v], m)
    trees = _trees(faces)
    plans = plan(trees, fm, ground)
    crowns = {}      # material -> (attribute lists, positions)
    done = 0
    for tree, made in zip(trees, plans):
        if made is None:
            continue
        done += 1
        for tri in tree['trunk']:
            prim, ids, m = source[id(tri)]
            acc = j['accessors'][prim['attributes']['POSITION']]
            view = j['bufferViews'][acc['bufferView']]
            start, stride = view.get('byteOffset', 0) + acc.get('byteOffset', 0), view.get('byteStride', 12)
            for v in ids:
                at, _ = trunk_vertices[(prim['attributes']['POSITION'], v)]
                if at[1] > made['cut'] and abs(m[1][1]) > 1e-9:
                    x, _y, z = struct.unpack_from('<3f', b, start + v * stride)
                    y = (made['cut'] - m[1][3] - m[1][0] * x - m[1][2] * z) / m[1][1]
                    struct.pack_into('<f', b, start + v * stride + 4, y)
        donor = highest_fan(trees[made['fan_of']]['leaves'])
        for copy in made['crown']:
            for tri, moved in zip(donor, copy):
                prim, ids, _ = source[id(tri)]
                out = crowns.setdefault(prim['material'], dict(POSITION=[], others={}))
                out['POSITION'] += moved
                for key, accessor in prim['attributes'].items():
                    if key != 'POSITION':
                        values = corners(accessor)
                        out['others'].setdefault(key, (j['accessors'][accessor], []))[1].extend(values[v] for v in ids)
    if not done:
        return 0
    for material, got in crowns.items():
        attributes = dict(POSITION=_append(j, b, got['POSITION'], dict(componentType=5126, type='VEC3'), bounds=True))
        for key, (like, values) in got['others'].items():
            if len(values) == len(got['POSITION']):
                attributes[key] = _append(j, b, values, like)
        indices = _append(j, b, [(k,) for k in range(len(got['POSITION']))], dict(componentType=5125, type='SCALAR'))
        j['meshes'].append(dict(primitives=[dict(attributes=attributes, indices=indices, material=material)]))
        j['nodes'].append(dict(name='made_crown', mesh=len(j['meshes']) - 1))
        j['scenes'][j.get('scene', 0)]['nodes'].append(len(j['nodes']) - 1)
    _save(path, j, b)
    log(f'{fm.get("id", "?")}: {done} tree(s) their leaves did not close are cut and given a crown (rule T, BUG-fe5e733b)')
    return done


def _append(j, b, rows, like, bounds=False):
    fmt = glb_merge.COMPONENT[like['componentType']]
    while len(b) % 4:
        b.append(0)
    data = b''.join(struct.pack('<%d%s' % (len(r), fmt), *r) for r in rows)
    j['bufferViews'].append(dict(buffer=0, byteOffset=len(b), byteLength=len(data)))
    b += data
    a = dict(bufferView=len(j['bufferViews']) - 1, componentType=like['componentType'], type=like['type'], count=len(rows))
    if like.get('normalized'):
        a['normalized'] = True
    if bounds:
        a['min'] = [min(r[k] for r in rows) for k in range(3)]
        a['max'] = [max(r[k] for r in rows) for k in range(3)]
    j['accessors'].append(a)
    return len(j['accessors']) - 1


def _save(path, j, b):
    while len(b) % 4:
        b.append(0)
    j['buffers'] = [dict(byteLength=len(b))]
    js = json.dumps(j, separators=(',', ':')).encode()
    js += b' ' * ((4 - len(js) % 4) % 4)
    out = struct.pack('<III', 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(b))
    out += struct.pack('<II', len(js), 0x4E4F534A) + js + struct.pack('<II', len(b), 0x004E4942) + bytes(b)
    glb_stage.put(path, out)


# berry-yellow-trees (BUG-939325a5): the maps whose trees FireRed draws in another colour than the model's, and the colour its crowns are mostly drawn in
CROWN_COLOURS = {'berry_forest': (222, 213, 98)}


def recolour(path, mid):
    """The leaves of one written scene file of a map of CROWN_COLOURS take FireRed's colour, their light and shade kept (stand_in.tinted); every other picture stays.
    Returns how many pictures were made again."""
    want = CROWN_COLOURS.get(mid)
    if not want:
        return 0
    import tempfile

    import mips
    import stand_in
    j, b = glb_merge.read(path)
    leaves, others = set(), set()
    for material in j.get('materials', []):
        texture = material.get('pbrMetallicRoughness', {}).get('baseColorTexture')
        if texture is not None:
            name = material.get('name', '')
            (leaves if part(name) == 'leaf' and scenery_kinds.kind(name, False) == 'tree' else others).add(j['textures'][texture['index']]['source'])
    views = [bytes(b[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']]) for v in j['bufferViews']]
    made = 0
    with tempfile.TemporaryDirectory() as tmp:
        for i in sorted(leaves - others):
            src, dst = os.path.join(tmp, 'leaf.in'), os.path.join(tmp, 'leaf.png')
            view = j['images'][i]['bufferView']
            glb_stage.put(src, views[view])
            if stand_in.colour_far(stand_in.mean_colour(src), want) <= 2:
                continue      # made again already
            stand_in.tinted(src, want, dst)
            with open(dst, 'rb') as f:
                views[view] = mips.picture(f.read(), j['images'][i].get('name', 'leaf'))
            j['images'][i]['mimeType'] = mips.MIME
            made += 1
    if not made:
        return 0
    data = bytearray()
    for v, bytes_ in zip(j['bufferViews'], views):
        while len(data) % 4:
            data.append(0)
        v['byteOffset'], v['byteLength'] = len(data), len(bytes_)
        data += bytes_
    out = glb_merge.Out()
    out.j, out.bin = j, data
    out.save(path)
    return made
