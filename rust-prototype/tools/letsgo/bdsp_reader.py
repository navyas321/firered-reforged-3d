"""Brilliant Diamond's Pokemon models (0.18.0, the importer starts; design 0.18.0-bd-importer-start.md, rules BD-1 to BD-12).

Pure Python, standard library only: the parts of the reader that need no Unity package and no game file, so their tests run
anywhere. bdsp_unity.py is the thin layer that fills these structures from the bundles (UnityPy, imported there only).
Written from the facts notes (research bdsp-m0-facts.md, bdsp-m1-m4-facts.md), not from any outside code.

What is here:
- which bundles hold a kind and which row of the game's own table names them (bundle_names, choose_rows);
- the skeleton: Unity's prefab Transforms to glTF nodes, the left-handed to right-handed turn done once (BD-2), the
  Origin scale rule (BD-5);
- the .glb writer, in the same shape as the Let's Go importer's files (nodes, one skin per renderer, one primitive per
  submesh, one sampler per picture, one animation per clip), and parse_glb for checking what was written.
"""
import hashlib
import json
import math
import re
import struct

import bdsp_clips as bc
import bdsp_faces
import bdsp_shading as bs

SKELETON_ROOT = 'Origin'     # every prefab root has a child of this name; the skeleton hangs under it (493 of 493)
# BD-1: the kinds this importer is for (Chikorita to Deoxys). The reader itself works for any of the 493.
FIRST_KIND, LAST_KIND = 152, 386

AB_NAME = re.compile(r'^pm(?P<kind>\d{4})_(?P<ff>\d{2})_(?P<vv>\d{2})$')


# ---- which bundles hold a kind ----

def bundle_names(asset_bundle_name):
    """The bundles a Pokemon's model is read from, as paths under 'Pokemon Database/pokemons/', from the table's own
    AssetBundleName ('pm0152_00_00'). The battle prefab names the shared pictures and meshes in its dependencies; the clips
    are in four more (bdsp-m1-m4-facts.md section 1: battle prefab, common pmNNNN_FF and pmNNNN_FF_VV, the two animation folders)."""
    m = AB_NAME.match(asset_bundle_name)
    if not m:
        raise ValueError('not a Pokemon bundle name: %r' % asset_bundle_name)
    kind, ff, vv = m.group('kind'), m.group('ff'), m.group('vv')
    shape = 'pm%s_%s' % (kind, ff)
    full = shape + '_' + vv
    return {
        'battle': 'battle/' + full,
        'field': 'field/' + full,
        'common_shape': 'common/' + shape,
        'common_colour': 'common/' + full,
        'battle_clips': 'battle/animations/' + shape,
        'field_clips': 'field/animations/' + shape,
    }


def choose_rows(catalog, kinds=None):
    """One row per kind from the game's PokemonInfo catalog: form 0, not shiny, the lowest Sex value (BD-1: the plain look;
    shiny, female and forms are 0.20.0). catalog: rows with MonsNo, FormNo, Sex, Rare, AssetBundleName.
    Returns {kind: row}. The two rows of MonsNo 494 (a non-Pokemon bundle) are never chosen: kinds are 1..493."""
    best = {}
    for row in catalog:
        kind = int(row['MonsNo'])
        if not 1 <= kind <= 493 or int(row['FormNo']) != 0 or int(row['Rare']) != 0:
            continue
        if kinds is not None and kind not in kinds:
            continue
        if kind not in best or int(row['Sex']) < int(best[kind]['Sex']):
            best[kind] = row
    return best


# ---- the skeleton ----

def tpath(trs, pid):
    """A Transform's path under the prefab root ('Origin/Waist/Spine1'); the root itself has the empty path."""
    parts = []
    while trs[pid]['parent'] is not None:
        parts.append(trs[pid]['name'])
        pid = trs[pid]['parent']
    return '/'.join(reversed(parts))


