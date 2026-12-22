"""cerulean-pieces: the copies of a map's fill file, joined into one mesh a material a square of cells.

glb_merge places a fill as a node of its own that shares the thing's mesh, so a fence or a wood is one piece drawn per part per cell (Route 15: 779
pieces of 33 meshes and materials). The game batches their draw calls, but each piece is still an entity it looks over every frame. Here the copies are
written out in the world and joined: the same triangles under the same materials, one piece for each material in each CHUNK x CHUNK cells. A tree in the
camera's way still fades alone: the fade is the field shader's, point by point. So only a material that shader draws (`extras.lg`) is joined; one the game
draws as standard it hides piece by piece (letsgo_material::clear_near_eye), and a blended one it sorts piece by piece: both stay as they are."""
import hashlib
import json
import math
import os
import struct

import glb_merge
import glb_stage
import low_over_walked

CHUNK = 16
TRIANGLES = 4


def _joins(j, p):
    """Whether a primitive is one the field shader draws and nothing hides or sorts as a piece."""
    if 'material' not in p or 'targets' in p or p.get('mode', TRIANGLES) != TRIANGLES:
        return False
    m = j['materials'][p['material']]
    return isinstance(m.get('extras', {}).get('lg'), dict) and m.get('alphaMode') != 'BLEND'


