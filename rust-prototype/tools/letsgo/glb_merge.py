"""One glTF binary from several, each placed at given points (SF-6: every fill of a map in one scene).

merge([(source.glb, [(x, y, z[, scale[, rotation]]), ...]), ...], out.glb): each source's meshes stand at each of its points (scaled
about its origin by the point's scale: one number, or three for x, y, z); meshes, materials and pictures are written once (pictures shared by their bytes, equal materials by their content), and
of each source's nodes only those that hold a mesh, or lead to one, are kept. Texture numbers in a material's Let's Go extras
(gf2glb.lg_extras: `tex`, `cloud`) are renumbered with the rest.

A mesh is written with the vertices its primitives use, and no others (letsgo-fills-glb-size): a fill is one or a few parts
of a Let's Go model (gf2glb.convert skip_parts), and its primitives index into the model's whole vertex list. route2_fills.glb
(v0.18.6) held 221 MB of vertex data of which 27 MB was distinct: 96 meshes each carried a 63,529-vertex list (3.4 MB) and
drew 29 to 355 of its vertices. The used vertices keep their order, and the indices are renumbered to them. Standard library only.
"""
import glb_stage
import hashlib
import json
import struct


def read(path):
    b = open(path, 'rb').read()
    n = struct.unpack_from('<I', b, 12)[0]
    j = json.loads(b[20:20 + n])
    start = 20 + n + 8
    m = struct.unpack_from('<I', b, 20 + n)[0]
    return j, b[start:start + m]


class Out:
    def __init__(self):
        self.bin = bytearray()
        self.j = dict(asset=dict(version='2.0', generator='FireRedRemaster glb_merge'), scene=0, scenes=[dict(nodes=[])],
                      nodes=[], meshes=[], materials=[], textures=[], images=[], samplers=[], accessors=[], bufferViews=[])
        self.images = {}
        self.samplers = {}
        self.materials = {}

    def view(self, data, view):
        while len(self.bin) % 4:
            self.bin.append(0)
        v = {k: view[k] for k in ('byteStride', 'target') if k in view}
        v.update(buffer=0, byteOffset=len(self.bin), byteLength=len(data))
        self.bin += data
        self.j['bufferViews'].append(v)
        return len(self.j['bufferViews']) - 1

    def save(self, path):
        while len(self.bin) % 4:
            self.bin.append(0)
        self.j['buffers'] = [dict(byteLength=len(self.bin))]
        for k in ('textures', 'images', 'samplers', 'materials'):
            if not self.j[k]:
                del self.j[k]
        js = json.dumps(self.j, separators=(',', ':')).encode()
        js += b' ' * ((4 - len(js) % 4) % 4)
        out = struct.pack('<III', 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(self.bin))
        out += struct.pack('<II', len(js), 0x4E4F534A) + js + struct.pack('<II', len(self.bin), 0x004E4942) + self.bin
        glb_stage.put(path, out)


COMPONENT = {5120: 'b', 5121: 'B', 5122: 'h', 5123: 'H', 5125: 'I', 5126: 'f'}
# (no matrices: a matrix of 1- or 2-byte components pads each column, so its element is not width x component; gf2glb writes none)
WIDTH = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}


def accessor_values(j, b, i):
    """The components of accessor `i` as one flat tuple, with the number per element and their struct letter. A sparse,
    interleaved or matrix accessor, or one that runs past the end of its buffer view, is refused by name (gf2glb writes none)."""
    a = j['accessors'][i]
    if 'sparse' in a or 'bufferView' not in a:
        raise ValueError('accessor %d is sparse or has no buffer view' % i)
    if a['type'] not in WIDTH or a['componentType'] not in COMPONENT:
        raise ValueError('accessor %d is a %s of component type %d, which is not read here' % (i, a['type'], a['componentType']))
    v = j['bufferViews'][a['bufferView']]
    width, ch = WIDTH[a['type']], COMPONENT[a['componentType']]
    size = struct.calcsize('<%d%s' % (width, ch))
    if v.get('byteStride', size) != size:
        raise ValueError('accessor %d is interleaved (stride %d, element %d bytes)' % (i, v['byteStride'], size))
    if a.get('byteOffset', 0) + a['count'] * size > v['byteLength']:
        raise ValueError('accessor %d runs past the end of buffer view %d (%d elements of %d bytes from %d, the view holds %d)' % (
            i, a['bufferView'], a['count'], size, a.get('byteOffset', 0), v['byteLength']))
    return struct.unpack_from('<%d%s' % (a['count'] * width, ch), b, v.get('byteOffset', 0) + a.get('byteOffset', 0)), width, ch