class Skeleton:
    """The prefab root and everything under its Origin child, as glTF nodes.
    trs: {id: dict(name, parent (id or None), t (x, y, z), q (x, y, z, w), s (x, y, z), children [ids])} in Unity's own
    values. The CusAnim* material and visibility nodes, the renderer objects and the like are not under Origin
    and stay out, as in the Let's Go files (BD-5)."""

    def __init__(self, trs, clip_origin_scale=None):
        roots = [p for p, t in trs.items() if t['parent'] is None]
        if len(roots) != 1:
            raise ValueError('a prefab with %d roots' % len(roots))
        self.root = roots[0]
        origin = [c for c in trs[self.root]['children'] if trs[c]['name'] == SKELETON_ROOT]
        if not origin:
            raise ValueError('no %s under the prefab root' % SKELETON_ROOT)
        self.trs = trs
        self.origin_id = origin[0]
        self.order = [self.root]

        def walk(p):
            self.order.append(p)
            for c in trs[p]['children']:
                walk(c)
        walk(self.origin_id)
        self.node_of = {p: i for i, p in enumerate(self.order)}
        self.names = [trs[p]['name'] for p in self.order]
        self.origin_node = self.node_of[self.origin_id]
        self.node_of_hash = {bc.crc_path(tpath(trs, p)): self.node_of[p] for p in self.order if p != self.root}
        self.all_hashes = {bc.crc_path(tpath(trs, p)) for p in trs if p != self.root}
        self.parent_of = {self.node_of[c]: self.node_of[p] for p in self.order for c in trs[p]['children'] if c in self.node_of}
        # BD-5: the prefab's Origin carries the battle scale (CHIKORITA 1.75, RAYQUAZA 0.67), but every clip keys Origin's
        # scale to 1 and the meshes' bind poses match the hierarchy only at that scale. The file's rest pose takes the clips'.
        self.origin_scale = tuple(clip_origin_scale) if clip_origin_scale else tuple(trs[self.origin_id]['s'])

    def rest(self, node):
        """(translation, rotation, scale) of a node at rest, in glTF space."""
        t = self.trs[self.order[node]]
        s = self.origin_scale if node == self.origin_node else tuple(t['s'])
        return bc.conv_pos(t['t']), bc.conv_quat(t['q']), s

    def gltf_nodes(self):
        out = []
        for i, p in enumerate(self.order):
            t, q, s = self.rest(i)
            nd = {'name': self.trs[p]['name'], 'translation': list(t), 'rotation': list(q), 'scale': list(s)}
            kids = [self.node_of[c] for c in self.trs[p]['children'] if c in self.node_of]
            if kids:
                nd['children'] = kids
            out.append(nd)
        return out


# ---- matrices, for the bind poses ----

def conv_mat(m):
    """A 4x4 row-major matrix (Unity) to glTF space: S m S, S = diag(-1, 1, 1, 1)."""
    s = (-1, 1, 1, 1)
    return [[m[i][j] * s[i] * s[j] for j in range(4)] for i in range(4)]


def column_major(m):
    return [m[i][j] for j in range(4) for i in range(4)]


# ---- the .glb writer ----

GL_REPEAT, GL_CLAMP, GL_MIRROR = 10497, 33071, 33648
UNITY_WRAP_TO_GL = {0: GL_REPEAT, 1: GL_CLAMP, 2: GL_MIRROR, 3: GL_MIRROR}   # Unity: 0 repeat, 1 clamp, 2 mirror, 3 mirror once