def _turn(m):
    """(the cofactors of the linear part of `m`, its determinant): a normal goes by the cofactors, turned over when the node mirrors."""
    a, b, c = (tuple(m[r][:3]) for r in range(3))
    cross = lambda u, v: (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
    cof = (cross(b, c), cross(c, a), cross(a, b))
    return cof, sum(a[k] * cof[0][k] for k in range(3))


def _unit(v):
    size = math.sqrt(sum(c * c for c in v))
    return tuple(c / size for c in v) if size > 1e-12 else v


def join(path):
    """Rewrites `path` with its copies joined. Returns (pieces it had, pieces it has), or None when there is nothing to join."""
    raw = glb_stage.read(path)
    n = struct.unpack_from('<I', raw, 12)[0]
    j = json.loads(raw[20:20 + n])
    b = raw[28 + n:]
    read = {}

    def values(i):
        if i not in read:
            vals, width, ch = glb_merge.accessor_values(j, b, i)
            read[i] = [vals[e:e + width] for e in range(0, len(vals), width)], ch
        return read[i]

    groups, pieces = {}, 0
    for i, m in low_over_walked._nodes(j):
        cof, det = _turn(m)
        sign = -1.0 if det < 0 else 1.0
        for p in j['meshes'][j['nodes'][i]['mesh']]['primitives']:
            pieces += 1
            if not _joins(j, p):
                continue
            local = values(p['attributes']['POSITION'])[0]
            at = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in local]
            index = [k[0] for k in values(p['indices'])[0]] if 'indices' in p else list(range(len(at)))
            if det < 0:
                index = [index[t + k] for t in range(0, len(index), 3) for k in (0, 2, 1)]
            centre = [(min(v[a] for v in at) + max(v[a] for v in at)) / 2 for a in (0, 2)]
            kinds = tuple(sorted((name, j['accessors'][a]['componentType'], j['accessors'][a]['type'], bool(j['accessors'][a].get('normalized')))
                                 for name, a in p['attributes'].items()))
            key = (p['material'], kinds, int(centre[0] // CHUNK), int(centre[1] // CHUNK))
            g = groups.setdefault(key, ({name: [] for name, *_ in kinds}, []))
            base = len(g[0]['POSITION'])
            g[1].extend(base + k for k in index)
            for name, a in p['attributes'].items():
                rows = values(a)[0]
                if name == 'POSITION':
                    rows = at
                elif name == 'NORMAL':
                    rows = [_unit(tuple(sign * sum(cof[r][k] * v[k] for k in range(3)) for r in range(3))) for v in rows]
                elif name == 'TANGENT':
                    rows = [_unit(tuple(sum(m[r][k] * v[k] for k in range(3)) for r in range(3))) + (v[3] * sign,) for v in rows]
                g[0][name].extend(rows)
    if not groups:
        return None

    out = glb_merge.Out()
    for k in ('textures', 'samplers', 'materials'):
        out.j[k] = j.get(k, [])
    for img in j.get('images', []):
        v = j['bufferViews'][img['bufferView']]
        start = v.get('byteOffset', 0)
        out.j['images'].append(dict(img, bufferView=out.view(b[start:start + v['byteLength']], {})))

    def accessor(rows, template, target):
        flat = [c for r in rows for c in r]
        ch = glb_merge.COMPONENT[template['componentType']]
        a = dict(template, bufferView=out.view(struct.pack('<%d%s' % (len(flat), ch), *flat), dict(target=target)), count=len(rows))
        a.pop('byteOffset', None)
        a.pop('min', None)
        a.pop('max', None)
        if 'min' in template:
            a['min'] = [min(c) for c in zip(*rows)]
            a['max'] = [max(c) for c in zip(*rows)]
        out.j['accessors'].append(a)
        return len(out.j['accessors']) - 1

    copied = {}

    def copy(i, target):
        if i not in copied:
            copied[i] = accessor(values(i)[0], j['accessors'][i], target)
        return copied[i]

    meshes = {}

    def left(mi):
        """The mesh `mi` without the parts that were joined; None when no part is left."""
        if mi not in meshes:
            mesh = j['meshes'][mi]
            prims = []
            for p in mesh['primitives']:
                if _joins(j, p):
                    continue
                q = dict(p, attributes={name: copy(a, 34962) for name, a in p['attributes'].items()})
                if 'indices' in p:
                    q['indices'] = copy(p['indices'], 34963)
                prims.append(q)
            meshes[mi] = None
            if prims:
                out.j['meshes'].append(dict(mesh, primitives=prims))
                meshes[mi] = len(out.j['meshes']) - 1
        return meshes[mi]

    def node(i):
        """The node `i` with what is left under it; None when nothing is left."""
        nd = j['nodes'][i]
        kept = {k: v for k, v in nd.items() if k not in ('mesh', 'children')}
        mesh = left(nd['mesh']) if 'mesh' in nd else None
        kids = [k for k in (node(c) for c in nd.get('children', [])) if k is not None]
        if mesh is None and not kids:
            return None
        if mesh is not None:
            kept['mesh'] = mesh
        if kids:
            kept['children'] = kids
        out.j['nodes'].append(kept)
        return len(out.j['nodes']) - 1

    top = out.j['scenes'][0]['nodes']
    top.extend(k for k in (node(r) for r in j['scenes'][j.get('scene', 0)]['nodes']) if k is not None)
    stayed = sum(len(out.j['meshes'][nd['mesh']]['primitives']) for nd in out.j['nodes'] if 'mesh' in nd)
    for key in sorted(groups):
        material, kinds, cx, cz = key
        attributes, index = groups[key]
        attrs = {}
        for name, component, shape, normalized in kinds:
            template = dict(componentType=component, type=shape, **({'normalized': True} if normalized else {}), **({'min': []} if name == 'POSITION' else {}))
            attrs[name] = accessor(attributes[name], template, 34962)
        indices = accessor([(k,) for k in index], dict(componentType=5125, type='SCALAR'), 34963)
        out.j['meshes'].append(dict(name='joined', primitives=[dict(attributes=attrs, indices=indices, material=material)]))
        out.j['nodes'].append(dict(name='joined_%d_%d_%d' % (material, cx, cz), mesh=len(out.j['meshes']) - 1))
        top.append(len(out.j['nodes']) - 1)
    out.save(path)
    return pieces, stayed + len(groups)


def apply(out, mid, entry, log=print):
    """The fill file of one map joined, and its hash in `entry` set anew. True when the file changed."""
    changed = False
    for e in entry['scenes']:
        if not e.get('fills'):
            continue
        f = os.path.join(out, e['path'].split('/')[-1])
        got = join(f)
        if got:
            e['sha256'] = hashlib.sha256(glb_stage.read(f)).hexdigest()
            log('%s: the fill pieces joined: %d into %d' % (mid, got[0], got[1]))
            changed = True
    return changed
