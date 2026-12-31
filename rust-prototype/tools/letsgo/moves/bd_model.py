"""A Brilliant Diamond effect model (a Unity prefab: transforms, meshes with one picture, at most one clip) made into a .glb the
game loads as it loads Let's Go's effect models: in metres (a Unity unit is a metre), unlit, see-through by its picture."""
import io
import os
import struct

import bdsp_clips as bc
import bdsp_reader as br

CLIP = 'Play'


def tree_order(trs):
    """The transforms of a prefab's file, every tree of it (one holds two), a parent before its children."""
    order = []

    def walk(p):
        order.append(p)
        for c in trs[p]['children']:
            walk(c)
    for p, t in trs.items():
        if t['parent'] is None:
            walk(p)
    return order


def linear(c):
    """Linear light of a screen colour, as a Unity material's colour is read."""
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


#: Delphis/Character/Standard, the shader of the effect models' parts, by its own id in Brilliant Diamond's shader bundle.
STANDARD = 6563995300646652156


def own_look(tree):
    """(the .glb's colour factor or None, the look the player draws or None) of a material, by its tree, that wears no picture, as its
    shader draws it (design/hammer-arm-light-cells-design-1231.md; on the screen, the game's colour space being gamma): the body is
    `_Color` times `_ColorIntensity`, from 0.88 of it facing away from the light to 1.32 facing it, smoothly; `_RimColor` is an edge by
    the eye. `_BlendShadowScale` and `_Cascade` are left over in the material: the shader reads neither. A part of another shader keeps
    its colour and its edge alone."""
    saved = tree['m_SavedProperties']
    colours, floats = dict(saved['m_Colors']), dict(saved['m_Floats'])
    colour = colours.get('_Color')
    rim_colour = colours.get('_RimColor')
    scale, power = floats.get('_RimScale', 0.0), round(floats.get('_RimPower', 1.0), 4)
    if colour is None or tree.get('m_Shader', {}).get('m_PathID') != STANDARD:
        look = None
        if rim_colour is not None:
            rim = [round(linear(rim_colour[c]) * scale, 4) for c in 'rgb']
            look = {'rim': rim, 'power': power} if any(rim) else None
        return None if colour is None else [*(linear(colour[c]) for c in 'rgb'), colour['a']], look
    # (0.88, 1.32 and the edge's 1.17 are read from one real picture: they hold one ground's colour grading)
    body = [colour[c] * floats.get('_ColorIntensity', 1.0) for c in 'rgb']
    lit = [linear(min(1.0, 1.32 * b)) for b in body]
    shade = [round(linear(min(1.0, 0.88 * b)) / l, 4) if l else 1.0 for b, l in zip(body, lit)]
    dark_rim = colours.get('_RimColorShadow', rim_colour)
    rim = [0.0, 0.0, 0.0]
    if rim_colour is not None:
        for n, c in enumerate('rgb'):
            at = min(1.0, 1.21 * body[n])
            edge = 1.17 * (dark_rim[c] + 0.75 * (rim_colour[c] - dark_rim[c])) ** 2 * scale
            rim[n] = round(linear(min(1.0, at + edge)) - linear(at), 4)
    look = dict(rim=rim, power=power,
                lit={'shade': shade, 'shade_range': 1.0, 'glint': [0.0, 0.0, 0.0], 'glint_range': 1.0, 'glint_table': NO_GLINT,
                     'shade_table': RAMP})
    if any(rim):
        look['rim_gain'] = round(floats.get('_RimStrength', 1.0), 4)
    return [*lit, colour['a']], look


def drawn_solid(tree):
    """Whether a material's own blend lays nothing under it through: the source whole, what stands behind not at all, its depth
    written."""
    floats = dict(tree['m_SavedProperties']['m_Floats'])
    return floats.get('_SrcBlend') == 1 and floats.get('_DstBlend', 0) == 0 and floats.get('_ZWrite') == 1


#: A lit look names a highlight's table; a part with no highlight wears this black one.
NO_GLINT = 'made/pictures/bd-no-glint.png'
#: The shade's ramp: 256 greys, read across by half the surface's facing to the light plus a half.
RAMP = 'made/pictures/bd-smooth.png'


def smooth_ramp():
    """The share of the way from the dark end to the lit one, in linear light, where the screen's own goes straight."""
    low = (2 / 3) ** 2.2
    return [round(255 * ((2 / 3 + x / 255 / 3) ** 2.2 - low) / (1 - low)) for x in range(256)]