class Glb:
    def __init__(self):
        self.bin = bytearray()
        self.j = dict(asset=dict(version='2.0', generator='FireRed Reforged 3D Brilliant Diamond reader'), scene=0,
                      scenes=[dict(nodes=[])], nodes=[], meshes=[], materials=[], textures=[], images=[],
                      samplers=[dict(wrapS=GL_REPEAT, wrapT=GL_REPEAT, magFilter=9729, minFilter=9987)],
                      accessors=[], bufferViews=[], buffers=[], skins=[], animations=[])
        self._tex = {}

    def view(self, b, target=None):
        while len(self.bin) % 4:
            self.bin.append(0)
        v = dict(buffer=0, byteOffset=len(self.bin), byteLength=len(b))
        if target:
            v['target'] = target
        self.bin += b
        self.j['bufferViews'].append(v)
        return len(self.j['bufferViews']) - 1

    def acc(self, vals, kind, comp=5126, target=34962, minmax=False):
        width = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT4': 16}[kind]
        ch = {5126: 'f', 5125: 'I', 5123: 'H'}[comp]
        flat = [x for v in vals for x in (v if width > 1 else (v,))]
        a = dict(bufferView=self.view(struct.pack('<%d%s' % (len(flat), ch), *flat), target), componentType=comp,
                 count=len(vals), type=kind)
        if minmax and vals:
            rows = [v if width > 1 else (v,) for v in vals]
            a['min'] = [min(v[k] for v in rows) for k in range(width)]
            a['max'] = [max(v[k] for v in rows) for k in range(width)]
        self.j['accessors'].append(a)
        return len(self.j['accessors']) - 1

    def texture(self, key, png, name, wrap):
        """A glTF texture index for the picture `key` (png: bytes) sampled with `wrap`; one image per key, one sampler per wrap. The image is written as a KTX2 file
        with its mip chain (mips.picture), the minFilter below asks for it."""
        k = (key, wrap)
        if k in self._tex:
            return self._tex[k]
        src = next((i for i, im in enumerate(self.j['images']) if im.get('_key') == key), None)
        if src is None:
            import mips      # here, not at the top: the reader's tests that make no picture need neither numpy nor PIL
            self.j['images'].append(dict(bufferView=self.view(mips.picture(png, name)), mimeType=mips.MIME, name=name, _key=key))      # a KTX2 file with its whole chain, as gf2glb.GLB.image writes it
            src = len(self.j['images']) - 1
        sampler = dict(wrapS=wrap[0], wrapT=wrap[1], magFilter=9729, minFilter=9987)
        if sampler not in self.j['samplers']:
            self.j['samplers'].append(sampler)
        self.j['textures'].append(dict(source=src, sampler=self.j['samplers'].index(sampler)))
        self._tex[k] = len(self.j['textures']) - 1
        return self._tex[k]

    def to_bytes(self):
        for im in self.j['images']:
            im.pop('_key', None)
        for k in ('textures', 'images', 'skins', 'animations'):
            if not self.j[k]:
                del self.j[k]
        while len(self.bin) % 4:
            self.bin.append(0)
        self.j['buffers'] = [dict(byteLength=len(self.bin))]
        js = json.dumps(self.j, separators=(',', ':')).encode()
        js += b' ' * ((4 - len(js) % 4) % 4)
        out = struct.pack('<III', 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(self.bin))
        out += struct.pack('<II', len(js), 0x4E4F534A) + js + struct.pack('<II', len(self.bin), 0x004E4942) + bytes(self.bin)
        return out


def parse_glb(data):
    """(json dict, bin bytes) of a .glb, or ValueError. For the importer's own check of what it wrote, and the tests."""
    magic, version, length = struct.unpack_from('<III', data, 0)
    if magic != 0x46546C67 or version != 2 or length != len(data):
        raise ValueError('not a glTF 2 binary')
    jl, jt = struct.unpack_from('<II', data, 12)
    if jt != 0x4E4F534A:
        raise ValueError('first chunk is not JSON')
    j = json.loads(data[20:20 + jl])
    bl, bt = struct.unpack_from('<II', data, 20 + jl)
    if bt != 0x004E4942:
        raise ValueError('second chunk is not BIN')
    return j, data[28 + jl:28 + jl + bl]


# ---- a kind, assembled ----