def _add(out, j, b):
    """Adds one source's meshes (and what they use); returns (its node list, kept node indices, node map)."""
    def raw(vi):
        v = j['bufferViews'][vi]
        return bytes(b[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']])
    read_map = {}

    def values(i):
        if i not in read_map:
            read_map[i] = accessor_values(j, b, i)
        return read_map[i]
    tex_map = {}

    def tex(i):
        if i is None or i < 0:
            return i
        if i not in tex_map:
            t = j['textures'][i]
            img = j['images'][t['source']]
            data = raw(img['bufferView'])
            key = hashlib.sha256(data).hexdigest()
            if key not in out.images:
                out.j['images'].append(dict(bufferView=out.view(data, {}), mimeType=img.get('mimeType', 'image/png'), name=img.get('name', '')))
                out.images[key] = len(out.j['images']) - 1
            s = j['samplers'][t['sampler']] if 'sampler' in t else {}
            sk = json.dumps(s, sort_keys=True)
            if sk not in out.samplers:
                out.j['samplers'].append(s)
                out.samplers[sk] = len(out.j['samplers']) - 1
            nt = dict(source=out.images[key], sampler=out.samplers[sk])
            if nt not in out.j['textures']:
                out.j['textures'].append(nt)
            tex_map[i] = out.j['textures'].index(nt)
        return tex_map[i]
    mat_map = {}

    def mat(i):
        if i not in mat_map:
            m = json.loads(json.dumps(j['materials'][i]))
            pbr = m.get('pbrMetallicRoughness', {})
            if 'baseColorTexture' in pbr:
                pbr['baseColorTexture']['index'] = tex(pbr['baseColorTexture']['index'])
            lg = m.get('extras', {}).get('lg')
            if lg:
                lg['tex'] = [tex(t) for t in lg.get('tex', [])]
                if 'cloud' in lg:
                    lg['cloud'] = tex(lg['cloud'])
            mk = json.dumps(m, sort_keys=True)      # equal materials are one entry: the game makes a material, and a draw, per entry
            if mk not in out.materials:
                out.j['materials'].append(m)
                out.materials[mk] = len(out.j['materials']) - 1
            mat_map[i] = out.materials[mk]
        return mat_map[i]
    packed_map = {}

    def packed(i, keep):
        """Accessor `i` with only the elements `keep` (in that order), written once per (accessor, elements)."""
        k = (i, keep)
        if k not in packed_map:
            a = dict(j['accessors'][i])
            vals, width, ch = values(i)
            rows = [vals[e * width:(e + 1) * width] for e in keep]
            data = struct.pack('<%d%s' % (len(rows) * width, ch), *[c for r in rows for c in r])
            a['bufferView'] = out.view(data, j['bufferViews'][a['bufferView']])
            a.pop('byteOffset', None)
            a['count'] = len(rows)
            if 'min' in a or 'max' in a:
                a['min'] = [min(c) for c in zip(*rows)]
                a['max'] = [max(c) for c in zip(*rows)]
            out.j['accessors'].append(a)
            packed_map[k] = len(out.j['accessors']) - 1
        return packed_map[k]

    def renumbered(i, remap):
        """Index accessor `i` with each index turned into its vertex's place among the kept ones."""
        a = dict(j['accessors'][i])
        vals, _, ch = values(i)
        a['bufferView'] = out.view(struct.pack('<%d%s' % (len(vals), ch), *[remap[v] for v in vals]), j['bufferViews'][a['bufferView']])
        a.pop('byteOffset', None)
        if 'min' in a or 'max' in a:
            a['min'] = [min(remap[v] for v in vals)]
            a['max'] = [max(remap[v] for v in vals)]
        out.j['accessors'].append(a)
        return len(out.j['accessors']) - 1
    mesh_map = {}
    for mi, mesh in enumerate(j.get('meshes', [])):
        # A part a cut took every triangle of draws nothing: it is left out, and a mesh with no part left is no mesh (a node keeps its place without one).
        mesh = dict(mesh, primitives=[p for p in mesh['primitives'] if 'indices' not in p or j['accessors'][p['indices']]['count']])
        if not mesh['primitives']:
            continue
        prims = []
        # The vertices each set of attributes is used for, by every primitive of the mesh that shares it.
        used = {}
        for p in mesh['primitives']:
            if 'targets' in p:
                raise ValueError('%s: mesh %d has morph targets, which are not kept to the vertices used' % (mesh.get('name', ''), mi))
            key = tuple(sorted(p['attributes'].items()))
            if 'indices' in p:
                used.setdefault(key, set()).update(values(p["indices"])[0])
            else:
                used.setdefault(key, set()).update(range(j['accessors'][p['attributes']['POSITION']]['count']))
        for p in mesh['primitives']:
            q = dict(p)
            keep = tuple(sorted(used[tuple(sorted(p['attributes'].items()))]))
            q['attributes'] = {k: packed(v, keep) for k, v in p['attributes'].items()}
            if 'indices' in p:
                remap = {old: new for new, old in enumerate(keep)}
                q['indices'] = renumbered(p['indices'], remap)
            if 'material' in p:
                q['material'] = mat(p['material'])
            prims.append(q)
        kept = dict(name=mesh.get('name', ''), primitives=prims)
        if mesh.get('extras'):
            kept['extras'] = _extras(mesh, {tuple(sorted(used[tuple(sorted(p['attributes'].items()))])) for p in mesh['primitives']})
        out.j['meshes'].append(kept)
        mesh_map[mi] = len(out.j['meshes']) - 1
    nodes = j.get('nodes', [])
    parent = {c: i for i, nd in enumerate(nodes) for c in nd.get('children', [])}
    keep = set()
    for i, nd in enumerate(nodes):
        if nd.get('mesh') in mesh_map:
            k = i
            while k is not None and k not in keep:
                keep.add(k)
                k = parent.get(k)
    return nodes, keep, mesh_map, j['scenes'][j.get('scene', 0)]['nodes']


def _extras(mesh, keeps):
    """A mesh's extras as the merged file keeps them: `lg_mesh` as it is; `lg_crowns` ([[first vertex, count, trunk vertex]], gf2glb.owner_runs) in the
    numbers the vertices have once only those used are kept (_add), as the unchanged file's every primitive shares one set of them. A crown vertex
    no triangle uses is dropped; a trunk vertex no triangle uses, or primitives that keep different vertices, stop the merge by name."""
    extras = dict(mesh['extras'])
    if 'lg_crowns' in extras:
        if len(keeps) != 1:
            raise ValueError('%s: lg_crowns of a mesh whose primitives keep different vertices' % mesh.get('name', ''))
        new = {old: i for i, old in enumerate(next(iter(keeps)))}
        owner = {}
        for first, count, trunk in extras['lg_crowns']:
            for v in range(first, first + count):
                if v in new:
                    if trunk not in new:
                        raise ValueError('%s: crown vertex %d hangs from trunk vertex %d, which no triangle uses' % (mesh.get('name', ''), v, trunk))
                    owner[new[v]] = new[trunk]
        runs = []
        for v in sorted(owner):
            if runs and runs[-1][0] + runs[-1][1] == v and runs[-1][2] == owner[v]:
                runs[-1][1] += 1
            else:
                runs.append([v, 1, owner[v]])
        extras['lg_crowns'] = runs
    return extras


def trim(path):
    """setup-speed: a fill's thing is written with its whole model's vertex lists (36,424 vertices for a tree that uses 9), and the thing is read again by the
    merge, the triangle test, its seat and each copy of it. Rewrites it with only the vertices its primitives use, in their order and numbered as `merge`
    numbers them: the merged scene is byte for byte the same. A file with anything `merge` does not carry (skins, animations) is left as it is."""
    j, b = read(path)
    if 'skins' in j or 'animations' in j:
        return
    views, accessors, out, cache = [], [], bytearray(), {}

    def view(data, old):
        while len(out) % 4:
            out.append(0)
        v = {k: old[k] for k in ('byteStride', 'target') if k in old}
        v.update(buffer=0, byteOffset=len(out), byteLength=len(data))
        out.extend(data)
        views.append(v)
        return len(views) - 1

    def add(i, rows, ch, width):
        a = dict(j['accessors'][i])
        flat = [c for r in rows for c in r]
        a['bufferView'] = view(struct.pack('<%d%s' % (len(flat), ch), *flat), j['bufferViews'][a['bufferView']])
        a.pop('byteOffset', None)
        a['count'] = len(rows)
        if ('min' in a or 'max' in a) and rows:
            a['min'] = [min(c) for c in zip(*rows)]
            a['max'] = [max(c) for c in zip(*rows)]
        accessors.append(a)
        return len(accessors) - 1
    for mesh in j.get('meshes', []):
        used = {}
        for p in mesh['primitives']:
            if 'targets' in p:
                return
            key = tuple(sorted(p['attributes'].items()))
            used.setdefault(key, set()).update(accessor_values(j, b, p['indices'])[0] if 'indices' in p else range(j['accessors'][p['attributes']['POSITION']]['count']))
        keeps = {key: tuple(sorted(v)) for key, v in used.items()}
        for p in mesh['primitives']:
            keep = keeps[tuple(sorted(p['attributes'].items()))]
            attributes = {}
            for name, i in p['attributes'].items():
                if (i, keep) not in cache:
                    vals, width, ch = accessor_values(j, b, i)
                    cache[(i, keep)] = add(i, [vals[e * width:(e + 1) * width] for e in keep], ch, width)
                attributes[name] = cache[(i, keep)]
            if 'indices' in p:
                remap = {old: new for new, old in enumerate(keep)}
                vals, _, ch = accessor_values(j, b, p['indices'])
                p['indices'] = add(p['indices'], [(remap[v],) for v in vals], ch, 1)
            p['attributes'] = attributes
        if mesh.get('extras'):
            mesh['extras'] = _extras(mesh, set(keeps.values()))
    for img in j.get('images', []):
        v = j['bufferViews'][img['bufferView']]
        img['bufferView'] = view(bytes(b[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']]), {})
    j['accessors'], j['bufferViews'] = accessors, views
    while len(out) % 4:
        out.append(0)
    j['buffers'] = [dict(byteLength=len(out))]
    js = json.dumps(j, separators=(',', ':')).encode()
    js += b' ' * ((4 - len(js) % 4) % 4)
    blob = struct.pack('<III', 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(out))
    blob += struct.pack('<II', len(js), 0x4E4F534A) + js + struct.pack('<II', len(out), 0x004E4942) + out
    glb_stage.put(path, blob)


def join_flat(path, prefix='shadowtable', square=16.0):
    """BUG-20df8f14: the flat planes of the materials named `prefix` (the shadows under trees; Viridian Forest drew 3337 of them one by one)
    become one mesh for each material and square of `square` cells, placed where they stood. Nothing moves one of them on its own (no sway,
    no cut-away), so they can share a mesh; a square each, so what is out of view is still left out."""
    import numpy as np
    import world_fit      # (its node matrices; imported here: world_fit reads files this module writes)
    j, b = read(path)
    names = [m.get('name', '') for m in j.get('materials', [])]
    joined, taken = {}, {}
    stack = [(r, world_fit.node_matrix({})) for r in j['scenes'][0]['nodes']]
    while stack:
        i, par = stack.pop()
        nd = j['nodes'][i]
        m = world_fit.mat_mul(par, world_fit.node_matrix(nd))
        stack += [(c, m) for c in nd.get('children', [])]
        if 'mesh' not in nd:
            continue
        # normals turn by the cofactors of the matrix (a fill's three scales need not be one)
        cof = [[m[(r + 1) % 3][(c + 1) % 3] * m[(r + 2) % 3][(c + 2) % 3] - m[(r + 1) % 3][(c + 2) % 3] * m[(r + 2) % 3][(c + 1) % 3]
                for c in range(3)] for r in range(3)]
        mirrored = sum(m[0][c] * cof[0][c] for c in range(3)) < 0
        for pi, p in enumerate(j['meshes'][nd['mesh']]['primitives']):
            if 'indices' not in p or p.get('mode', 4) != 4 or not names[p.get('material', 0)].startswith(prefix):
                continue
            taken.setdefault(nd['mesh'], set()).add(pi)
            idx = accessor_values(j, b, p['indices'])[0]
            used = sorted(set(idx))
            rows = {}
            for name, ai in p['attributes'].items():
                vals, w, _ = accessor_values(j, b, ai)
                rows[name] = [vals[e * w:(e + 1) * w] for e in used]
            turn = np.array([row[:3] for row in m[:3]])
            rows['POSITION'] = (np.array(rows['POSITION']) @ turn.T + [row[3] for row in m[:3]]).tolist()
            if 'NORMAL' in rows:
                n = np.array(rows['NORMAL']) @ (np.array(cof).T * (-1 if mirrored else 1))
                k = np.linalg.norm(n, axis=1, keepdims=True)
                rows['NORMAL'] = (n / np.where(k == 0, 1.0, k)).tolist()
            cx, cz = (sum(q[a] for q in rows['POSITION']) / len(used) for a in (0, 2))
            kinds = tuple(sorted((n, j['accessors'][a]['componentType'], j['accessors'][a]['type'], j['accessors'][a].get('normalized', False))
                                 for n, a in p['attributes'].items()))
            into = joined.setdefault((int(cx // square), int(cz // square), p['material'], kinds), ({n: [] for n in rows}, []))
            base = len(into[0]['POSITION'])
            new = {old: base + k for k, old in enumerate(used)}
            tris = [new[v] for v in idx]
            if mirrored:
                tris[1::3], tris[2::3] = tris[2::3], tris[1::3]
            for n, r in rows.items():
                into[0][n] += r
            into[1].extend(tris)
    if not joined:
        return
    out = bytearray(b)

    def accessor(data, **a):
        while len(out) % 4:
            out.append(0)
        j['bufferViews'].append(dict(buffer=0, byteOffset=len(out), byteLength=len(data)))
        out.extend(data)
        j['accessors'].append(dict(bufferView=len(j['bufferViews']) - 1, **a))
        return len(j['accessors']) - 1
    meshes, moved = [], {}
    for mi, mesh in enumerate(j['meshes']):
        left = [p for pi, p in enumerate(mesh['primitives']) if pi not in taken.get(mi, ())]
        if left:
            moved[mi] = len(meshes)
            meshes.append(dict(mesh, primitives=left))
    for nd in j['nodes']:
        if 'mesh' in nd:
            mi = nd.pop('mesh')
            if mi in moved:
                nd['mesh'] = moved[mi]
    for (qx, qz, material, kinds), (rows, tris) in sorted(joined.items()):
        attributes = {}
        for name, comp, kind, normalized in kinds:
            flat = [c for r in rows[name] for c in r]
            a = dict(componentType=comp, count=len(rows[name]), type=kind, **({'normalized': True} if normalized else {}))
            if name == 'POSITION':
                a.update(min=[min(c) for c in zip(*rows[name])], max=[max(c) for c in zip(*rows[name])])
            attributes[name] = accessor(struct.pack('<%d%s' % (len(flat), COMPONENT[comp]), *flat), **a)
        index = accessor(struct.pack('<%dI' % len(tris), *tris), componentType=5125, count=len(tris), type='SCALAR')
        name = 'shadows_%d_%d' % (qx, qz)
        meshes.append(dict(name=name, primitives=[dict(attributes=attributes, indices=index, material=material)]))
        j['nodes'].append(dict(name=name, mesh=len(meshes) - 1))
        j['scenes'][0]['nodes'].append(len(j['nodes']) - 1)
    j['meshes'] = meshes
    while len(out) % 4:
        out.append(0)
    j['buffers'] = [dict(byteLength=len(out))]
    js = json.dumps(j, separators=(',', ':')).encode()
    js += b' ' * ((4 - len(js) % 4) % 4)
    blob = struct.pack('<III', 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(out))
    blob += struct.pack('<II', len(js), 0x4E4F534A) + js + struct.pack('<II', len(out), 0x004E4942) + out
    glb_stage.put(path, blob)
    trim(path)      # the planes' old places in the file go


def merge(sources, path):
    """Writes the merged file and returns, for each source in the order given, the glTF node number of the node each of its points stands in
    (the `fill` node that holds the point's copy of the source's nodes), so a caller can name one placed copy in the scene."""
    out = Out()
    nodes_of = []
    for src, points in sources:
        nodes_of.append([])
        j, b = read(src)
        nodes, keep, mesh_map, roots = _add(out, j, b)

        def copy(i):
            nd = {k: v for k, v in nodes[i].items() if k not in ('children', 'mesh')}
            if nodes[i].get('mesh') in mesh_map:
                nd['mesh'] = mesh_map[nodes[i]['mesh']]
            kids = [copy(c) for c in nodes[i].get('children', []) if c in keep]
            if kids:
                nd['children'] = kids
            out.j['nodes'].append(nd)
            return len(out.j['nodes']) - 1
        for pt in points:
            x, y, z = pt[:3]
            k = pt[3] if len(pt) > 3 else 1.0
            kids = [copy(r) for r in roots if r in keep]
            node = dict(name='fill', translation=[x, y, z], **({'children': kids} if kids else {}))
            scale = list(k) if isinstance(k, (tuple, list)) else [k, k, k]
            if scale != [1.0, 1.0, 1.0]:
                node['scale'] = scale
            if len(pt) > 4:      # fences-one-rule: a fence's span turned onto its line (a quaternion; glTF applies the scale first)
                node['rotation'] = list(pt[4])
            out.j['nodes'].append(node)
            out.j['scenes'][0]['nodes'].append(len(out.j['nodes']) - 1)
            nodes_of[-1].append(len(out.j['nodes']) - 1)
    out.save(path)
    return nodes_of
