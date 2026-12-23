"""A Brilliant Diamond particle system read into the move form's emitter record (FORM.md, "Particle files"): Unity's ParticleSystem,
every field named. Times in frames at 30 a second, lengths in the game's units (100 to a Unity unit, as Let's Go's)."""
RATE = 30
UNIT = 100
FALL = 981.0 / RATE / RATE                              # units a frame a frame of a gravityModifier of 1


def _n(v):
    return round(v, 4)


def _ends(curve):
    """(the larger end, the share it may fall short by) of a MinMaxCurve."""
    if curve['minMaxState'] != 3:
        return curve['scalar'], 0.0
    low, high = sorted((curve['scalar'], curve['minScalar']), key=abs)
    return high, _n(1 - low / high) if high else 0.0


def _curve(module_curve):
    top = module_curve['scalar']
    keys = module_curve.get('maxCurve', {}).get('m_Curve') or []
    return [(_n(k['time']), _n(k['value'] * top)) for k in keys]


def _gradient(g):
    g = g['maxGradient']
    colour = [[_n(g['ctime%d' % i] / 65535)] + [_n(g['key%d' % i][c]) for c in 'rgb'] for i in range(g['m_NumColorKeys'])]
    alpha = [[_n(g['atime%d' % i] / 65535), _n(g['key%d' % i]['a'])] for i in range(g['m_NumAlphaKeys'])]
    return colour, alpha


# Unity's shape numbers, in the words Let's Go's are told in (FORM.md)
SHAPES = {0: 'sphere', 2: 'hemisphere', 4: 'cone', 8: 'cone', 5: 'block', 15: 'box', 16: 'box', 10: 'circle', 12: 'line', 18: 'rectangle',
          6: 'mesh', 13: 'mesh', 14: 'mesh', 17: 'donut'}


def emitter(name, t, material=None):
    start, out = t['InitialModule'], t['EmissionModule']
    life, life_random = _ends(start['startLifetime'])
    size = _ends(start['startSize'])
    sizes = [size] + [_ends(start[k]) if start.get('size3D') else size for k in ('startSizeY', 'startSizeZ')]
    e = {'name': name, 'delay': round(_ends(t['startDelay'])[0] * RATE), 'duration': round(t['lengthInSec'] * RATE),
         'life': round(life * RATE), 'life_random': life_random,
         'size': [_n(s * UNIT) for s, _ in sizes], 'size_random': [r for _, r in sizes],
         'speed': _n(_ends(start['startSpeed'])[0] * UNIT / RATE), 'follows': bool(t['moveWithTransform'])}
    bursts = out.get('m_Bursts') or [] if out.get('enabled') else []
    if bursts:
        first = bursts[0]
        e['count'] = _n(first['countCurve']['scalar'])
        e['every'] = round(first['repeatInterval'] * RATE) if first['cycleCount'] != 1 else 0
        if len(bursts) > 1:
            e['more_bursts'] = [[round(b['time'] * RATE), _n(b['countCurve']['scalar'])] for b in bursts[1:]]
    rate = out['rateOverTime']['scalar'] if out.get('enabled') else 0
    if rate:
        e['rate'] = _n(rate / RATE)
    far = out.get('rateOverDistance', {}).get('scalar', 0) if out.get('enabled') else 0
    if far:
        e['travels'], e['per_unit'] = True, _n(far / UNIT)
    if t.get('looping'):
        e['loop'] = True
    force = t.get('ForceModule') or {}
    pull = [_ends(force[a])[0] if force.get('enabled') else 0.0 for a in 'xyz']
    fall = [round(f * UNIT / RATE / RATE, 2) + 0.0 for f in pull]
    fall[1] = round(fall[1] - start['gravityModifier']['scalar'] * FALL, 2) + 0.0
    if any(fall):
        e['fall'] = fall
    if material:
        e['blend'] = 'add' if material.get('_DestColor') == 1.0 else 'over'
        if material.get('_ColorScale', 1.0) != 1.0:
            e['bright'] = _n(material['_ColorScale'])
    if (material or {}).get('_Distortion') == 1:        # it bends what is behind it: its picture is no colour of its own
        e['distorts'] = True
        e['bend'] = [_n(material.get('_DistortionStrengthX', 0.0)), _n(material.get('_DistortionStrengthY', 0.0))]
    # what the shader makes of the picture and the two colours: 2 is the first where it is light and the second where dark
    expression = (material or {}).get('_ColorTextureExpression')
    turn = _ends(start['startRotation'])
    if turn[0]:
        e['rotation'], e['rotation_random'] = _n(turn[0]), turn[1]
    spin = t.get('RotationModule') or {}
    if spin.get('enabled') and abs(spin['curve']['scalar']) >= 0.001:
        e['spin'] = _n(spin['curve']['scalar'] / RATE)
    if t.get('SizeModule', {}).get('enabled'):
        keys = _curve(t['SizeModule']['curve'])
        if keys:
            e['grow'] = [[at, v, v, v] for at, v in keys]
    # the game's own shader takes its colour from the system's custom data where there is one
    custom, colour = t.get('CustomDataModule') or {}, t.get('ColorModule') or {}
    for key, on, gradient in (('', custom.get('enabled'), custom.get('color0')), ('', colour.get('enabled'), colour.get('gradient')),
                              ('_2', custom.get('enabled'), custom.get('color1'))):
        if on and gradient and 'colour' + key not in e:
            e['colour' + key], e['alpha' + key] = _gradient(gradient)
    if expression == 2 and 'colour_2' in e:
        e['mix'] = True
    elif expression is not None and expression != 2:    # the second colour is not used
        e.pop('colour_2', None)
        e.pop('alpha_2', None)
    sheet = t.get('UVModule') or {}
    if sheet.get('enabled'):
        e['sheet'] = [sheet['tilesX'], sheet['tilesY']]
    shape = t.get('ShapeModule') or {}
    if shape.get('enabled'):
        e['shape'] = SHAPES.get(shape.get('type', 0), 'point')
        arc = shape.get('arc', {}).get('value', 360.0)
        if 0 < arc < 360:
            e['arc'] = _n(arc * 3.14159265 / 180)
        r = shape['radius']['value'] * UNIT
        e['radius'] = [_n(r * shape['m_Scale'][a]) for a in 'xyz']
        e['position_random'] = _n(shape.get('randomPositionAmount', 0.0) * UNIT)
        if e['shape'] == 'donut':
            e['tube'] = _n(shape.get('donutRadius', 0.2) * UNIT)
        if e['shape'] == 'cone':
            e['angle'] = _n(shape.get('angle', 25.0) * 3.14159265 / 180)
            e['hollow'] = _n(1 - shape.get('radiusThickness', 1.0))
            if shape.get('type') == 8:                  # born all along it, not only at its mouth
                e['length'] = _n(shape.get('length', 5.0) * UNIT)
            turn = shape.get('m_Rotation') or {}
            tilt = [_n(turn.get(a, 0.0) * 3.14159265 / 180) for a in 'xyz']
            if any(tilt):
                e['tilt'] = tilt
    return e