def write_model(skeleton, meshes, materials, clips, scale=1.0, tracks_of=None):
    """The whole .glb for one kind, as bytes.

    skeleton: a Skeleton. clips: {role: (code, bdsp_clips.Clip)}.
    materials: [dict(name, png (bytes), wrap (gl, gl), double (bool), alpha ('OPAQUE' | 'BLEND'), blend (None or one of bdsp_eyes.BLENDS: extras.lg.blend),
      alpha_factor (baseColorFactor's alpha), shader (its shader's name), colours ({property: (r, g, b, a)}, the shader's defaults filled in),
      shade_pngs ({property: (png, wrap)}))]. A picture is one image per distinct PNG, whatever material names it.
    meshes: [dict(name, pos [(x, y, z)] and nrm [(x, y, z)] already through convert_vertex, uv [(u, v)] in glTF's top-down V, joints [(4 ints)],
      weights [(4 floats)], skin_nodes [node index of every bone of this renderer], ibm [4x4 row-major in Unity space],
      prims [(triangles [(a, b, c)] already through convert_triangles, material index[, uv list for this primitive])], hidden bool)].
    The skeleton's nodes and the clips are turned to glTF space here; the caller turns each mesh's positions and normals
    with convert_vertex and its triangles with convert_triangles (BD-2) and hands over the bind matrices in Unity's own
    values (`ibm`), which are turned here.
    tracks_of: None, or a dict the looks of one variant share: a clip sampled on the same skeleton object is sampled once (the tracks are the same
    function of the clip and the skeleton, and are only read here)."""
    g = Glb()
    g.j['nodes'] = skeleton.gltf_nodes()
    root_node = 0
    mat_ids = []
    for m in materials:
        pbr = dict(metallicFactor=0.0, roughnessFactor=1.0)
        tex_index = {'_Col0Tex': g.texture(hashlib.sha256(m['png']).hexdigest(), m['png'], m['name'], m['wrap'])}
        pbr['baseColorTexture'] = dict(index=tex_index['_Col0Tex'])
        for prop, (png, wrap) in m['shade_pngs'].items():       # BD-25: the shading pictures, only when bdsp_shading asked for them
            tex_index[prop] = g.texture(hashlib.sha256(png).hexdigest(), png, m['name'] + prop, wrap)
        mat = dict(name=m['name'], pbrMetallicRoughness=pbr, doubleSided=bool(m['double']))
        if m['alpha'] == 'BLEND':
            mat['alphaMode'] = 'BLEND'
        elif m['alpha'] != 'OPAQUE':
            raise ValueError('%s: alpha mode %r is not one the battle materials are written with' % (m['name'], m['alpha']))
        if m['alpha_factor'] != 1.0:         # the shader's own _ConstantAlpha (bdsp_eyes.material_alpha_mode)
            pbr['baseColorFactor'] = [1.0, 1.0, 1.0, float(m['alpha_factor'])]
        lg = bs.char_lg(m['shader'], tex_index, m['colours'])
        if m['blend']:
            lg['blend'] = m['blend']             # the blend glTF cannot say: src/letsgo_material.rs builds the material with it
        if m.get('eye_closed'):
            lg['eye_closed'] = list(m['eye_closed'])      # BD-26: the UV step to the shut eye
        mat['extras'] = dict(lg=lg)
        if m.get('iris'):      # the sliding iris: the two pictures the game composes the eye from (src/models/iris.rs)
            iris = m['iris']
            at = {k: g.texture(hashlib.sha256(iris[k]).hexdigest(), iris[k], m['name'] + '__iris_' + k, m['wrap']) for k in ('picture', 'layer')}
            mat['extras']['lg_eye'] = dict(iris['record'], version=1, **at)
        g.j['materials'].append(mat)
        mat_ids.append(len(g.j['materials']) - 1)
    mesh_nodes = []
    for mesh in meshes:
        n = len(mesh['pos'])
        if not (len(mesh['nrm']) == len(mesh['uv']) == len(mesh['joints']) == len(mesh['weights']) == n):
            raise ValueError('mesh %s: vertex arrays differ in length' % mesh['name'])
        skin_index = len(g.j['skins'])
        flat = [v for ib in mesh['ibm'] for v in column_major(conv_mat(ib))]
        view = g.view(struct.pack('<%df' % len(flat), *flat))
        g.j['accessors'].append(dict(bufferView=view, componentType=5126, count=len(mesh['ibm']), type='MAT4'))
        g.j['skins'].append(dict(joints=list(mesh['skin_nodes']), inverseBindMatrices=len(g.j['accessors']) - 1, skeleton=root_node))
        attrs = dict(POSITION=g.acc(mesh['pos'], 'VEC3', minmax=True), NORMAL=g.acc(mesh['nrm'], 'VEC3'))
        jb = struct.pack('<%dH' % (4 * n), *[x for j in mesh['joints'] for x in j])
        g.j['accessors'].append(dict(bufferView=g.view(jb, 34962), componentType=5123, count=n, type='VEC4'))
        attrs['JOINTS_0'] = len(g.j['accessors']) - 1
        attrs['WEIGHTS_0'] = g.acc(mesh['weights'], 'VEC4')
        attrs['TEXCOORD_0'] = g.acc(mesh['uv'], 'VEC2')
        prims = []
        for prim in mesh['prims']:
            tris, mi = prim[0], prim[1]
            own_uv = prim[2] if len(prim) > 2 else None      # a picture's own tiling and offset: this primitive's UVs
            pa = attrs if own_uv is None else dict(attrs, TEXCOORD_0=g.acc(own_uv, 'VEC2'))
            prims.append(dict(attributes=pa, indices=g.acc([x for t in tris for x in t], 'SCALAR', comp=5125, target=34963),
                              material=mat_ids[mi]))
        g.j['meshes'].append(dict(name=mesh['name'], primitives=prims))
        node = dict(name='mesh_' + mesh['name'], mesh=len(g.j['meshes']) - 1, skin=skin_index)
        if mesh.get('hidden'):
            node['extras'] = dict(lg_hidden=True)
        g.j['nodes'].append(node)
        mesh_nodes.append(len(g.j['nodes']) - 1)
    faces = bdsp_faces.block({m['name']: m['face'] for m in materials if m.get('face')})
    if faces:
        g.j['scenes'][0].setdefault('extras', {})['lg_faces'] = faces
    report = {}
    for role, (code, clip) in clips.items():
        got = tracks_of.get(id(clip)) if tracks_of is not None else None
        if got is not None and got[0] is clip and got[1] is skeleton:
            tracks, times = got[2]
        else:
            tracks, times = bc.gltf_tracks(clip, skeleton.node_of_hash, skeleton.origin_node,
                                           rest_origin_xz=(skeleton.rest(skeleton.origin_node)[0][0], skeleton.rest(skeleton.origin_node)[0][2]))
            if tracks_of is not None:
                tracks_of[id(clip)] = (clip, skeleton, (tracks, times))
        t_full = g.acc(times, 'SCALAR', target=None, minmax=True)
        t_one = None
        chans, samps = [], []
        for ni in sorted(tracks):
            for path, vals in tracks[ni].items():
                if bc.is_constant(vals):
                    if t_one is None:
                        t_one = g.acc([0.0], 'SCALAR', target=None, minmax=True)
                    inp, vals = t_one, vals[:1]
                else:
                    inp = t_full
                out = g.acc(vals, 'VEC4' if path == 'rotation' else 'VEC3', target=None)
                samps.append(dict(input=inp, output=out, interpolation='LINEAR'))
                chans.append(dict(sampler=len(samps) - 1, target=dict(node=ni, path=path)))
        g.j['animations'].append(dict(name=role, channels=chans, samplers=samps))
        report[role] = dict(code=code, frames=len(times), rate=clip.rate, seconds=round(clip.stop - clip.start, 4), channels=len(chans),
                            unresolved=len(clip.unresolved(skeleton.all_hashes)))
    rootn = dict(name='letsgo_char', scale=[scale] * 3, children=[0] + mesh_nodes)
    g.j['nodes'].append(rootn)
    g.j['scenes'][0]['nodes'] = [len(g.j['nodes']) - 1]
    return g.to_bytes(), report


def convert_vertex(p):
    """A position or normal from Unity's left-handed space to glTF's right-handed (BD-2): x -> -x."""
    return (-p[0], p[1], p[2])


def convert_triangles(tris):
    """Mirroring across X turns every triangle inside out: the winding is reversed once, here (BD-2)."""
    return [(a, c, b) for a, b, c in tris]


def unit(v):
    n = math.sqrt(v[0] ** 2 + v[1] ** 2 + v[2] ** 2) or 1.0
    return (v[0] / n, v[1] / n, v[2] / n)


def normalise_weights(joints, weights):
    """Four joints and weights per vertex that sum to 1; a joint with no weight is set to 0 (glTF rejects the rest)."""
    ws = list(weights)[:4] + [0.0] * (4 - len(weights))
    js = list(joints)[:4] + [0] * (4 - len(joints))
    tot = sum(ws) or 1.0
    return tuple(int(j) if w > 0 else 0 for j, w in zip(js, ws)), tuple(w / tot for w in ws)
