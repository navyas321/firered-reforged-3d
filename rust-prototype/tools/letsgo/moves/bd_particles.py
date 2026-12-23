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


def emitter(name, t):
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
    gravity = start['gravityModifier']['scalar']
    if gravity:
        e['gravity'] = _n(round(gravity * FALL, 2))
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
    shape = t.get('ShapeModule') or {}
    if shape.get('enabled'):
        r = shape['radius']['value'] * UNIT
        e['radius'] = [_n(r * shape['m_Scale'][a]) for a in 'xyz']
        e['position_random'] = _n(shape.get('randomPositionAmount', 0.0) * UNIT)
    return e


def fires(e):
    """Whether a read emitter gives any particle at all."""
    return any(k in e for k in ('count', 'rate', 'per_unit'))


def read(data):
    """The emitters of a particle bundle's bytes (the root object that only holds the others is left out)."""
    import bdsp_unity
    UnityPy, _ = bdsp_unity._unitypy()
    objects = UnityPy.load(data).objects
    names = {o.path_id: o for o in objects if o.type.name == 'GameObject'}
    out = []
    for o in objects:
        if o.type.name == 'ParticleSystem':
            t = o.read_typetree()
            go = names.get(t['m_GameObject']['m_PathID'])
            made = emitter(go.read_typetree()['m_Name'] if go else str(o.path_id), t)
            if fires(made):
                out.append(made)
    return out
