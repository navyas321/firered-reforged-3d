"""One glTF binary from several, each placed at given points (SF-6: every fill of a map in one scene).

merge([(source.glb, [(x, y, z[, scale]), ...]), ...], out.glb): each source's meshes stand at each of its points (scaled\nabout its origin by the point's scale); meshes,
materials and pictures are written once (pictures shared by their bytes), and of each source's nodes only those
that hold a mesh, or lead to one, are kept. Texture numbers in a material's Let's Go extras (gf2glb.lg_extras: `tex`,
`cloud`) are renumbered with the rest. Standard library only.
"""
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
        open(path, 'wb').write(out)


def _add(out, j, b):
    """Adds one source's meshes (and what they use); returns (its node list, kept node indices, node map)."""
    def raw(vi):
        v = j['bufferViews'][vi]
        return bytes(b[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']])
    acc_map = {}

    def acc(i):
        if i not in acc_map:
            a = dict(j['accessors'][i])
            a['bufferView'] = out.view(raw(a['bufferView']), j['bufferViews'][a['bufferView']])
            out.j['accessors'].append(a)
            acc_map[i] = len(out.j['accessors']) - 1
        return acc_map[i]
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
            out.j['materials'].append(m)
            mat_map[i] = len(out.j['materials']) - 1
        return mat_map[i]
    mesh_map = {}
    for mi, mesh in enumerate(j.get('meshes', [])):
        prims = []
        for p in mesh['primitives']:
            q = dict(p)
            q['attributes'] = {k: acc(v) for k, v in p['attributes'].items()}
            if 'indices' in p:
                q['indices'] = acc(p['indices'])
            if 'material' in p:
                q['material'] = mat(p['material'])
            prims.append(q)
        out.j['meshes'].append(dict(name=mesh.get('name', ''), primitives=prims))
        mesh_map[mi] = len(out.j['meshes']) - 1
    nodes = j.get('nodes', [])
    parent = {c: i for i, nd in enumerate(nodes) for c in nd.get('children', [])}
    keep = set()
    for i, nd in enumerate(nodes):
        if 'mesh' in nd:
            k = i
            while k is not None and k not in keep:
                keep.add(k)
                k = parent.get(k)
    return nodes, keep, mesh_map, j['scenes'][j.get('scene', 0)]['nodes']


def merge(sources, path):
    out = Out()
    for src, points in sources:
        j, b = read(src)
        nodes, keep, mesh_map, roots = _add(out, j, b)

        def copy(i):
            nd = {k: v for k, v in nodes[i].items() if k not in ('children', 'mesh')}
            if 'mesh' in nodes[i]:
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
            node = dict(name='fill', translation=[x, y, z], children=kids)
            if k != 1.0:
                node['scale'] = [k, k, k]
            out.j['nodes'].append(node)
            out.j['scenes'][0]['nodes'].append(len(out.j['nodes']) - 1)
    out.save(path)