def main_texture(material):
    """The pointer of a material's main picture (the game's particle shader's first), or None."""
    envs = dict(material['m_SavedProperties']['m_TexEnvs'])
    for name in ('_Texture0', '_MainTex'):
        if name in envs and envs[name]['m_Texture']['m_PathID']:
            return envs[name]['m_Texture']
    return None


def picture_of(image, floats):
    """(what the name is followed by, the picture as the material samples it): its alpha from the red channel where the material
    says so (`_AlphaTexture0Channel` 1), white where the colour does not come from it (`_ColorTextureExpression` 0)."""
    from PIL import Image
    red, white = floats.get('_AlphaTexture0Channel') == 1, floats.get('_ColorTextureExpression') == 0
    if not red and not white:
        return '', image
    r, g, b, a = image.convert('RGBA').split()
    if red:
        a = r
    if white:
        r = g = b = Image.new('L', image.size, 255)
    return ('-r' if red else '') + ('-w' if white else ''), Image.merge('RGBA', (r, g, b, a))


def multiplied(floats):
    """The further pictures of a material that multiply its first (`_ColorTexture<k>BlendType` 0: that 0 is multiply is read
    from the order the game's effect tool lists the three ways in, multiply, add, subtract); the other ways are not read."""
    return ['_Texture%d' % k for k in (1, 2) if floats.get('_ColorTexture%dBlendType' % k) == 0]


def combined(image, layers):
    """`image` times each of `layers` ((picture, (across, down))): a layer lies over the picture that many times. It is held
    still: the game's scrolling of it is not read."""
    from PIL import Image, ImageChops
    out = image.convert('RGBA')
    w, h = out.size
    for layer, (across, down) in layers:
        tile = layer.convert('RGBA').resize((max(1, round(w / (across or 1))), max(1, round(h / (down or 1)))))
        sheet = Image.new('RGBA', (w, h))
        for x in range(0, w, tile.width):
            for y in range(0, h, tile.height):
                sheet.paste(tile, (x, y))
        out = ImageChops.multiply(out, sheet)
    return out