def lit_tables(out_dir, looks):
    """Writes the tables `looks` ({part: look}) name that no game file holds."""
    if any((look.get('lit') or {}).get('glint_table') == NO_GLINT for look in looks.values()):
        from PIL import Image
        path = os.path.join(out_dir, NO_GLINT)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        Image.new('RGBA', (2, 2), (0, 0, 0, 255)).save(path)
    if any((look.get('lit') or {}).get('shade_table') == RAMP for look in looks.values()):
        from PIL import Image
        path = os.path.join(out_dir, RAMP)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        ramp = Image.new('L', (256, 1))
        ramp.putdata(smooth_ramp())
        ramp.convert('RGBA').save(path)


def glb(nodes, meshes, tracks=None):
    """The .glb of a model, as bytes, from Unity's own values.
    nodes: [{name, parent (an index or None), t, q, s}], a parent before its children; one or more without a parent.
    meshes: [{name, node, pos, uv (Unity's, up from the bottom), tris, png (bytes or None), bones (node indices) or None, joints,
    weights, ibm (4x4 row-major, one a bone), colour (linear RGBA, for one without a picture), solid (`drawn_solid`)}]: a mesh with bones hangs on them, one without stands on its node.
    tracks: None, or (times, {node: {'translation' | 'rotation' | 'scale': [value a time]}}) already in glTF's space."""
    g = br.Glb()
    for i, n in enumerate(nodes):
        node = {'name': n['name'], 'translation': list(bc.conv_pos(n['t'])), 'rotation': list(bc.conv_quat(n['q'])), 'scale': list(n['s'])}
        kids = [k for k, m in enumerate(nodes) if m['parent'] == i]
        if kids:
            node['children'] = kids
        g.j['nodes'].append(node)
    for mesh in meshes:
        material = dict(name=mesh['name'], doubleSided=True, alphaMode='OPAQUE' if mesh.get('solid') else 'BLEND', extensions={'KHR_materials_unlit': {}},
                        pbrMetallicRoughness=dict(metallicFactor=0.0, roughnessFactor=1.0))
        if mesh['png']:
            tex = g.texture(mesh['name'], mesh['png'], mesh['name'], (br.GL_REPEAT, br.GL_REPEAT))
            material['pbrMetallicRoughness']['baseColorTexture'] = dict(index=tex)
        elif mesh.get('colour'):
            material['pbrMetallicRoughness']['baseColorFactor'] = mesh['colour']
        g.j['materials'].append(material)
        attrs = dict(POSITION=g.acc([br.convert_vertex(p) for p in mesh['pos']], 'VEC3', minmax=True))
        attrs['TEXCOORD_0'] = g.acc([(u, 1.0 - v) for u, v in mesh['uv']], 'VEC2')
        if mesh.get('normals'):      # turned as the points are, else as the file holds them
            attrs['NORMAL'] = g.acc([br.convert_vertex(n) for n in mesh['normals']], 'VEC3')
        own = dict(name='mesh_' + mesh['name'])
        if mesh['bones']:
            count = len(mesh['pos'])
            flat = struct.pack('<%dH' % (4 * count), *[x for j in mesh['joints'] for x in j])
            g.j['accessors'].append(dict(bufferView=g.view(flat, 34962), componentType=5123, count=count, type='VEC4'))
            attrs['JOINTS_0'] = len(g.j['accessors']) - 1
            attrs['WEIGHTS_0'] = g.acc(mesh['weights'], 'VEC4')
            binds = [v for m in mesh['ibm'] for v in br.column_major(br.conv_mat(m))]
            g.j['accessors'].append(dict(bufferView=g.view(struct.pack('<%df' % len(binds), *binds)), componentType=5126,
                                         count=len(mesh['ibm']), type='MAT4'))
            g.j['skins'].append(dict(joints=list(mesh['bones']), inverseBindMatrices=len(g.j['accessors']) - 1))
            own['skin'] = len(g.j['skins']) - 1
        indices = g.acc([x for t in br.convert_triangles(mesh['tris']) for x in t], 'SCALAR', comp=5125, target=34963)
        g.j['meshes'].append(dict(name=mesh['name'], primitives=[dict(attributes=attrs, indices=indices, material=len(g.j['materials']) - 1)]))
        own['mesh'] = len(g.j['meshes']) - 1
        g.j['nodes'].append(own)
        if not mesh['bones']:
            g.j['nodes'][mesh['node']].setdefault('children', []).append(len(g.j['nodes']) - 1)
    if tracks and tracks[1]:
        times, moving = tracks
        at = g.acc(times, 'SCALAR', target=None, minmax=True)
        channels, samplers = [], []
        for node in sorted(moving):
            for path, values in moving[node].items():
                out = g.acc(values, 'VEC4' if path == 'rotation' else 'VEC3', target=None)
                samplers.append(dict(input=at, output=out, interpolation='LINEAR'))
                channels.append(dict(sampler=len(samplers) - 1, target=dict(node=node, path=path)))
        g.j['animations'].append(dict(name=CLIP, channels=channels, samplers=samplers))
    if meshes:
        g.j['extensionsUsed'] = ['KHR_materials_unlit']
    top = [i for i, n in enumerate(nodes) if n['parent'] is None] + [i for i, n in enumerate(g.j['nodes']) if i >= len(nodes) and 'skin' in n]
    g.j['scenes'][0]['nodes'] = top
    return g.to_bytes()


def read(data, shared=()):
    """(the .glb, whether it has a clip, {part name: its look}) of an effect model bundle's bytes, or None when it draws nothing (a locator). `shared`
    are the bundles its materials lie in."""
    import bdsp_unity
    from . import bd_particles
    _, MeshHandler = bdsp_unity._unitypy()
    bundles = bdsp_unity.Bundles([data, *shared])
    own = bdsp_unity.cab_of(next(iter(bundles.of_type('Animator'))).assets_file.name)
    trs = bdsp_unity.transforms(bundles, own)
    order = tree_order(trs)
    node_of = {p: i for i, p in enumerate(order)}
    nodes = [dict(name=trs[p]['name'], parent=node_of.get(trs[p]['parent']), t=trs[p]['t'], q=trs[p]['q'], s=trs[p]['s']) for p in order]
    node_of_go = {trs[p]['go']: node_of[p] for p in order}
    filters = {bundles.typetree(o)['m_GameObject']['m_PathID']: (o, bundles.typetree(o)['m_Mesh']) for o in bundles.of_type('MeshFilter')}
    meshes, looks = [], {}
    for kind in ('SkinnedMeshRenderer', 'MeshRenderer'):
        for renderer in bundles.of_type(kind):
            t = bundles.typetree(renderer)
            go = t['m_GameObject']['m_PathID']
            holder, pointer = (renderer, t['m_Mesh']) if kind == 'SkinnedMeshRenderer' else filters[go]
            source = bundles.ref(holder, pointer)
            if source is None:
                raise ValueError('a mesh in a bundle that is not loaded')
            h = MeshHandler(source.read())
            h.process()
            png = colour = look = None
            solid = False
            material = next((m for m in (bundles.ref(renderer, p) for p in t['m_Materials']) if m), None)
            if material:
                main = bd_particles.main_texture(bundles.typetree(material))
                texture = bundles.ref(material, main) if main else None
                if texture:
                    buffer = io.BytesIO()
                    texture.read().image.save(buffer, 'PNG')
                    png = buffer.getvalue()
                else:
                    tree = bundles.typetree(material)
                    colour, look = own_look(tree)
                    solid = drawn_solid(tree)
            step = 2 if h.m_Use16BitIndices else 4
            tris = []
            for sm in source.read().m_SubMeshes:
                first = sm.firstByte // step
                idx = [h.m_IndexBuffer[first + k] + sm.baseVertex for k in range(sm.indexCount)]
                tris += [(idx[k], idx[k + 1], idx[k + 2]) for k in range(0, len(idx) - 2, 3)]
            mesh = dict(name='%s_%d' % (nodes[node_of_go[go]]['name'], len(meshes)), node=node_of_go[go], pos=list(h.m_Vertices),
                        uv=[(u[0], u[1]) for u in h.m_UV0], tris=tris, png=png, bones=None, colour=colour, solid=solid)
            if look:
                looks[mesh['name']] = look
                if h.m_Normals:
                    mesh['normals'] = [tuple(n[:3]) for n in h.m_Normals]
            if kind == 'SkinnedMeshRenderer' and t['m_Bones'] and h.m_BoneIndices:
                bones = [node_of[b['m_PathID']] for b in t['m_Bones']]
                indices, weights = h.m_BoneIndices, h.m_BoneWeights
                if not weights:
                    indices, weights = bdsp_unity.one_bone_skin(mesh['name'], indices, len(bones))
                joints, weights = zip(*[br.normalise_weights(i, w) for i, w in zip(indices, weights)])
                binds = [[[b['e%d%d' % (i, j)] for j in range(4)] for i in range(4)] for b in bundles.typetree(source)['m_BindPose']]
                mesh.update(bones=bones, joints=list(joints), weights=list(weights), ibm=binds)
            meshes.append(mesh)
    if not meshes:
        return None
    tracks = None
    clips = [o for o in bundles.of_type('AnimationClip') if bdsp_unity.cab_of(o.assets_file.name) == own]
    if clips:
        hashes = {bc.crc_path(br.tpath(trs, p)): node_of[p] for p in order if trs[p]['parent'] is not None}
        moving, times = bc.gltf_tracks(bc.Clip(bundles.typetree(clips[0])), hashes)
        tracks = (times, moving)
    return glb(nodes, meshes, tracks), bool(tracks and tracks[1]), looks