def layers_of(bundles, material, tree, floats):
    """(what the picture's name is followed by, the layers `combined` lays over it) of a material."""
    import hashlib
    envs = dict(tree['m_SavedProperties']['m_TexEnvs'])
    layers, said = [], []
    for name in multiplied(floats):
        env = envs.get(name)
        texture = bundles.ref(material, env['m_Texture']) if env and env['m_Texture']['m_PathID'] else None
        if texture:
            held = texture.read()
            scale = (env['m_Scale']['x'], env['m_Scale']['y'])
            layers.append((held.image, scale))
            said.append('%s:%g:%g' % (held.m_Name, *scale))
    return ('-x' + hashlib.sha1('|'.join(said).encode()).hexdigest()[:6] if said else ''), layers


def mesh_of(pos, uv, tris):
    """A mesh particle's mesh as the made file holds it, from Unity's own values: in our right-handed space, the picture's
    points from its top, `tris` in one list."""
    import bdsp_reader as br
    return {'pos': [[_n(c) for c in br.convert_vertex(p)] for p in pos], 'uv': [[_n(u[0]), _n(1.0 - u[1])] for u in uv],
            'tris': [i for t in br.convert_triangles(tris) for i in t]}


def renderer_mesh(bundles, renderer, t):
    """mesh_of the mesh a particle renderer draws its particles as (`m_RenderMode` 4), or None."""
    import bdsp_unity
    source = bundles.ref(renderer, t['m_Mesh']) if t.get('m_RenderMode') == 4 else None
    if source is None:
        return None
    _, MeshHandler = bdsp_unity._unitypy()
    h = MeshHandler(source.read())
    h.process()
    step = 2 if h.m_Use16BitIndices else 4
    tris = []
    for sm in source.read().m_SubMeshes:
        first = sm.firstByte // step
        indices = [h.m_IndexBuffer[first + k] + sm.baseVertex for k in range(sm.indexCount)]
        tris += [(indices[k], indices[k + 1], indices[k + 2]) for k in range(0, len(indices) - 2, 3)]
    return mesh_of(h.m_Vertices, [(u[0], u[1]) for u in h.m_UV0], tris)


def fires(e):
    """Whether a read emitter gives any particle at all."""
    return any(k in e for k in ('count', 'rate', 'per_unit'))


def read(data, shared=(), images=None):
    """The emitters of a particle bundle's bytes (the root object that only holds the others is left out). With `images` (a dict),
    each emitter names its main picture in `texture` and `images` gets the pictures by name; `shared` are the bundles its
    materials and pictures may lie in (effect_common, fxparticle)."""
    import bdsp_unity
    bundles = bdsp_unity.Bundles([data, *shared])
    names = {o.path_id: o for o in bundles.of_type('GameObject')}
    worn = {}                                           # a game object's first material: its numbers and its picture's name
    for o in bundles.of_type('ParticleSystemRenderer'):
        t = bundles.typetree(o)
        material = next((m for m in (bundles.ref(o, p) for p in t['m_Materials']) if m), None)
        if not material:
            continue
        tree, picture, linear = bundles.typetree(material), None, False
        floats = dict(tree['m_SavedProperties']['m_Floats'])
        pointer = main_texture(tree)
        texture = bundles.ref(material, pointer) if pointer and images is not None else None
        if texture and floats.get('_Distortion') == 1:      # an offset map: its values as they are, no colour made of them
            held = texture.read()
            picture, linear = held.m_Name + '-bend', True
            images.setdefault(picture, held.image)
        elif texture:
            held = texture.read()
            suffix, image = picture_of(held.image, floats)
            more, layers = layers_of(bundles, material, tree, floats)
            if layers:
                image = combined(image, layers)
            picture = held.m_Name + suffix + more
            linear = getattr(held, 'm_ColorSpace', 1) == 0      # Unity: 0 its values are linear ones
            images.setdefault(picture, image)
        worn[t['m_GameObject']['m_PathID']] = floats, picture, linear, renderer_mesh(bundles, o, t)
    out = []
    for o in bundles.of_type('ParticleSystem'):
        t = bundles.typetree(o)
        go = names.get(t['m_GameObject']['m_PathID'])
        floats, picture, linear, mesh = worn.get(t['m_GameObject']['m_PathID'], (None, None, False, None))
        made = emitter(bundles.typetree(go)['m_Name'] if go else str(o.path_id), t, floats)
        if fires(made):
            if mesh:
                made['mesh'] = mesh
            if picture:
                made['texture'] = picture
                if linear:
                    made['linear'] = True
            out.append(made)
    return out
