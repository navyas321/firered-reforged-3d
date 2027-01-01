"""A Brilliant Diamond particle system read into the move form's emitter record (FORM.md, "Particle files"): Unity's ParticleSystem,
every field named. Times in frames at 30 a second, lengths in the game's units (100 to a Unity unit, as Let's Go's)."""
import math
import zlib

RATE = 30
UNIT = 100
FOREVER = 1e5
FALL = 981.0 / RATE / RATE                              # units a frame a frame of a gravityModifier of 1


def _n(v):
    return round(v, 4)


def _ends(curve):
    """(the larger end, the share it may fall short by) of a MinMaxCurve."""
    if curve['minMaxState'] != 3:
        return curve['scalar'], 0.0
    low, high = sorted((curve['scalar'], curve['minScalar']), key=abs)
    return high, _n(1 - low / high) if high else 0.0


def _over_life(curve):
    """[radians a frame, by chance] of a turn over life's curve: the middle of its two ends and the way between them."""
    if not curve:
        return [0.0, 0.0]
    low = curve['minScalar'] if curve['minMaxState'] == 3 else curve['scalar']
    return [_n((curve['scalar'] + low) / 2 / RATE), _n(abs(curve['scalar'] - low) / RATE)]


def _turn_keys(curve):
    """A turn over life given as a curve (state 1) or between two (2): (the keys, the lower curve's or None) as shares of its
    number, at shares of the life; 'nothing' where the curves are nothing everywhere; None where the file gives numbers
    (BUG-5e1a7c35: EARTH POWER's slabs turn for a quarter of their life and then stand)."""
    if not curve or curve.get('minMaxState') not in (1, 2):
        return None
    ends = [curve.get('maxCurve')] + ([curve.get('minCurve')] if curve['minMaxState'] == 2 else [])
    keys = [[list(k) for k in _curve({'scalar': 1.0, 'maxCurve': end or {}})] for end in ends]
    if not keys[0]:
        return None
    if not any(v for one in keys for _t, v in one):
        return 'nothing'
    return keys[0], keys[1] if len(keys) > 1 and keys[1] else None


def _curve(module_curve):
    top = module_curve['scalar']
    keys = module_curve.get('maxCurve', {}).get('m_Curve') or []
    out = [(_n(k['time']), _n(k['value'] * top)) for k in keys[:1]]
    for a, b in zip(keys, keys[1:]):
        t0, t1, p0, p1 = a['time'], b['time'], a['value'], b['value']
        into, away = a.get('outSlope', float('inf')), b.get('inSlope', float('inf'))
        if 'outSlope' in a and (math.isinf(into) or math.isinf(away)):     # a step: the value is held until the next key
            out.append((_n(t1), _n(p0 * top)))
        elif 'outSlope' in a:
            # Unity's Hermite from key to key by their slopes (a weighted key's weights are left as a third): points between only
            # where the curve leaves the straight line.
            m0, m1 = into * (t1 - t0), away * (t1 - t0)
            between = []
            for s in (0.25, 0.5, 0.75):
                v = ((2 * s ** 3 - 3 * s * s + 1) * p0 + (s ** 3 - 2 * s * s + s) * m0 + (3 * s * s - 2 * s ** 3) * p1 + (s ** 3 - s * s) * m1)
                between.append((s, v))
            if any(abs(v - (p0 + (p1 - p0) * s)) > 0.02 for s, v in between):
                out += [(_n(t0 + (t1 - t0) * s), _n(v * top)) for s, v in between]
        out.append((_n(t1), _n(p1 * top)))
    return out


def _keys(g):
    """(the colour keys, the alpha keys) of a Unity gradient."""
    colour = [[_n(g['ctime%d' % i] / 65535)] + [_n(g['key%d' % i][c]) for c in 'rgb'] for i in range(g['m_NumColorKeys'])]
    alpha = [[_n(g['atime%d' % i] / 65535), _n(g['key%d' % i]['a'])] for i in range(g['m_NumAlphaKeys'])]
    if g.get('m_Mode') == 1:                            # Fixed: each key's value is held back to the key before it
        colour, alpha = _stepped(colour), _stepped(alpha)
    return colour, alpha


def _stepped(keys):
    """Keys [time, value...] read as steps: between two keys the later one's value stands."""
    out = keys[:1]
    for a, b in zip(keys, keys[1:]):
        out += [[a[0]] + b[1:], b]
    return out


def _one(c):
    return [[0.0] + [_n(c[k]) for k in 'rgb']], [[0.0, _n(c['a'])]]


def colour_record(rec):
    """(colour keys, alpha keys, the low end as such a pair or None, one colour of them a particle) of a Unity colour record, by its
    state (`minMaxState`): 0 one colour, 1 a gradient, 2 between two colours, 3 between two gradients, 4 any colour of a gradient.
    None: a state not known."""
    state = rec.get('minMaxState', 1)
    if state == 0:
        return _one(rec['maxColor']) + (None, False)
    if state == 1:
        return _keys(rec['maxGradient']) + (None, False)
    if state == 2:
        return _one(rec['maxColor']) + (_one(rec['minColor']), False)
    if state == 3:
        return _keys(rec['maxGradient']) + (_keys(rec['minGradient']), False)
    if state == 4:
        return _keys(rec['maxGradient']) + (None, True)
    return None


def numbers(e, x):
    """`x` with 0 where the file holds "not a number" (read as a screen writes one; a reading). A number without end is none
    either, and holds the move."""
    if isinstance(x, (list, tuple)):
        return type(x)(numbers(e, v) for v in x)
    if isinstance(x, float) and not math.isfinite(x):
        if x == x:
            e['unread'].add('colour state')
        return 0.0
    return x


def _at(keys, t):
    """The values of `keys` ([[time, value, ...], ...]) at `t`, straight between two keys and held past the ends."""
    before = keys[0]
    for key in keys:
        if key[0] >= t:
            span = key[0] - before[0]
            share = (t - before[0]) / span if span > 0 else 1.0
            return [a + (b - a) * share for a, b in zip(before[1:], key[1:])] if key is not before else list(key[1:])
        before = key
    return list(before[1:])


def _times(a, b):
    """Two runs of keys multiplied, at every time either has one; where either steps (two keys at one moment), both sides."""
    out = []
    for t in sorted({k[0] for k in a} | {k[0] for k in b}):
        out.append([t] + [_n(x * y) for x, y in zip(_at(a, t), _at(b, t))])
        at = [[k for k in keys if k[0] == t] for keys in (a, b)]
        if any(len(own) > 1 for own in at):
            after = [own[-1][1:] if own else _at(keys, t) for own, keys in zip(at, (a, b))]
            out.append([t] + [_n(x * y) for x, y in zip(*after)])
    return out


WHITE = ([[0.0, 1.0, 1.0, 1.0]], [[0.0, 1.0]], None, False)


def colours(e, t, stripe=None):
    """The colours of a system: the game's own shader takes its two from the system's custom data where that is on; the start
    colour and the colour over life are then a tint over the finished colour (without custom data the colour over life is the colour).
    A material that says stripe takes its own two colours (`stripe`: `_StripeColor0` and `_StripeColor1` as rgba) in place of the
    custom data: a trail cannot carry the particle's two."""
    custom, over = t.get('CustomDataModule') or {}, t.get('ColorModule') or {}

    def read(rec):
        got = colour_record(rec)
        if got is None:
            e['unread'].add('colour state')
        return numbers(e, got)

    def put(key, got):
        colour, alpha, low, pick = got
        e['colour' + key], e['alpha' + key] = colour, alpha
        if low:
            e['colour%s_low' % key], e['alpha%s_low' % key] = low
        if pick:
            e['colour_pick'] = True

    on = custom.get('enabled')
    for n, (key, name) in enumerate((('', 'color0'), ('_2', 'color1'))):
        if stripe:
            got = read({'minMaxState': 0, 'maxColor': dict(zip('rgba', stripe[n]))})
        else:
            got = read(custom[name]) if on and custom.get(name) else None
        if got:
            put(key, got)
            e['own_colours'] = True
    life = read(over['gradient']) if over.get('enabled') and over.get('gradient') else None
    tints = [read(t['InitialModule']['startColor'])] if t['InitialModule'].get('startColor') else []
    if life and 'colour' not in e:
        put('', life)
    elif life:
        tints.append(life)
    tint = WHITE
    for more in filter(None, tints):
        low = None
        if tint[2] or more[2]:
            low = tuple(_times(a, b) for a, b in zip(tint[2] or tint[:2], more[2] or more[:2]))
        tint = (_times(tint[0], more[0]), _times(tint[1], more[1]), low, tint[3] or more[3])
    colour, alpha, low, pick = tint
    plain = lambda keys: all(v == 1.0 for k in keys for v in k[1:])
    if not (plain(colour) and plain(alpha) and (low is None or plain(low[0]) and plain(low[1]))):
        e['tint'], e['tint_alpha'] = colour, alpha
        if low:
            e['tint_low'], e['tint_alpha_low'] = low
        if pick:
            e['colour_pick'] = True


# how the material puts the picture and the two colours together (`_ColorTextureExpression`): the first alone (the picture white),
# the first times the picture, that plus the second times one less the picture, that plus the second (1 and 3 are a reading)
COMBINES = {0: 'colour', 1: 'picture', 2: 'mix', 3: 'add'}
DRAWS = {0: 'billboard', 1: 'stretched', 2: 'flat', 3: 'upright', 4: 'mesh', 5: 'none'}
# (`_SrcColor`, `_DestColor`, `_BlendOpColor`), Unity's numbers (0 zero, 1 one, 3 source colour, 4 one less what is behind, 5 source
# alpha, 10 one less source alpha; op 0 add, 2 what is behind less the picture): the word, and what else the player is to do. (1, 0)
# is drawn solid (a reading); (1, 1) adds with the alpha taken for 1 (a reading). Each is cut where its material asks the alpha test.
# The particle shader's pass takes its blend from these numbers, so two more are said by what they do: (3, 10, 0) the colour
# times itself over what is behind ("squared"), (5, 10, 2) the picture taken from what is behind ("reverse"). (5, 0, 0), nothing
# of what is behind, stays unread: its material also asks for the alpha test, which is not read.
BLENDS = {(5, 1, 0): ('add', None), (5, 10, 0): ('over', None), (5, 1, 2): ('subtract', None), (0, 3, 0): ('multiply', None),
          (4, 1, 0): ('screen', None), (1, 0, 0): ('over', 'solid'), (1, 10, 0): ('over', 'premultiplied'), (1, 1, 0): ('add', 'solid'),
          (3, 10, 0): ('squared', None), (5, 10, 2): ('reverse', None),
          # (one, the back's own alpha): the back of a battle is solid, so it is (1, 1)
          (1, 7, 0): ('add', 'solid')}
# What the reader does not read, by name. HOLDS: the move keeps our look (moves/made.py `lacks`). Every other name is only said.
HOLDS = ('colour state', 'combine', 'blend pair', 'render mode', 'sheet grid', 'sheet time', 'sub-emitter', 'trail', 'primitive colour',
         'primitive alpha', 'alpha expression', 'fresnel', 'starting half turn', 'picture channel')
# The names a material's keywords may carry (the shader's own): these start the ones whose number is read, or asks nothing we miss...
KEYWORD_STARTS = ('_ALPHAEXPRESSION_', '_ALPHAPRIMITIVE', '_COLORPRIMITIVE', '_ALPHATEXTURE', '_COLORTEXTURE', '_MULTITEXTUREMODE_',
                  '_DISTORTION_', '_FRESNELALPHATYPE_', '_SOFTPARTICLESENABLED_', '_MESHENABLED_', '_MULCOLORENABLED_', '_ALPHATEST_',
                  '_LIGHTCOLORENABLED_')
# ...and these stand alone. Any other keyword is one the reader has no row for: it holds its move.
KEYWORDS = frozenset(('_ALPHABLEND_ON', '_CASCADE_SINGLE', '_STRIPEENABLED_OFF', '_STRIPEENABLED_ON', '_COMBINERANIM0', '_SPHEREMAPENABLED_TEX0_OFF',
                      '_SPHEREMAPENABLED_TEX1_OFF', '_SPHEREMAPENABLED_TEX2_OFF'))


def component_picture(image, sx, sy, across=1, down=1, turn=0.0):
    """A card's picture as its component's scale shows it, cell by cell of a sheet of `across` by `down`: up to 1 that share of it
    about its middle, above 1 the picture that many times from its lower left corner (as Unity lays a repeated picture), mirrored
    below 0. A `turn` of quarters turns each cell first, counter to the clock for a turn above 0 (the trail's reading)."""
    from PIL import Image
    if across * down > 1:
        width, height = image.width // across, image.height // down
        cells = [[component_picture(image.crop((c * width, r * height, (c + 1) * width, (r + 1) * height)), sx, sy, turn=turn)
                  for c in range(across)] for r in range(down)]
        wide, high = cells[0][0].size
        sheet = Image.new(cells[0][0].mode, (wide * across, high * down))
        for r, row in enumerate(cells):
            for c, cell in enumerate(row):
                sheet.paste(cell, (c * wide, r * high))
        return sheet
    quarters = round(turn / (math.pi / 2)) % 4
    if quarters:
        image = image.transpose((None, Image.Transpose.ROTATE_90, Image.Transpose.ROTATE_180, Image.Transpose.ROTATE_270)[quarters])
    width, height = image.size
    wide, high = max(1, round(width * abs(sx))), max(1, round(height * abs(sy)))
    left = (width - wide) // 2 if wide <= width else 0
    top = (height - high) // 2 if high <= height else height - high      # above 1 the lower left stays put
    out = Image.new(image.mode, (wide, high))
    for x in range(0, wide, width) if wide > width else (-left,):
        for y in range(high - height, -height, -height) if high > height else (-top,):
            out.paste(image, (x, y))
    if sx < 0:
        out = out.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
    return out.transpose(Image.Transpose.FLIP_TOP_BOTTOM) if sy < 0 else out


def slot_said(controller, k):
    """(turn, across, down) a `MaterialController` gives its picture `k`: each slot has its own, unturned and once where it says none."""
    turns_, scales = controller.get('_UvRotation') or [], controller.get('_UvScale0') or []
    return (turns_[k]['x'] if k < len(turns_) else 0.0, *(scale_said(scales[k]) if k < len(scales) else (1.0, 1.0)))


def held_at_edge(image, sx, sy, wrap):
    """(picture, across, down): a picture clamped on an axis (`wrap` 1 across, down) holds its edge above 1 there instead of
    repeating, from the lower left as `component_picture` lays it; the axis that is so filled is then laid once."""
    w, h = image.size
    if wrap[0] == 1 and sx > 1:
        out = image.crop((0, 0, max(w, round(w * sx)), h))
        out.paste(image.crop((w - 1, 0, w, h)).resize((out.width - w, h)), (w, 0))
        image, sx, w = out, 1.0, out.width
    if wrap[1] == 1 and sy > 1:
        out = image.crop((0, 0, w, max(h, round(h * sy))))
        out.paste(image, (0, out.height - h))
        out.paste(image.crop((0, 0, w, 1)).resize((w, out.height - h)), (0, 0))
        image, sy = out, 1.0
    return image, sx, sy


def laid_apart(first, layers, own, sx, sy, across, down, turn):
    """The joined picture where a further picture's slot says other than the first's: each is laid by its own (`own`, as
    `slot_said` gives them) and they are joined then. A further picture's quarter turn turns it whole, not cell by cell: the
    turn is of the coordinates after the sheet's cell, so a strip of frames across lies down the sheet (RAIN DANCE's splash,
    BUG-5e1a7c1b)."""
    from PIL import Image
    base = component_picture(first, sx, sy, across, down, turn)
    laid, turned = [], False
    for (layer, times, *blends), (its_turn, x, y, wrap) in zip(layers, own):
        quarters = round(its_turn / (math.pi / 2)) % 4
        if quarters:
            layer = layer.transpose((None, Image.Transpose.ROTATE_90, Image.Transpose.ROTATE_180, Image.Transpose.ROTATE_270)[quarters])
            turned = True
            wrap = wrap[::-1] if quarters % 2 else wrap
        if across * down == 1:
            layer, x, y = held_at_edge(layer, x, y, wrap)
        if (x, y) != (1.0, 1.0):
            layer = component_picture(layer, x, y, across, down)
        laid.append((layer, times, *blends))
    if turned:      # the turned picture's frames are the measure: the first's cells, long and thin after their turn, are brought to it
        base = base.resize(laid[0][0].size)
    return combined(base, laid)


def scale_said(scale):
    """A component's first picture scale as (across, down): 0 by 0 is taken as none given (1 by 1)."""
    return (1.0, 1.0) if scale['x'] == 0 and scale['y'] == 0 else (scale['x'], scale['y'])


def part_picture(image, sx, sy, across, down, turn, wrap):
    """`component_picture`, a picture its texture clamps holding its edge above 1 first (as `laid_apart`'s further ones do): a
    repeat cut its second cloud straight across RAPID SPIN's band (BUG-5e1a7bea). Unturned single pictures only."""
    if across * down == 1 and not round(turn / (math.pi / 2)) % 4:
        image, sx, sy = held_at_edge(image, sx, sy, wrap)
    return component_picture(image, sx, sy, across, down, turn)


def component_applies(mode, turn, sx, sy):
    """Whether the component's scale (and turn) is laid on the emitter's picture: cards, stretched cards and meshes (Unity's render
    modes 0, 1 and 4), unturned; a card (mode 0) or a mesh (mode 4) also where it is turned by quarters."""
    quarter = abs(turn - round(turn / (math.pi / 2)) * math.pi / 2) < 0.02
    return mode in (0, 1, 4) and (not turn or mode in (0, 4) and quarter) and sx != 0 and sy != 0


# Keywords the game's shader holds no variant of (`no_variant`): the material says them and nothing is drawn differently.
NO_VARIANT = frozenset(('_COMBINER_ZOFFSET_WATER_ALPHA',))
# A rim by the view angle that the real move does not show (BLAST BURN's smoke: one dark colour to its soft edge, no other-coloured
# rim; a reading borne out by one frame): the combiner no longer holds its move and is drawn as every combiner's stand-in, the first
# picture times the colour. Its further pictures are not multiplied in: joined so, the puffs all but vanished, unlike the frame.
UNSEEN_RIM = frozenset(('_COMBINER_FRESNEL_ONECOLOR_TEX2MULTIPLY',))


def said_words(words):
    """The keywords of `words` that can change what is drawn."""
    from . import lg_particles
    return [w for w in words if w not in NO_VARIANT or 'no_variant' not in lg_particles.ON]


def unknown_keywords(words):
    """What is said of the keywords the reader has no row for: a combiner by its name, any other as a keyword."""
    from . import lg_particles
    return {'combiner ' + w[len('_COMBINER_'):].lower() if w.startswith('_COMBINER_') else 'keyword ' + w.lstrip('_').lower()
            for w in said_words(words) if w not in KEYWORDS and not w.startswith(KEYWORD_STARTS)
            and (w not in UNSEEN_RIM or 'rim_unseen' not in lg_particles.ON)}


def combiner_of(floats):
    """The name of the combiner a material's keywords ask for (`_COMBINER_...`), or None."""
    return next((w[len('_COMBINER_'):].lower() for w in sorted(said_words(floats.get('_keywords', ()))) if w.startswith('_COMBINER_')), None)


def real_keys(keys):
    """A material's `_CombinerAnim0_0..7` without the slots it does not use: all four numbers nothing, after the first. A key past the
    first stands later in the life than the one before, so it is never all nothing."""
    keys = list(keys)
    while len(keys) > 1 and not any(keys[-1]):
        keys.pop()
    return keys


# A light key that changes only at the start of the life, and then holds: the held one is read (a reading; the player takes one
# figure for a life). This is the latest share of the life by which it must hold.
SETTLED = 0.2


def held_key(keys):
    """The (x, y) a material's light keys hold for the life: their one figure, or the one they settle on by `SETTLED`; None else."""
    figure = lambda k: (round(k[0], 4), round(k[1], 4))
    if len({figure(k) for k in keys}) == 1:
        return keys[0][:2]
    settled = min(k[3] for k in keys if figure(k) == figure(keys[-1]))
    return keys[-1][:2] if settled <= SETTLED else None


def light_bd(e, floats, unread, second):
    """`_COMBINER_LIGHTPARAM01` on a mesh (`light_bd`): as Let's Go's lit meshes, whose twins hold the same numbers, the first light
    table is read `x` further on and `y` of the second is added, `x`, `y` of the first key `_CombinerAnim0_0`. The second colour is
    kept. Keys that differ over the life, or an emitter that is no mesh, are not read."""
    from . import lg_particles
    keys, combiner = floats.get('_dissolve_keys') or (), combiner_of(floats)
    # (`light_norml`, a reading of the real frames: the first picture is a map of rock facets that bends the normal, and the
    # second table's picture is kept to the outline, between the two `_FresnelAlphaRef` numbers)
    bent = combiner == 'lightparam01_mulvertexcol_norml' and 'light_norml' in lg_particles.ON and floats.get('_fresnel')
    if (not (bent or combiner == 'lightparam01' and 'light_bd' in lg_particles.ON)
            or e.get('draw') != 'mesh' or not keys or held_key(keys) is None):
        return
    held = held_key(keys)
    e['lit'] = [_n(held[0]), _n(held[1])]
    if bent:
        e['normal'], e['linear'], e['rim'] = True, True, [_n(v) for v in floats['_fresnel']]
    e.update(second)
    unread.discard('combiner ' + combiner)


def tone_bd(e, floats, unread, second):
    """`_COMBINER_ZOFFSET_SMOKE_ALPHAMASK` (`smoke_tone`, a reading): the first picture's red times `y` of the first key, held to
    one, mixes the two colours. `x` moves the card in depth, drawn only where no depth test sees it or it is nothing. The third
    number `z` is written by the vertex program and read by no fragment program. Keys that change later in the life and another
    colour word are not read."""
    from . import lg_particles
    keys = floats.get('_dissolve_keys') or ()
    if (combiner_of(floats) != 'zoffset_smoke_alphamask' or 'smoke_tone' not in lg_particles.ON or not keys
            or held_key(keys) is None or float(floats.get('_ColorTextureExpression', 0)) != 2):
        return
    x, y = held_key(keys)
    if x and floats.get('_ZTest') != 0:
        return
    e['tone'] = _n(y)
    e.update(second)
    e['combine'], e['mix'] = 'mix', True
    unread.discard('combiner zoffset_smoke_alphamask')


def mul_bd(e, floats, unread):
    """`_COMBINER_ALPHABLEND_MUL_TEX0`: taken for the first picture times the colour, laid by its alpha, which is what an emitter's
    stand-in draws (a reading by the combiner's name; its shader is not read). One that lays another way, or holds a further
    picture, is held."""
    if combiner_of(floats) == 'alphablend_mul_tex0' and e.get('blend') == 'over' and not e.get('second') and not e.get('third'):
        unread.discard('combiner alphablend_mul_tex0')


def sphere_slots(floats):
    """Which pictures the material's words place by the sphere map."""
    return sorted(int(w[len('_SPHEREMAPENABLED_TEX')]) for w in floats.get('_keywords', ()) if w.startswith('_SPHEREMAPENABLED_TEX') and w.endswith('_ON'))


def sphere_apart(floats):
    """The further picture the sphere map places, None else: it is read at another place than the first, so it is not joined
    into it (`apart_of`). Of two, the first; the other is `apart_second`."""
    from . import lg_particles
    slots = [s for s in sphere_slots(floats) if s in (1, 2)]
    return slots[0] if slots and 'sphere' in lg_particles.ON else None


def apart_second(floats):
    """The third picture, where the sphere map places it and the second both."""
    return 2 if sphere_apart(floats) == 1 and 2 in sphere_slots(floats) and combiner_of(floats) != 'ice01' else None


def apart_slot(floats):
    """The picture the player samples by itself: the ice combiner's second, else the one the sphere map places."""
    return 1 if combiner_of(floats) == 'ice01' else sphere_apart(floats)


def sphere(e, floats, unread):
    """A picture on the sphere map (`sphere`, the slot): the player places it by how the surface mirrors the eye's ray (the formula
    of Let's Go's bubbles, whose twins say the same word; taken as Brilliant Diamond's: a reading). A card is a flat mesh and is
    read by its own face (a reading). Each picture switched on is read so, on its own."""
    from . import lg_particles
    slots = sphere_slots(floats)
    if not slots or any(s > 2 for s in slots) or 'sphere' not in lg_particles.ON:
        return
    e['sphere'] = slots
    unread.difference_update('keyword spheremapenabled_tex%d_on' % s for s in slots)


def ice(e, floats, unread):
    """`_COMBINER_ICE01`: the four figures of Let's Go's program for it (its twins carry it as text): the two
    `_FresnelAlphaRef` numbers the rim steps between, its power and its share (the key's x and y, as `held_key` reads it). A
    card faces the eye: where the rim is nothing at that facing it takes no share (a reading), else it is held, as are keys
    that change later in the life."""
    from . import lg_particles
    keys, edge = floats.get('_dissolve_keys') or [], floats.get('_fresnel')
    held = held_key(keys) if combiner_of(floats) == 'ice01' and 'ice01' in lg_particles.ON and keys and edge else None
    if held is None:
        return
    share = held[1]
    if e.get('draw') != 'mesh':
        if edge[0] == edge[1] or (1 - edge[0]) / (edge[1] - edge[0]) > 0:
            return
        share = 0
    e['ice'] = [_n(edge[0]), _n(edge[1]), _n(held[0]), _n(share)]
    unread.discard('combiner ice01')


def iced(e, both):
    """The ice combiner mixes with the second colour and adds its second picture by that colour's alpha, whatever the word for the
    colour picture says: with them taken away the player mixed with black and added the picture whole (HAIL's striped flakes)."""
    e.update(both)


def picture_second(tables, lit=None):
    """Whether the second table is a picture of its own that no rule reads, so the emitter is held: no 256 wide ramp, and not the
    small 4 x 4 one (`light_third`, a reading: its middle row is what the light adds). With the key `lit` given: it is only ever
    added times the second number, so at 0 it is nothing; else it is laid on the mesh (`light_shine`, a reading)."""
    from . import lg_particles
    if tables[1] is None or tables[1]['image'].width == 256 or lit is not None and (not lit[1] or 'light_shine' in lg_particles.ON):
        return False
    return not ('light_third' in lg_particles.ON and tables[1]['image'].size == (4, 4))


def tables_of(bundles, material, tree):
    """The two light tables of a `lightparam01` material, Texture1's and Texture2's, as {image, wrap, name}; None where a slot is
    unbound (the game reads it white)."""
    envs = dict(tree['m_SavedProperties']['m_TexEnvs'])
    out = []
    for name in ('_Texture1', '_Texture2'):
        env = envs.get(name)
        texture = bundles.ref(material, env['m_Texture']) if env and env['m_Texture']['m_PathID'] else None
        if not texture:
            out.append(None)
            continue
        held = texture.read()
        wrap = {0: 'repeat', 1: 'clamp', 2: 'mirror'}.get(placing(env, held)[2][0], 'clamp')
        out.append({'image': picture_held(held).convert('RGBA'), 'wrap': wrap, 'name': held.m_Name})
    return tuple(out)


def holds(name):
    """Whether what is said of an emitter keeps its move from being made (moves/made.py `lacks`)."""
    return name in HOLDS or name.startswith('distortion ') or name.startswith('keyword ') or name.startswith('combiner ') and name != 'combiner motion'
MODULES = (('SubModule', 'sub-emitter'), ('CollisionModule', 'collision'))
# (the start of a material number's name, the values that ask nothing, what is said of any other)
NUMBERS = (('_CombinerAnim', (0,), 'combiner motion'), ('_UvScroll', (0,), 'picture scroll'))


def numbers_of(tree):
    """A material's numbers: its plain ones, and those of `NUMBERS`' names and the picture's power that the file keeps among its
    colours (their first number)."""
    held = tree['m_SavedProperties']
    out = dict(held['m_Floats'])
    for name, colour in dict(held.get('m_Colors') or ()).items():
        if name in ('_TexRgbPowRef', '_CombinerAnim') or name.startswith('_UvScroll'):
            out[name] = colour['r']
    return out


def trail_lay(e, turned):
    """How a trail's picture lies, by the component that turns its first picture (`turned`: its turn in radians, its scale across and
    down). A quarter turn either way lays the picture's long way along the strip ("across"); which end takes its top row is a
    reading: turned first, then scaled, the picture's start at the head. A scale other than one is the share of the
    picture the strip shows (`scale`: of its u and of its v)."""
    turn, across, down = turned
    if abs(abs(across) - 1.0) > 0.001 or abs(abs(down) - 1.0) > 0.001:
        e['trail']['scale'] = [_n(abs(across)), _n(abs(down))]
    quarters = round(turn / (math.pi / 2)) % 4
    if quarters % 2:
        e['trail']['lay'] = 'across'
        if (quarters == 1) != (down > 0):
            e['trail']['first'] = 'tail'


def trail_said(e, trail, turned=None):
    """A trail drawn behind each particle (`trail`, moves/FORM.md). A ribbon through the particles, a life or a width said as a
    curve and a ratio under one are unread."""
    life, width = trail.get('lifetime') or {}, trail.get('widthOverTrail') or {}
    # (Unity's mode 1: one line through the emitter's live particles; its points have no past places, so no life of their own)
    ribbon = (trail.get('mode', 0) == 1 and trail.get('ribbonCount') == 1 and not trail.get('splitSubEmitterRibbons')
              and not trail.get('attachRibbonsToTransform'))
    if ((trail.get('mode', 0) != 0 and not ribbon) or trail.get('ratio', 1.0) < 1 or life.get('minMaxState', 0) != 0
            or width.get('minMaxState', 0) not in ((0,) if ribbon else (0, 3))):
        e['unread'].add('trail')
        return
    over = trail.get('colorOverTrail') or {}
    if over.get('minMaxState', 0) == 1:
        colour, alpha = _keys(over['maxGradient'])
    else:
        colour, alpha = _one(over.get('maxColor') or {'r': 1.0, 'g': 1.0, 'b': 1.0, 'a': 1.0})
    e['trail'] = {'life': _n(life.get('scalar', 1.0)), 'width': _n(width.get('scalar', 1.0)), 'colour': colour, 'alpha': alpha,
                  'world': bool(trail.get('worldSpace')), 'dies': bool(trail.get('dieWithParticles')),
                  'inherit': bool(trail.get('inheritParticleColor'))}
    if ribbon:
        e['trail']['join'] = 'particles'
    if width.get('minMaxState', 0) == 3 and width.get('scalar'):    # between two constants: one of its own to each particle
        e['trail']['width_random'] = _n(1 - width.get('minScalar', 0.0) / width['scalar'])
    aging = trail.get('colorOverLifetime') or {}
    if aging:
        got = numbers(e, colour_record(aging))
        if got is None:
            e['unread'].add('colour state')
        elif any(v != 1.0 for keys in got[:2] for key in keys for v in key[1:]):
            e['trail']['over_life'] = {'colour': got[0], 'alpha': got[1]}
    if turned:
        trail_lay(e, turned)


# Unity's render alignments that are not the eye's: 2 Local (the emitter's own plane) and 4 Velocity (the flight's); 1, World, is in no
# file of the game's moves. 0 View and 3 Facing face the eye.
ALIGNED = {2: 'own', 4: 'heading'}


def aligned(e, start, renderer):
    """A card whose renderer does not turn it to the eye: its plane (`draw`) and its turn at birth about x and y (`turn3`)."""
    draw = ALIGNED.get(renderer.get('m_RenderAlignment'))
    if not draw or 'draw' in e or renderer.get('m_RenderMode', 0) != 0:
        return
    e['draw'] = draw
    three = start.get('rotation3D')
    e['turn3'] = [list(map(_n, _ends(start[k]))) if three and k in start else [0.0, 0.0]
                  for k in ('startRotationX', 'startRotationY')] + [[0.0, 0.0]]


def renderer_said(e, renderer):
    """How a particle is drawn, by its renderer's record; a billboard is not said."""
    if renderer.get('m_SortingFudge'):      # of one file's parts the lower number is drawn over
        e['order'] = round(renderer['m_SortingFudge'])
    draw = DRAWS.get(renderer.get('m_RenderMode', 0))
    if draw is None:
        e['unread'].add('render mode')
        return
    if draw != 'billboard':
        e['draw'] = draw
    if draw == 'mesh' and renderer.get('m_RenderAlignment') == 0:    # Unity's View: the mesh turns with the camera
        e['stands'] = 'view'
    if draw == 'mesh' and renderer.get('m_RenderAlignment') == 4:    # Unity's Velocity: the mesh's forward lies along its flight
        e['stands'] = 'way'
    pivot = [_n((renderer.get('m_Pivot') or {}).get(a, 0.0)) for a in 'xyz']
    if any(pivot):
        # A card's offset along its z: Unity's looks away from the eye, our card's at it (SPARK's hit, -0.5, hides the foe it
        # strikes). A mesh's z is its own and is not judged.
        if draw != 'mesh' and pivot[2]:
            pivot[2] = -pivot[2]
        e['pivot'] = pivot
    if draw == 'stretched':             # the quad's length in its own sizes, and the frames of flight added to it
        e['stretch'] = [_n(renderer.get('m_LengthScale', 1.0)), _n(renderer.get('m_VelocityScale', 0.0) * RATE)]


def falls(keys):
    """Whether a sheet's cell keys run back: from a later cell to an earlier one."""
    return bool(keys) and keys[0][1] > keys[-1][1]


def _from_the_far_end(e, keys):
    """A quarter-turned sheet counts its cells from the far end only where its curve falls (the reading was made for a falling curve: the
    whole flame first). One that rises, or says none, plays as cut: HAMMER ARM's burst, fat flames first and specks last, ran backwards
    (BUG-5e1a7bce)."""
    if e.get('reversed') and not falls(keys):
        del e['reversed']


def turned_once(e):
    """A part laid on the place in the whole sheet, turned a quarter by its own controller, on a grid `sheet_said` swapped for a
    stretched particle: that turn IS the sheet's (the program takes the cell first, in the grid as said, then turns about the
    sheet's middle), so the grid stays as said and its cells are not counted from the far end again (the turn lands cell k on
    column N-1-k). The card's own quarter stays. Swapped too, a card held a slice across every cell: bundles of thin parallel
    lines (BUG-5e1a7cb0, WHIRLPOOL's hit)."""
    turn = (e.get('places') or [{}])[0].get('turn', [0.0, 0.0])[1]
    if e.get('quarter') and e.get('sheet') and abs(math.sin(turn)) > 0.9:
        e['sheet'] = e['sheet'][::-1]
        e.pop('reversed', None)


def sheet_said(e, sheet, picture):
    _sheet_said(e, sheet, picture)
    _from_the_far_end(e, e.get('frames_at'))


def _sheet_said(e, sheet, picture):
    """The grid of a particle's sheet and how its cells are played. A stretched particle's grid is counted along its length, so its
    two counts are swapped and the quad's picture turned a quarter (a reading); with the picture's size (`picture`) the swap is made
    only where it gives square cells and the said grid does not; a stretched one square neither way is left to `settle`."""
    across, down = sheet['tilesX'], sheet['tilesY']
    if across * down > 1:
        swap = e.get('draw') == 'stretched'
        if picture and swap:                    # any other's grid is as said: Unity cuts the picture by the two counts
            w, h = picture
            said, turned = w * down == h * across, w * across == h * down
            swap = turned and not said
            if not said and not turned:
                e['unread'].add('sheet grid')
        if swap:
            across, down, e['quarter'], e['reversed'] = down, across, True, True     # its cells count from the far end (a reading)
    e['sheet'] = [across, down]
    cells = across * down
    over, first = sheet.get('frameOverTime'), sheet.get('startFrame')
    cell = lambda curve: min(max(int(curve['scalar'] * (cells if curve['scalar'] <= 1 else 1)), 0), cells - 1)
    if cells < 2 or not over:
        return
    mode = sheet.get('timeMode', 0)
    row = sheet.get('animationType', 0) == 1
    if mode == 1:                                           # by the particle's speed: one that never moves holds speed nothing's cell
        if row or e.get('speed') or e.get('push') or e.get('velocity') or e.get('fall'):
            e['unread'].add('sheet time')
            return
        at = _curve(over)[0][1] if over['minMaxState'] in (1, 2) else 0.0
        e['play'], e['first'] = 'held', min(max(int(at * cells), 0), cells - 1)
        return
    if row:     # one row of the sheet, a random one for each particle: the first row for all of them (a reading)
        if mode or over['minMaxState'] not in (1, 2):
            e['unread'].add('sheet time')
            return
        e['frames_at'] = [[at, _n(min(value, 1.0) * (across - 0.5) / cells)] for at, value in _curve(over)]
        return
    if mode == 2:                                           # by a frame rate
        e['fps'] = _n(sheet.get('fps', 30.0))
    if first and first['minMaxState'] == 3 and over['minMaxState'] != 0:
        share = lambda v: _n(v if v <= 1 else v / cells)
        e['first_random'] = sorted(share(first[k]) for k in ('minScalar', 'scalar'))
    if over['minMaxState'] in (1, 2):
        keys = [[at, _n(value)] for at, value in _curve(over)]
        if keys and keys != [[0.0, 0.0], [1.0, 1.0]] and not (len(keys) == 2 and keys[0] == [0.0, 0.0] and keys[1][0] == 1.0 and keys[1][1] > 0.99):
            e['frames_at'] = keys
    if 'first_random' in e or 'fps' in e:
        pass
    elif over['minMaxState'] == 3 or (first or {}).get('minMaxState') == 3 and over['minMaxState'] == 0:
        e['play'] = 'random'
    elif over['minMaxState'] == 0:
        e['play'], e['first'] = 'held', cell(over if over['scalar'] else first or over)
    if sheet.get('cycles', 1) != 1:
        e['unread'].add('sheet cycles')


def noise_said(e, noise):
    """The noise module (the engine's own drifting field, no program in the files): `noise`, with `over` the units a frame the field
    pushes along each axis as keys of (share of life, x, y, z), its cells a unit (`frequency`), how far it moves through itself a
    frame (`scroll`) and, past one layer, `octaves` [layers, strength of each next, fineness of each next]. A field of no strength
    writes nothing. That strength is a speed, and that damping (switched on in nearly every file) changes nothing at the sizes the
    moves are drawn, are readings."""
    if not noise or not noise.get('enabled'):
        return
    own = ('strength', 'strengthY', 'strengthZ') if noise.get('separateAxes') else ('strength',) * 3
    amount = _ends(noise['positionAmount'])[0] if noise.get('positionAmount') else 1.0
    def keys(curve):            # a curve's own keys; one number, or the larger end of two
        return _curve(curve) if curve['minMaxState'] in (1, 2) and curve.get('maxCurve', {}).get('m_Curve') else [(0.0, _ends(curve)[0])]
    axes = [keys(noise[name]) for name in own]
    over = [[at] + [_n(_at([list(k) for k in axis], at)[0] * amount * UNIT / RATE) for axis in axes]
            for at in sorted({k[0] for axis in axes for k in axis})]
    if not any(abs(v) > 1e-4 for key in over for v in key[1:]):
        return
    said = {'over': over, 'frequency': _n(noise.get('frequency', 0.5) / UNIT)}
    scroll = _ends(noise['scrollSpeed'])[0] if noise.get('scrollSpeed') else 0.0
    if scroll:
        said['scroll'] = _n(scroll / RATE)
    if noise.get('octaves', 1) > 1:
        said['octaves'] = [noise['octaves'], _n(noise.get('octaveMultiplier', 0.5)), _n(noise.get('octaveScale', 2.0))]
    e['noise'] = said
    if noise.get('remapEnabled'):
        e['unread'].add('noise remap')


def motion_said(e, velocity):
    """The velocity module: units a frame along and away from the emitter, radians a frame about its axes, and the low end of the
    share of its speed a particle keeps."""
    if not velocity or not velocity.get('enabled'):
        return
    far = lambda name: _ends(velocity[name])[0] if name in velocity else 0.0
    along = [_n(far(a) * UNIT / RATE) for a in 'xyz']
    if any(along):
        e['velocity'] = along
    orbit = [_n(far('orbital' + a) / RATE) for a in 'XYZ']
    if any(orbit):
        e['orbit'] = orbit
    if far('radial'):
        e['radial'] = _n(far('radial') * UNIT / RATE)
    modifier = velocity.get('speedModifier') or {}
    if modifier.get('minMaxState') == 1 and (modifier.get('maxCurve') or {}).get('m_Curve'):    # it changes over the life
        e['speed_over'] = _curve(modifier)
    elif 'speedModifier' in velocity:
        high, short = _ends(velocity['speedModifier'])
        low = _n(high * (1 - short))
        if low != 1.0:
            e['speed_share'] = low
        if high != 1.0:
            e['unread'].add('speed modifier')


# Unity's shape numbers, in the words Let's Go's are told in (FORM.md)
SHAPES = {0: 'sphere', 2: 'hemisphere', 4: 'cone', 8: 'cone', 5: 'block', 15: 'box', 16: 'box', 10: 'circle', 12: 'line', 18: 'rectangle',
          6: 'mesh', 13: 'mesh', 14: 'mesh', 17: 'donut'}


def primitive(e, floats, unread):
    """The particle's own colour in the shader's sum, by the words the shader's property list names: `_ColorPrimitiveChannel`
    Rgb, One, OneMinusRgb, Alpha, OneMinusAlpha and `_ColorPrimitiveExpression` Mul, Plus, Minus (that the particle's colour is the
    one handed in with each point is ours, until a frame of the game agrees). Mul: it stands where the tint stood. Plus, Minus: it
    is added to, or taken from, the finished colour (`plus_colour`), the tint no longer multiplied. Read only where the two colours
    come from the custom data: without it the particle's colour is the colour itself. `own_colours`, set by `colours` and taken
    away here, says so."""
    own, held = e.pop('own_colours', False), e.pop('particle_alpha', None)
    channel, expression = floats.get('_ColorPrimitiveChannel', 0), floats.get('_ColorPrimitiveExpression', 0)
    if not channel and not expression:
        return
    if channel not in (0, 1, 2, 3, 4) or expression not in (0, 1, 2) or not own:
        unread.add('primitive colour')
        return
    alphas = held if held is not None else (e.get('tint_alpha'), e.get('tint_alpha_low'))
    tint, low = e.pop('tint', None), e.pop('tint_low', None)
    white = [[0.0, 1.0, 1.0, 1.0]]

    def said(colour, alpha):
        if channel == 0:
            return colour or white
        if channel == 1:
            return white
        if channel == 2:
            return [[k[0]] + [_n(1.0 - v) for v in k[1:]] for k in colour or white]
        rows = alpha or [[0.0, 1.0]]
        return [[t] + [v if channel == 3 else _n(1.0 - v)] * 3 for t, v in rows]

    both = [said(tint, alphas[0])]
    if low and channel in (0, 2) or alphas[1] and channel in (3, 4):
        both.append(said(low or tint, alphas[1] or alphas[0]))
    flat = lambda value: all(v == value for keys in both for k in keys for v in k[1:])
    if not expression:
        if not flat(1.0):
            e['tint'] = both[0]
            if len(both) > 1:
                e['tint_low'] = both[1]
    elif expression == 1 and flat(1.0) and (e.get('combine') in ('mix', 'colour')
                                            or e.get('combine') == 'picture' and e.get('bright', 1.0) >= 1.0):
        # one more on each colour, before the colour's gain
        for key in ('colour', 'colour_low', 'colour_2', 'colour_2_low'):
            if key in e:
                e[key] = [[k[0]] + [_n(v + 1.0) for v in k[1:]] for k in e[key]]
        if e['combine'] == 'picture':   # white or more everywhere: the picture's colour shows nowhere
            e['combine'] = 'colour'
    elif not flat(0.0):
        sign = 1.0 if expression == 1 else -1.0
        for key, keys in zip(('plus_colour', 'plus_colour_low'), both):
            e[key] = [[k[0]] + [_n(sign * v) for v in k[1:]] for k in keys]


def primitive_alpha(e, floats, unread):
    """The particle's own alpha in the shader's sum, by the words the shader's property list names: `_AlphaPrimitiveChannel`
    Alpha, R, One, OneMinusAlpha, OneMinusR and `_AlphaPrimitiveExpression` Mul, Plus, Minus. Mul: it stands where the tint's alpha
    stood. Plus, Minus: it is added to, or taken from, the finished alpha (`plus_alpha`). Read where the two colours come from the
    custom data, so that the particle's own alpha is the tint's."""
    channel, expression = floats.get('_AlphaPrimitiveChannel', 0), floats.get('_AlphaPrimitiveExpression', 0)
    if not channel and not expression:
        return
    from . import lg_particles
    known = 'primitive_alpha' in lg_particles.ON and channel in (0, 1, 2, 3, 4) and expression in (0, 1, 2)
    if not known or not e.get('own_colours'):
        unread.add('primitive alpha')
        return
    tint, low = e.get('tint'), e.get('tint_low')
    alphas = e.pop('tint_alpha', None), e.pop('tint_alpha_low', None)
    if floats.get('_ColorPrimitiveChannel', 0) in (3, 4):
        e['particle_alpha'] = alphas        # the colour's word reads it as it was

    def said(colour, alpha):
        if channel == 2:
            return [[0.0, 1.0]]
        if channel in (1, 4):
            rows = [[k[0], k[1]] for k in colour or [[0.0, 1.0]]]
        else:
            rows = alpha or [[0.0, 1.0]]
        return [[t, _n(1.0 - v)] for t, v in rows] if channel >= 3 else rows

    both = [said(tint, alphas[0])]
    if low and channel in (1, 4) or alphas[1] and channel in (0, 3):
        both.append(said(low or tint, alphas[1] or alphas[0]))
    flat = lambda value: all(k[1] == value for keys in both for k in keys)
    if not expression:
        names, sign = ('tint_alpha', 'tint_alpha_low'), 1.0
        if flat(1.0):
            return
    elif expression == 1 and flat(1.0):
        e['solid'] = True               # one more on the finished alpha: never under one
        e['one_alpha'] = True           # (nor under an alpha test)
        return
    elif flat(0.0):
        return
    else:
        names, sign = ('plus_alpha', 'plus_alpha_low'), 1.0 if expression == 1 else -1.0
    for key, keys in zip(names, both):
        e[key] = [[k[0], _n(sign * k[1])] for k in keys]


def words(e, floats, unread):
    """The colour word and the alpha word as the game's material names them (`floats`), onto `e`: both games' emitters go through this one."""
    primitive_alpha(e, floats, unread)
    # what the shader makes of the picture and the two colours: 2 is the first where it is light and the second where dark
    expression = floats.get('_ColorTextureExpression')
    if expression is not None:
        if expression in COMBINES:
            e['combine'] = COMBINES[expression]
        else:
            unread.add('combine')
    if expression == 2 and 'colour_2' in e:
        e['mix'] = True
    elif expression in (0, 1):                          # the second colour is not used
        for k in ('colour_2', 'colour_2_low'):
            e.pop(k, None)
    # `_AlphaExpression`: ComboAMulA0 is what is drawn; ComboAMulA0MulA1 multiplies by the second colour's alpha too; three more are not
    said = int(floats.get('_AlphaExpression', 0))
    if said == 1:
        e['alpha_gain'] = True
    elif said == 2:                     # ComboAMinusOneMinusA0MulTwo: read as the shader's other expressions, Mul before Minus
        e['alpha_cut'] = True
    elif said in (3, 4):                # ComboAMinusA0MulA1, ClampComboAMinusA0MulFourMulA1: the pictures' alpha less the first
        e['alpha_erode'] = 4 if said == 4 else 1        # colour's (four times over in 4), times the second's (the game's keys: A0 grows)
    elif said:
        unread.add('alpha expression')
    if expression in (0, 1) and said not in (1, 3, 4):
        for k in ('alpha_2', 'alpha_2_low'):
            e.pop(k, None)


WEAR = [[0.0, 0.0], [1.0, 0.75]]      # ours, set by the real game's frames: the flame is torn thin as it ends


def worn(e, keys):
    """The stand-in for a dissolve (the shader's formula is compiled, not read): the picture wears away over the life, in the
    player's `alpha_erode`; the fade the first colour had then multiplies what is left. It wears by as much as the second of the
    material's keys has fallen from its first, and by `WEAR` where that one does not fall. `keys`: (first, second, _, share of the
    life) as `_CombinerAnim0_0..7` hold them, the last one repeated to the end. False, and `e` as it was, where there are none."""
    if not keys:
        return False
    at = sorted({key[3]: key[1] for key in keys}.items())
    falls = at[0][1] > 0 and min(y for _, y in at) < at[0][1]
    for k in ('alpha', 'alpha_low'):
        if k in e:
            e[k.replace('alpha', 'alpha_2')] = e.pop(k)
    e['alpha'] = [[_n(t), _n(min(1.0, max(0.0, 1.0 - y / at[0][1])))] for t, y in at] if falls else [list(k) for k in WEAR]
    e['alpha_erode'] = 1
    return True


def dissolved(e, combiner, keys, both):
    """`dissolve_tex01_col_multi` drawn by the game's own sum (`dissolve`; read from the shader's compiled variants): the two colours
    and both their alphas as the file holds them (the second's alpha of 10 stays 10) and the keys (j, k, m) by the share of the life.
    The particle's own colour is no part of the sum, only its alpha. False, and `e` as it was, where it does not say all that."""
    from . import lg_particles
    if combiner != 'dissolve_tex01_col_multi' or 'dissolve' not in lg_particles.ON or not keys or 'colour_2' not in both or 'alpha_2' not in both:
        return False
    for k in ('mix', 'alpha_gain', 'alpha_cut', 'alpha_erode', 'tint', 'tint_low'):
        e.pop(k, None)
    e.update(both)
    e['combine'] = 'dissolve'
    e['dissolve'] = [[_n(t), _n(j), _n(k), _n(m)] for t, (j, k, m) in sorted({key[3]: key[:3] for key in keys}.items())]
    return True


UNBOUND = 'unbound-white'                               # the picture an empty texture slot reads


def white():
    from PIL import Image
    return Image.new('RGBA', (4, 4), (255, 255, 255, 255))


def dissolve_pictures(bundles, material, tree, controller, images):
    """(the second picture, the third, each picture's place, each one's wraps) of a dissolving part: `_Texture1` and `_Texture2` as
    they are stored (the program reads the second's three colours and the third's red), each laid as its own words say, with the
    place its controller's slot gives it. All three are read at the sheet's places (a reading). A slot the material leaves empty
    reads the shader's own default, white (`FxSystem/Particle`: `_Texture0` to `_Texture2`). None where it has no controller.
    On a sheet of cells each picture keeps the material's own scale: the whole part is laid on the place in the whole sheet
    (`places_on_sheet`)."""
    envs = dict(tree['m_SavedProperties']['m_TexEnvs'])
    bound = lambda k: (envs.get('_Texture%d' % k) or {}).get('m_Texture', {}).get('m_PathID')
    if controller is None:
        return None
    names, wraps = [], []
    for k in (0, 1, 2):
        if not bound(k):
            wraps.append([WRAP_WORDS[0]] * 2)
            if k:
                images.setdefault(UNBOUND, white())
                names.append([UNBOUND, 0, 0, False])
            continue
        env = envs['_Texture%d' % k]
        held = bundles.ref(material, env['m_Texture']).read()
        scale, offset, wrap = placing(env, held)
        wraps.append([WRAP_WORDS[w] for w in wrap])
        if k:
            name, image = held.m_Name + '-read', picture_held(held)
            if scale != (1, 1) or offset != (0, 0):
                image = placed(image, scale, offset, wrap)
                name += '-st%g,%g,%g,%g,%d%d' % (*scale, *offset, *wrap)
            images.setdefault(name, image)
            names.append([name, 0, 0, getattr(held, 'm_ColorSpace', 1) == 0])
    return names[0], names[1], places_of(controller), wraps


def damps(module):
    """The share of its speed a particle keeps each frame under a limit of nothing (Unity's limit velocity over lifetime: the file's
    `dampen` of the speed over the limit is taken off a step, the whole speed here, what is laid on over its life with it); None
    where the limit is something, is by axis, changes, or is a drag."""
    most, drag = module.get('magnitude') or {}, module.get('drag') or {}
    if (not module.get('enabled') or module.get('separateAxis') or most.get('minMaxState', 0) != 0 or most.get('scalar', 1.0) != 0
            or drag.get('scalar', 0) != 0 or not module.get('dampen')):
        return None
    return _n(max(1.0 - module['dampen'], 0.001))


def emitter(name, t, material=None, renderer=None, picture=None, turned=None):
    """One emitter's record of a system `t`, its `material`'s numbers, its `renderer`'s record, its picture's size and what turns its first
    picture (`turned`, `trail_lay`)."""
    start, out = t['InitialModule'], t['EmissionModule']
    life, life_random = _ends(start['startLifetime'])
    if math.isinf(life):                # it never dies: its normalised age stays at the start, as with a life far past any move
        life, life_random = FOREVER, 0.0
    unread = set()

    born_by = {}

    def sized(curve):
        if curve['minMaxState'] == 2:                   # two curves: each particle's own between them, by when it is born
            both = [curve.get(k, {}).get('m_Curve') or [] for k in ('maxCurve', 'minCurve')]
            tops = [max((k['value'] for k in keys), default=0.0) for keys in both]
            top = max(tops)
            if all(both) and top > 0:
                high = 0 if (tops[0], sum(k['value'] for k in both[0])) >= (tops[1], sum(k['value'] for k in both[1])) else 1
                for name, keys in (('keys', both[high]), ('low', both[1 - high])):
                    born_by.setdefault(name, [(at, _n(v / top)) for at, v in _curve({'scalar': 1.0, 'maxCurve': {'m_Curve': keys}})])
                return curve['scalar'] * top, 0.0
        if curve['minMaxState'] not in (1, 2):
            return _ends(curve)
        keys = curve.get('maxCurve', {}).get('m_Curve') or []
        top = max((k['value'] for k in keys), default=0.0)
        if curve['minMaxState'] == 1 and top > 0:       # one curve: its size by when in the emitter's run a particle is born
            born_by.setdefault('keys', [(at, _n(v / top)) for at, v in _curve(dict(curve, scalar=1.0))])
            return curve['scalar'] * top, 0.0
        unread.add('start size curve')              # a size that changes as the emitter runs: its largest
        keys = curve.get('maxCurve', {}).get('m_Curve') or []
        return curve['scalar'] * max((k['value'] for k in keys), default=1.0), 0.0

    size = sized(start['startSize'])
    sizes = [size] + [sized(start[k]) if start.get('size3D') else size for k in ('startSizeY', 'startSizeZ')]
    # Unity multiplies a particle's size by the size-by-speed number too, at every speed where it is one number or two
    # (BUG-5e1a7c4e: a hundred times on GIGA IMPACT's clouds, a hundredth on SOLAR BEAM's mesh).
    faster, by_speed = t.get('SizeBySpeedModule') or {}, None
    if faster.get('enabled'):
        apart = faster.get('separateAxes')
        axes = [faster['curve']] + [(apart and faster.get(k)) or faster['curve'] for k in ('y', 'z')]
        if any(c['minMaxState'] in (1, 2) for c in axes):     # a curve by the particle's speed: the player has none yet
            unread.add('size by speed')
            speeds = faster.get('range') or {}
            by_speed = {'range': [_n(speeds.get(k, d) * UNIT / RATE) for k, d in (('x', 0.0), ('y', 1.0))],
                        'keys': [[at, v] for at, v in _curve(axes[0])]}
        else:
            sizes = [(size * by, _n(1 - (1 - short) * (1 - less))) for (size, short), (by, less) in zip(sizes, map(_ends, axes))]
    e = {'name': name, 'delay': round(_ends(t['startDelay'])[0] * RATE), 'duration': round(t['lengthInSec'] * RATE),
         'life': round(life * RATE), 'life_random': life_random,
         'size': [_n(s * UNIT) for s, _ in sizes], 'size_random': [r for _, r in sizes],
         'speed': _n(_ends(start['startSpeed'])[0] * UNIT / RATE), 'follows': t['moveWithTransform'] == 0, 'unread': unread}
    # A part left in the world takes this share of its system's own speed at birth (BUG-5e1a7c56: FLAME WHEEL's clumps).
    inherit = t.get('InheritVelocityModule') or {}
    if inherit.get('enabled') and t['moveWithTransform'] == 1 and _ends(inherit['m_Curve'])[0]:
        e['carry'] = _n(_ends(inherit['m_Curve'])[0])
    if born_by:
        e['size_birth'] = born_by['keys']
    if 'low' in born_by:
        e['size_birth_low'] = born_by['low']
    if by_speed:
        e['size_by_speed'] = by_speed
    damp = damps(t.get('ClampVelocityModule') or {})
    if damp:
        e['drag'], e['damps_all'] = damp, True
    # (Unity's simulation space: 0 local, born particles go with their system; 1 world, they stay where born; 2 a transform of its own)
    if t['moveWithTransform'] == 2:
        unread.add('simulation space')
    bursts = out.get('m_Bursts') or [] if out.get('enabled') else []
    if bursts:
        first = bursts[0]
        e['count'] = _n(first['countCurve']['scalar'])
        e['every'] = _n(first['repeatInterval'] * RATE) if first['cycleCount'] != 1 else 0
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
        if t.get('prewarm'):            # it starts as if it had already played a loop
            e['prewarm'] = True
    if start.get('maxNumParticles'):    # the system's own limit of particles alive
        e['most'] = int(start['maxNumParticles'])
    force = t.get('ForceModule') or {}
    pull = [_ends(force[a])[0] if force.get('enabled') else 0.0 for a in 'xyz']
    fall = [round(f * UNIT / RATE / RATE, 2) + 0.0 for f in pull]
    fall[1] = round(fall[1] - start['gravityModifier']['scalar'] * FALL, 2) + 0.0
    if any(fall):
        e['fall'] = fall
    if material:
        e['blend'] = 'add' if material.get('_DestColor') == 1.0 else 'over'
        if material.get('_ZTest') == 0:          # Unity's depth test switched off: laid over whatever stands before it
            e['through'] = True
        # Unity's cull word 1 cuts the faces toward the eye: a mesh shows its inside alone.
        if material.get('_Cull') == 1 and (renderer or {}).get('m_RenderMode') == 4:
            e['inside'] = True
        if material.get('_Cull') == 2 and (renderer or {}).get('m_RenderMode') == 4:
            e['near'] = True      # the faces turned from the eye are cut
        pair = (int(material.get('_SrcColor', 5)), int(material.get('_DestColor', 10)), int(material.get('_BlendOpColor', 0)))
        if pair in BLENDS:
            e['blend'], also = BLENDS[pair]
            if also:
                e[also] = True
            # (an alpha test cuts a card that takes its place or adds whole, as Unity's does: without it each showed its square)
            if pair[0] == 1 and material.get('_AlphaTest') == 7 and material.get('_AlphaRef', 0) > 0:
                e['alpha_ref'] = _n(material['_AlphaRef'])
                # (one and zero: the colour as it is, not times its alpha; BUG-5e1a7c4e)
                if pair == (1, 0, 0):
                    e['whole'] = True
        elif pair == (5, 0, 0) and material.get('_AlphaTest') == 7 and material.get('_AlphaRef', 0) > 0:
            # Nothing of what is behind, behind an alpha test (Unity's 7: kept at or above the reference): the kept texels take
            # its place, the colour times the alpha, and write depth as solid things do.
            e['blend'], e['solid'], e['alpha_ref'] = 'over', True, _n(material['_AlphaRef'])
        elif pair == (5, 0, 0) and material.get('_AlphaTest') == 0:
            # Nothing of what is behind and no test (DRAGON ASCENT's sky): the colour times its alpha takes its place.
            e['blend'], e['cover'] = 'over', True
        else:
            unread.add('blend pair')
        unread |= unknown_keywords(material.get('_keywords', ()))
        if material.get('_TexRgbPowRef', 1) not in (0, 1):
            e['picture_power'] = _n(material['_TexRgbPowRef'])
        if material.get('_SoftParticlesEnabled', 0):      # thinned where the scene is this close behind, in cells (Unity's metres)
            e['soft'] = _n(material.get('_SoftParticlesFarFadeDistance', 0.0))
        for start_of, asks_nothing, said in NUMBERS:
            if any(k.startswith(start_of) and v not in asks_nothing for k, v in material.items()):
                unread.add(said)
        # A fade by how squarely the surface faces the eye, between `_FresnelAlphaRef`'s two numbers (that it is type 1's, and runs
        # as the game's `view_fade` does, is a reading from the names). Any other type is not read.
        kind = material.get('_FresnelAlphaType', 0)
        if kind == 1 and material.get('_fresnel'):
            e['view_fade'] = [_n(v) for v in material['_fresnel']]
        elif kind:
            unread.add('fresnel')
        if material.get('_ColorScale', 1.0) != 1.0:
            e['bright'] = _n(material['_ColorScale'])
    if (material or {}).get('_Distortion') == 1:        # it bends what is behind it: its picture is no colour of its own
        e['distorts'] = True
        e['bend'] = [_n(material.get('_DistortionStrengthX', 0.0)), _n(material.get('_DistortionStrengthY', 0.0))]
    turn = _ends(start['startRotation'])
    if turn[0]:
        e['rotation'], e['rotation_random'] = _n(turn[0]), turn[1]
    spin = t.get('RotationModule') or {}
    if spin.get('enabled'):
        turns, by_chance = _over_life(spin['curve'])
        curved = _turn_keys(spin['curve'])
        if curved == 'nothing':
            turns, by_chance = 0.0, 0.0
        elif curved and (abs(turns) >= 0.001 or by_chance >= 0.001):
            e['spin_keys'] = curved[0]
            if curved[1]:
                e['spin_keys_low'] = curved[1]
        if abs(turns) >= 0.001 or by_chance >= 0.001:
            e['spin'] = turns
            if by_chance:
                e['spin_random'] = by_chance
    if start.get('randomizeRotationDirection'):         # that share of them turns the other way
        e['spin_flip'] = _n(start['randomizeRotationDirection'])
    if spin.get('enabled') and spin.get('separateAxes'):    # about its own x and y too (a mesh's: a band rolling about its axle)
        curved = [_turn_keys(spin.get(k)) for k in ('x', 'y')]
        across = [[0.0, 0.0] if keys == 'nothing' else _over_life(spin.get(k)) for k, keys in zip(('x', 'y'), curved)]
        if any(abs(v) >= 0.001 for pair in across for v in pair):
            e['spin_across'] = across
            keys = [k if isinstance(k, tuple) else None for k in curved]
            if any(keys):
                e['spin_across_keys'] = [k[0] if k else [] for k in keys]
                if any(k and k[1] for k in keys):
                    e['spin_across_keys_low'] = [(k and k[1]) or [] for k in keys]
    size_over = t.get('SizeModule') or {}
    if size_over.get('enabled'):
        keys = _curve(size_over['curve'])
        if keys and size_over.get('separateAxes'):      # each axis by its own curve
            axes = [[[at, v] for at, v in (_curve(size_over[k]) if k in size_over else keys)] or [[0.0, 1.0]] for k in ('curve', 'y', 'z')]
            e['grow'] = [[at] + [_n(_at(axis, at)[0]) for axis in axes] for at in sorted({k[0] for axis in axes for k in axis})]
        elif keys:
            e['grow'] = [[at, v, v, v] for at, v in keys]
    stripe = None
    if '_STRIPEENABLED_ON' in (material or {}).get('_keywords', ()):
        stripe = material.get('_stripe')
        if not stripe:                      # the switch is on and the file holds no pair: none is made up
            unread.add('keyword stripeenabled_on')
    colours(e, t, stripe)
    second = {k: e[k] for k in ('colour_2', 'colour_2_low') if k in e}       # as the file holds it: a dissolve keeps it
    both = {k: e[k] for k in ('colour_2', 'colour_2_low', 'alpha_2', 'alpha_2_low') if k in e}      # the ice combiner uses them
    words(e, material or {}, unread)
    primitive(e, material or {}, unread)
    # A combiner is not drawn: its stand-in is the first picture whole times the first colour. A dissolve with keys also wears away.
    combiner = combiner_of(material or {})
    if combiner:
        e['combiner'] = combiner
        if dissolved(e, combiner, (material or {}).get('_dissolve_keys') or (), both):
            unread.discard('combiner ' + combiner)
        elif combiner.startswith('dissolve'):
            e['combine'] = 'picture'
            e.pop('mix', None)
            for k in ('colour_2', 'colour_2_low', 'alpha_2', 'alpha_2_low', 'alpha_gain', 'alpha_cut', 'alpha_erode'):    # the first alpha alone
                e.pop(k, None)
            if worn(e, (material or {}).get('_dissolve_keys') or ()):
                unread.discard('combiner ' + combiner)
                if float((material or {}).get('_ColorTextureExpression', 0)) == 2:    # the only mode that draws the second
                    e.update(second)
                if 'colour_2' in e:
                    e['combine'], e['mix'] = 'mix', True
    renderer_said(e, renderer or {})
    light_bd(e, material or {}, unread, second)
    mul_bd(e, material or {}, unread)
    tone_bd(e, material or {}, unread, second)
    sphere(e, material or {}, unread)
    ice(e, material or {}, unread)
    if 'ice' in e:
        iced(e, both)
    if start.get('rotation3D') and e.get('draw') == 'mesh':      # Unity's own three, in its order (z, x, y): the player mirrors them
        three = [list(map(_n, _ends(start[k]))) if k in start else [0.0, 0.0] for k in ('startRotationX', 'startRotationY', 'startRotation')]
        if any(axis[0] for axis in three):      # (about z alone too: without it the mesh is turned about the upright)
            e['turn3'] = three
    # (a card turned over about x at birth: its pivot's up is down; its picture is not turned over)
    if start.get('rotation3D') and 'draw' not in e and 'pivot' in e and 'startRotationX' in start:
        turn, short = _ends(start['startRotationX'])
        if abs(abs(turn) - math.pi) < 0.02 and not short:
            e['pivot'] = [e['pivot'][0], -e['pivot'][1], e['pivot'][2]]
    aligned(e, start, renderer or {})
    motion_said(e, t.get('VelocityModule'))
    noise_said(e, t.get('NoiseModule'))
    sheet = t.get('UVModule') or {}
    if sheet.get('enabled'):
        sheet_said(e, sheet, picture)
    if (t.get('TrailModule') or {}).get('enabled'):
        trail_said(e, t['TrailModule'], turned)
    for module, said in MODULES:
        if (t.get(module) or {}).get('enabled'):
            unread.add(said)
    shape = t.get('ShapeModule') or {}
    if shape.get('enabled'):
        e['shape'] = SHAPES.get(shape.get('type', 0), 'point')
        arc = shape.get('arc', {}).get('value', 360.0)
        # A circle of thickness 1 bears from all of it, not its rim alone (a rain's drops and splashes over the whole floor).
        if e['shape'] == 'circle' and shape.get('radiusThickness', 0.0) >= 1:
            e['shape'] = 'disc'
        if 0 < arc < 360:
            e['arc'] = _n(arc * 3.14159265 / 180)
        # Unity's arc mode 3, BurstSpread: a burst's particles stand evenly round (BUG-5e1a7c35, EARTH POWER's ring of slabs)
        if shape.get('arc', {}).get('mode') == 3 and e['shape'] in ('circle', 'disc') and bursts:
            sizes = {b['countCurve']['scalar'] for b in bursts}
            if len(sizes) == 1 and min(sizes) > 1:
                e['parts'] = int(min(sizes))
            elif max(sizes) > 1:
                unread.add('arc spread')
        r = shape['radius']['value'] * UNIT
        e['radius'] = [_n(r * shape['m_Scale'][a]) for a in 'xyz']
        if shape.get('type') in (5, 15, 16):    # a box: the unit cube by the scale, its radius no part of it
            e['radius'] = [_n(0.5 * UNIT * abs(shape['m_Scale'][a])) for a in 'xyz']
        # Unity multiplies the random position by the shape's Scale, per axis, and lays it in the shape's own space (RAPID
        # SPIN's `up_wind` is 5 under 0.01: 5 cm, not 5 m).
        scatter = [_n(shape.get('randomPositionAmount', 0.0) * UNIT * abs(shape['m_Scale'][a])) for a in 'xyz']
        if any(scatter):
            e['scatter'] = scatter
        at = shape.get('m_Position') or {}
        place = [round(at.get(a, 0.0) * UNIT * m, 4) + 0.0 for a, m in zip('xyz', (-1, 1, 1))]     # x mirrored, as every place is
        if any(abs(v) > 0.05 for v in place):
            e['path'] = [[0] + place]
        thick = shape.get('radiusThickness', 0.0)
        # A sphere's and a hemisphere's thickness: 0 the surface, 1 the whole inside, between a shell; a circle's between is a disc
        # with a hole in it.
        if e['shape'] == 'sphere' and thick >= 1:
            e['shape'] = 'ball'
        elif e['shape'] == 'sphere' and thick > 0:
            e['hollow'] = _n(1 - thick)
        elif e['shape'] == 'hemisphere' and thick > 0:
            e['hollow'] = max(_n(1 - thick), 0.001)              # (0 is the surface: a whole inside is nearly nothing hollow)
        elif e['shape'] == 'circle' and thick > 0:
            e['shape'], e['hollow'] = 'disc', _n(1 - thick)
        for key, field in (('way_out', 'sphericalDirectionAmount'), ('way_random', 'randomDirectionAmount')):
            if shape.get(field, 0.0):
                e[key] = _n(shape[field])
        # A rectangle's size is its scale, its z nothing. An edge's particles go along the shape's y, a box's along its z.
        if shape.get('type') == 18:
            e['shape'], e['radius'] = 'block', [_n(0.5 * UNIT * abs(shape['m_Scale'][a])) for a in 'xy'] + [0.0]
        elif e['shape'] in ('line', 'box', 'block'):
            e['shape'] = 'line_y' if e['shape'] == 'line' else 'block_z'
        if shape.get('type') == 18 or e['shape'] in ('line_y', 'block_z'):
            turn = shape.get('m_Rotation') or {}
            tilt = [_n(turn.get(a, 0.0) * 3.14159265 / 180) for a in 'xyz']
            if any(tilt):
                e['tilt'] = tilt
        # A sphere sized unevenly is turned as its shape is (BUG-5e1a7c55, PERISH SONG's notes: long ahead of the user, not
        # up through him); one alike in every way is the same however it is turned.
        if e['shape'] in ('sphere', 'ball') and max(e['radius']) - min(e['radius']) > 0.05:
            turned_as_shape(e, shape)
        # Unity's sphere (a READING): its arc runs about the shape's own z from +x toward +y, ahead of the shape's turn
        # (`birth_about_z`); a half keeps y over 0, which PERISH SONG's quarter turn lays ahead (BUG-5e1a7c55).
        if e['shape'] in ('sphere', 'ball') and 'arc' in e:
            e['arc_z'] = True
        if e['shape'] == 'donut':
            e['tube'] = _n(shape.get('donutRadius', 0.2) * UNIT)
        if e['shape'] == 'cone':
            e['angle'] = _n(shape.get('angle', 25.0) * 3.14159265 / 180)
            e['hollow'] = _n(1 - shape.get('radiusThickness', 1.0))
            if shape.get('type') == 8:                  # born all along it, not only at its mouth
                e['length'] = _n(shape.get('length', 5.0) * UNIT * abs(shape.get('m_Scale', {}).get('z', 1.0)))
            turn = shape.get('m_Rotation') or {}
            tilt = [_n(turn.get(a, 0.0) * 3.14159265 / 180) for a in 'xyz']
            if any(tilt):
                e['tilt'] = tilt
    if unread:
        e['unread'] = sorted(unread)
    else:
        del e['unread']
    return e


def main_env(material):
    """A material's main picture as it is bound (the game's particle shader's first): the pointer, scale and offset; or None."""
    envs = dict(material['m_SavedProperties']['m_TexEnvs'])
    for name in ('_Texture0', '_MainTex'):
        if name in envs and envs[name]['m_Texture']['m_PathID']:
            return envs[name]
    return None


def colour_env(material, name_of, part, log=print):
    """The picture a field effect's part is coloured with: its bound one, or, where that is a flow map (`_n`: how the other pictures
    move, no colour), the first of its material that is not one; None, with one line, where it has a flow map alone."""
    envs = [e for _, e in material['m_SavedProperties']['m_TexEnvs'] if e['m_Texture']['m_PathID']]
    bound = main_env(material)
    for env in ([bound] if bound else []) + envs:
        if not name_of(env).endswith('_n'):
            return env
    if envs:
        log('world: the fall part %s has a flow map alone: left out' % part)
    return None


def shaped(material, name_of):
    """Whether a material binds a flow map (`_n`) or a mask (`mask` in its name): its pictures then only shape each other."""
    names = [name_of(e) for _, e in material['m_SavedProperties']['m_TexEnvs'] if e['m_Texture']['m_PathID']]
    return any(n.endswith('_n') or 'mask' in n for n in names)


def main_texture(material):
    """The pointer of a material's main picture, or None."""
    env = main_env(material)
    return env and env['m_Texture']


def wrapped(u, mode):
    """A texture coordinate as Unity's wrap `mode` takes it: 0 repeat, 1 clamp, 2 mirror, 3 mirrored once and then clamped."""
    if mode == 0:
        return u % 1.0
    if mode == 2:
        u %= 2.0
        return 2.0 - u if u > 1.0 else u
    return min(1.0, max(0.0, abs(u) if mode == 3 else u))


def placed(image, scale, offset, wrap):
    """`image` as a card from 0 to 1 samples it: at uv * `scale` + `offset` (up from the bottom, as Unity's are), wrapped by
    `wrap` (across, down). A quarter of a round glow, twice over and mirrored, is the whole glow. The same picture where the
    material places it as it is."""
    from PIL import Image
    if tuple(scale) == (1, 1) and tuple(offset) == (0, 0):
        return image
    w, h = image.size
    # (a flipbook's frame is cut from this first and the scale applied after, Unity's order, so its grid is cut from the placed picture)
    width, height = (min(max(n, 2048), n * max(1, round(abs(by)))) for n, by in zip((w, h), scale))
    across = [min(w - 1, int(wrapped((x + 0.5) / width * scale[0] + offset[0], wrap[0]) * w)) for x in range(width)]
    down = [min(h - 1, int((1.0 - wrapped((1.0 - (y + 0.5) / height) * scale[1] + offset[1], wrap[1])) * h)) for y in range(height)]
    columns = Image.new(image.mode, (width, h))
    for x, at in enumerate(across):
        columns.paste(image.crop((at, 0, at + 1, h)), (x, 0))
    out = Image.new(image.mode, (width, height))
    for y, at in enumerate(down):
        out.paste(columns.crop((0, at, width, at + 1)), (0, y))
    return out


def placing(env, held):
    """((across, down) scale, offset, wrap) of a bound picture; `held` is its texture."""
    settings = getattr(held, 'm_TextureSettings', None)
    return ((env['m_Scale']['x'], env['m_Scale']['y']),
            (env.get('m_Offset', {}).get('x', 0.0), env.get('m_Offset', {}).get('y', 0.0)),
            (getattr(settings, 'm_WrapU', 0), getattr(settings, 'm_WrapV', 0)))


# `_ColorTexture<k>Channel`: Rgb, One, OneMinusRgb, Alpha, OneMinusAlpha; `_AlphaTexture<k>Channel`: Alpha, R, One, OneMinusAlpha,
# OneMinusR (the shader's names, by their numbers): what each is followed by in the made picture's name
COLOUR_CHANNELS = ('', '-w', '-n', '-a', '-na')
ALPHA_CHANNELS = ('', '-r', '-o', '-i', '-ir')


def picture_held(held):
    """A Unity texture as a picture. RGBA64 is read here (each channel's high byte, rows from the bottom as Unity keeps them):
    the library asks Pillow for a mode it does not have."""
    from PIL import Image
    if getattr(held, 'm_TextureFormat', None) != 74:
        return held.image
    w, h = held.m_Width, held.m_Height
    data = bytes(held.get_image_data())[1:w * h * 8:2]
    return Image.frombytes('RGBA', (w, h), data).transpose(Image.Transpose.FLIP_TOP_BOTTOM)


def picture_of(image, floats, k=0):
    """(what the name is followed by, the picture as the material samples it) for its picture `k`: its colour and its alpha each by
    its own channel; the first is white where the colour does not come from it (`_ColorTextureExpression` 0)."""
    from PIL import Image, ImageChops
    colour, alpha = int(floats.get('_ColorTexture%dChannel' % k, 0)), int(floats.get('_AlphaTexture%dChannel' % k, 0))
    if k == 0 and floats.get('_ColorTextureExpression') == 0:
        colour = 1
    if not colour and not alpha:
        return '', image
    r, g, b, a = image.convert('RGBA').split()
    full = Image.new('L', image.size, 255)
    rgb = [(r, g, b), (full,) * 3, tuple(map(ImageChops.invert, (r, g, b))), (a,) * 3, (ImageChops.invert(a),) * 3][colour]
    own = [a, r, full, ImageChops.invert(a), ImageChops.invert(r)][alpha]
    return ALPHA_CHANNELS[alpha] + COLOUR_CHANNELS[colour], Image.merge('RGBA', (*rgb, own))


def multiplied(floats, apart=None):
    """The further pictures the material's mode counts (`_MultiTextureMode`: Tex1 0 and 1, one picture; Tex2 2 to 5, two; Tex3 6 to
    13, three). One bound past the count is left over from the effect tool and is not drawn. None where a combiner keyword is in
    force: its pictures are not layers. Without `apart` (one or several), which is read at a place of its own."""
    if combiner_of(floats):
        return []
    mode = int(floats.get('_MultiTextureMode', 0))
    return ['_Texture%d' % k for k in range(1, 1 if mode < 2 else 2 if mode < 6 else 3)
            if k not in (apart if isinstance(apart, tuple) else (apart,))]


def combined(image, layers, signed=False):
    """`image` with each of `layers` ((picture, (across, down), colour blend, alpha blend)) joined to it: 0 multiplied, 1 added,
    2 taken away, clamped. A layer lies over the picture that many times. It is held still: the game's scrolling of it is not read.
    `signed`: the colour the last layer takes away is kept below nothing, stored as half of it about 128 (moves/FORM.md, `signed`)."""
    from PIL import Image, ImageChops
    joins = (ImageChops.multiply, ImageChops.add, ImageChops.subtract)
    out = image.convert('RGBA')
    w, h = out.size
    for n, (layer, (across, down), *blends) in enumerate(layers):
        colour, alpha = blends or (0, 0)
        tile = layer.convert('RGBA').resize((max(1, round(w / (across or 1))), max(1, round(h / (down or 1)))))
        sheet = Image.new('RGBA', (w, h))
        for x in range(0, w, tile.width):
            for y in range(0, h, tile.height):
                sheet.paste(tile, (x, y))
        if signed and n == len(layers) - 1:
            rgb = ImageChops.subtract(out.convert('RGB'), sheet.convert('RGB'), 2, 128)
        else:
            rgb = joins[colour](out.convert('RGB'), sheet.convert('RGB'))
        rgb.putalpha(joins[alpha](out.getchannel('A'), sheet.getchannel('A')))
        out = rgb
    return out


def layers_of(bundles, material, tree, floats, apart=None):
    """(what the picture's name is followed by, the layers `combined` joins to it) of a material."""
    import hashlib
    envs = dict(tree['m_SavedProperties']['m_TexEnvs'])
    layers, said = [], []
    for name in multiplied(floats, apart):
        env = envs.get(name)
        texture = bundles.ref(material, env['m_Texture']) if env and env['m_Texture']['m_PathID'] else None
        if texture:
            held = texture.read()
            k = int(name[-1])
            scale, offset, wrap = placing(env, held)
            channels, image = picture_of(picture_held(held), floats, k)
            moved = ''
            if wrap != (0, 0) and (scale != (1, 1) or offset != (0, 0)):    # not a plain tile: placed here, joined once
                image, moved = placed(image, scale, offset, wrap), ':st%g,%g,%d%d' % (*offset, *wrap)
            blends = (int(floats.get('_ColorTexture%dBlendType' % k, 0)), int(floats.get('_AlphaTexture%dBlendType' % k, 0)))
            layers.append((image, (1, 1) if moved else scale, *blends))
            said.append('%s%s:%g:%g:%d%d%s' % (held.m_Name, channels, *scale, *blends, moved))
    return ('-x' + hashlib.sha1('|'.join(said).encode()).hexdigest()[:6] if said else ''), layers


def apart_of(bundles, material, tree, floats, k):
    """(name, picture, colour join, alpha join, linear) of the material's picture `k` where it is held apart from the first,
    laid its own times over the mesh; None where none is bound or counted."""
    from PIL import Image
    env = dict(tree['m_SavedProperties']['m_TexEnvs']).get('_Texture%d' % k)
    if '_Texture%d' % k not in multiplied(floats) and combiner_of(floats) != 'ice01' or not env or not env['m_Texture']['m_PathID']:
        return None
    texture = bundles.ref(material, env['m_Texture'])
    if not texture:
        return None
    held = texture.read()
    scale, offset, wrap = placing(env, held)
    channels, image = picture_of(picture_held(held), floats, k)
    said = held.m_Name + channels
    if scale != (1, 1) or offset != (0, 0):
        image = image.convert('RGBA')
        image = combined(Image.new('RGBA', image.size, (255, 255, 255, 255)), [(image, scale)])
        said += '-t%g,%g' % scale
    return (said, image, int(floats.get('_ColorTexture%dBlendType' % k, 0)), int(floats.get('_AlphaTexture%dBlendType' % k, 0)),
            getattr(held, 'm_ColorSpace', 1) == 0)


def places_of(controller, count=3):
    """Each picture's own place from a part's `MaterialController`, one per slot (moves/FORM.md, `places`): `_UvScroll0` is where a
    picture starts (x, y) and how far its particle's chance puts it (z, w), `_UvScroll1` how far it goes in a life. A reading: two
    lists as start and rate, taken away as Let's Go's are; the file counts v downward, so its v numbers have their sign turned."""
    def four(field, k):
        held = controller.get(field) or []
        return [held[k].get(a, 0.0) if k < len(held) else 0.0 for a in 'xyzw']
    out = []
    for k in range(count):
        scale = four('_UvScale0', k)[:2] if k < len(controller.get('_UvScale0') or []) else [1.0, 1.0]
        gain = four('_UvScale1', k)[:2]
        at_x, at_y, far_x, far_y = four('_UvScroll0', k)
        rate_x, rate_y = four('_UvScroll1', k)[:2]
        keys = (('times', scale, [1.0, 1.0]), ('times_step', gain, [0.0, 0.0]), ('at', [at_x, -at_y], [0.0, 0.0]),
                ('slide', [rate_x, -rate_y], [0.0, 0.0]), ('chance', [far_x, -far_y], [0.0, 0.0]),
                ('turn', [0.0, four('_UvRotation', k)[0], 0.0], [0.0, 0.0, 0.0]))
        out.append({name: [_n(v + 0.0) for v in value] for name, value, plain in keys if value != plain})
    return out


WRAP_WORDS = ('repeat', 'clamp', 'mirror', 'clamp')     # Unity's numbers: the fourth, mirrored once and clamped, ends clamped


def pushed(bundles, material, tree, floats, controller, images):
    """A part whose first picture only shifts where the second is read (`_Distortion` 2), with its controller: the second is the
    part's picture, the first its map (never a colour or an alpha, whatever the second's blend words say: they would join it to
    the first, and it is joined to nothing), the third a mask, each at its own place (`places_of`), by this strength over the life. None
    where it is not one we can lay: it then keeps still as one picture, and why is said."""
    envs = dict(tree['m_SavedProperties']['m_TexEnvs'])
    bound = lambda k: (envs.get('_Texture%d' % k) or {}).get('m_Texture', {}).get('m_PathID')
    if controller is None or combiner_of(floats) or '_Texture1' not in multiplied(floats) or not bound(0) or not bound(1):
        return None
    wraps = {}

    def slot(k, raw=False):
        env = envs['_Texture%d' % k]
        held = bundles.ref(material, env['m_Texture']).read()
        scale, offset, wrap = placing(env, held)
        channels, image = ('-bend', picture_held(held)) if raw else picture_of(picture_held(held), floats, k)
        if scale != (1, 1) or offset != (0, 0):
            image = placed(image, scale, offset, wrap)
            channels += '-st%g,%g,%g,%g,%d%d' % (*scale, *offset, *wrap)
        wraps[k] = [WRAP_WORDS[w] for w in wrap]
        images.setdefault(held.m_Name + channels, image)
        return held, held.m_Name + channels, getattr(held, 'm_ColorSpace', 1) == 0

    held, name, linear = slot(1)
    keys = [dict(tree['m_SavedProperties'].get('m_Colors') or ()).get('_DistortionAnim%d' % i) for i in range(4)]
    made = {'shift': [_n(floats.get('_DistortionStrengthX', 0.0)), _n(-floats.get('_DistortionStrengthY', 0.0) + 0.0)],
            'places_by_life': True, 'map': [slot(0, raw=True)[1], True]}
    over = [[_n(k['r']), _n(k['g'])] for k in keys if k]
    if any(v != 1.0 for _t, v in over):
        made['bend_over'] = over
    order = [1, 0]
    if '_Texture2' in multiplied(floats) and bound(2):
        _held, third, third_linear = slot(2)
        made['third'] = [third, int(floats.get('_ColorTexture2BlendType', 0)), int(floats.get('_AlphaTexture2BlendType', 0)), third_linear]
        order.append(2)
    places = places_of(controller)
    made['places'] = [places[k] for k in order]
    made['wraps'] = [wraps[k] for k in order]
    return made, held, name, linear


MOVES_PICTURE = ('at', 'slide', 'chance')                       # what of `places_of` a still baked picture cannot hold
RIDES = ('times', 'times_step', 'chance', 'slide', 'turn')      # said alike, a further picture is joined to the first


def shifted(layer, across, down, x, y):
    """`layer`, tiled `across` by `down` times over the first picture, read `x` and `y` of the first further along (the second starts
    elsewhere than the first: spinLine_prim's by 0.05 down)."""
    from PIL import ImageChops
    w, h = layer.size
    return ImageChops.offset(layer, round(x * across * w), round(y * down * h))


def moving_forms(bundles, material, tree, floats, steers, first, name, wrap, apart, further, sheet):
    """A part whose controller says a start, a chance or a slide on a picture it wears (moves/FORM.md, `places`): {its picture's name,
    the pictures held apart from it, each one's place and wraps}, nothing baked still. `'unread'` where the player has no form for how
    its pictures join, and None where nothing moves. `first` is the first picture, `name` its name, `wrap` its texture's."""
    envs = dict(tree['m_SavedProperties']['m_TexEnvs'])
    bound = lambda k: (envs.get('_Texture%d' % k) or {}).get('m_Texture', {}).get('m_PathID')
    joined = [int(n[-1]) for n in multiplied(floats, (apart, further))
              if bound(int(n[-1])) and bundles.ref(material, envs[n]['m_Texture'])]
    held = [k for k in (apart, further) if k and bound(k)]
    said = places_of(steers)
    if not any(said[k].get(a) for k in (0, *joined, *held) for a in MOVES_PICTURE):
        return None
    rides = all(said[k].get(a) == said[0].get(a) for k in joined for a in RIDES)
    wraps_of = lambda k: [WRAP_WORDS[w] for w in placing(envs['_Texture%d' % k], bundles.ref(material, envs['_Texture%d' % k]['m_Texture']).read())[2]]
    if rides:
        _, layers = layers_of(bundles, material, tree, floats, (apart, further))
        moved_by = []
        for n, k in enumerate(joined):
            off = [a - b for a, b in zip(said[k].get('at', (0.0, 0.0)), said[0].get('at', (0.0, 0.0)))]
            if off != [0.0, 0.0]:
                layer, times, *blends = layers[n]
                layers[n] = (shifted(layer, *times, *off), times, *blends)
                moved_by.append('%g,%g' % tuple(off))
        if layers:
            first = combined(first, layers)
            name += layers_of(bundles, material, tree, floats, (apart, further))[0] + ''.join('-at' + m for m in moved_by)
        others, slots = [], held
    else:
        if held or len(joined) > 2:     # (the sphere map's picture is told by its position: a layer beside it has none left)
            return 'unread'
        others, slots = joined, joined
    out = {'texture': (name, first), 'places': [said[0]] + [said[k] for k in slots], 'wraps': [[WRAP_WORDS[w] for w in wrap]] + [wraps_of(k) for k in slots], 'apart': []}
    # On a sheet of cells the game's program lays all of it on the place in the whole sheet, the cell already in that place
    # (FxSystem/Particle, the vertex program): the pictures' places are not the cell's own.
    if sheet.get('enabled') and (sheet.get('tilesX', 1), sheet.get('tilesY', 1)) != (1, 1):
        out['on_sheet'] = True
    for k in slots:
        one = apart_of(bundles, material, tree, floats, k)
        if not one:
            return 'unread'
        out['apart'].append(one)
    return out


def mesh_of(pos, uv, tris, colours=()):
    """A mesh particle's mesh as the made file holds it, from Unity's own values: in our right-handed space, the picture's
    points from its top, `tris` in one list; `colours`: the points' own, r g b a each (bytes or shares of one), which the
    particle's colour is multiplied by (the sun's dome fades its rim so). A mesh whole everywhere says neither."""
    import bdsp_reader as br
    mesh = {'pos': [[_n(c) for c in br.convert_vertex(p)] for p in pos], 'uv': [[_n(u[0]), _n(1.0 - u[1])] for u in uv],
            'tris': [i for t in br.convert_triangles(tris) for i in t]}
    if colours is not None and len(colours) == len(mesh['pos']) and len(colours):
        whole = 255.0 if max(max(c) for c in colours) > 1.5 else 1.0
        alpha = [round(c[3] / whole, 4) + 0.0 for c in colours]
        rgb = [[round(c[k] / whole, 4) + 0.0 for k in range(3)] for c in colours]
        if min(alpha) < 1.0:
            mesh['alpha'] = alpha
        if min(map(min, rgb)) < 0.98:
            mesh['colour'] = rgb
    return mesh


def born_points(shape, vertices, normals):
    """Where particles born on a mesh (`ShapeModule` type 6, `placementMode` 0: at its vertices) are born and the way they fly,
    [x, y, z, nx, ny, nz] each in our space and units, or None: another placing, or a turned shape, is not read."""
    import bdsp_reader as br
    turned = shape.get('m_Rotation') or {}
    if shape.get('placementMode', 0) != 0 or any(turned.get(a, 0.0) for a in 'xyz'):
        return None
    scale = [shape.get('m_Scale', {}).get(a, 1.0) for a in 'xyz']
    out = []
    for p, n in zip(vertices, normals):
        way = [n[a] / (scale[a] or 1.0) for a in range(3)]
        long = sum(w * w for w in way) ** 0.5 or 1.0
        out.append([_n(c * UNIT) for c in br.convert_vertex([p[a] * scale[a] for a in range(3)])]
                   + [_n(c) for c in br.convert_vertex([w / long for w in way])])
    return out


def shape_points(bundles, system, shape):
    """`born_points` of the mesh a particle system's shape names, or None."""
    import bdsp_unity
    source = bundles.ref(system, shape['m_Mesh']) if shape.get('type') == 6 and shape.get('m_Mesh', {}).get('m_PathID') else None
    if source is None:
        return None
    _, MeshHandler = bdsp_unity._unitypy()
    h = MeshHandler(source.read())
    h.process()
    return born_points(shape, h.m_Vertices, h.m_Normals) if h.m_Normals else None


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
    return mesh_of(h.m_Vertices, [(u[0], u[1]) for u in h.m_UV0], tris, h.m_Colors)


def fires(e):
    """Whether a read emitter gives any particle at all."""
    return any(k in e for k in ('count', 'rate', 'per_unit'))


# Unity's sub-emitter events the player bears a child at, as the share of the parent particle's life: its birth and its death
EVENTS = {0: 0.0, 2: 1.0}
INHERITS = ((1, 'colour'), (2, 'size'), (4, 'rotation'))


def _level_plane(module, planes):
    """The height of a collision module's one level plane, in the record's units from the effect's root; None where it meets the
    world, more than one plane, or one that is not level. `planes`: {a transform's id: (place, turn, scale)} (`chains`)."""
    if not module.get('enabled') or module.get('type', 0) != 0:
        return None
    held = [(module.get('plane%d' % k) or {}).get('m_PathID', 0) for k in range(6)]
    held = [planes.get(p) for p in held if p]
    if len(held) != 1 or held[0] is None or abs(held[0][1][3]) <= 0.99996:
        return None
    return round(held[0][0][1] * UNIT, 4) + 0.0


def floor_of(module, planes):
    """The floor that ends a particle of this collision module: its one level plane, where meeting it takes the whole life; None
    where the particle goes on (`bounce_of`)."""
    loss = module.get('m_EnergyLossOnCollision') or {}
    if loss.get('minMaxState', 0) != 0 or loss.get('scalar', 0.0) < 1.0:
        return None
    return _level_plane(module, planes)


def bounce_of(module, planes):
    """The floor a particle of this collision module bounces on: (its height, [the share of its speed kept, the share of its life
    lost at each collision]); None where the plane takes the whole life, where it slows the particle along it too, or where one
    of these is not one number."""
    said = [module.get(k) or {} for k in ('m_EnergyLossOnCollision', 'm_Bounce', 'm_Dampen')]
    if any(v.get('minMaxState', 0) != 0 for v in said):
        return None
    loss, bounce, dampen = (v.get('scalar', 0.0) for v in said)
    height = _level_plane(module, planes)
    if height is None or loss >= 1.0 or dampen:
        return None
    return height, [_n(bounce), _n(loss)]


def children(systems):
    """The emitters that fire, of `[(a particle system's id, its tree, its read record)]`, each child saying whose particles bear
    it (`born_of`, moves/FORM.md). A parent keeps `sub-emitter` unread where a child is not one the player bears: at another
    event, a third generation, or named twice."""
    out = [(i, t, made) for i, t, made in systems if fires(made)]
    place = {i: n for n, (i, _t, _made) in enumerate(out)}
    subs = {i: ((t.get('SubModule') or {}).get('enabled') and t['SubModule'].get('subEmitters')) or [] for i, t, _made in systems}
    subs = {i: [s for s in held if s['emitter']['m_PathID']] for i, held in subs.items()}      # an empty slot (0) names no system
    named = [s['emitter']['m_PathID'] for held in subs.values() for s in held]
    borne = {s for s in named}
    above = {s['emitter']['m_PathID']: i for i, held in subs.items() for s in held}
    silent = set()                                      # children of a system that gives no particle: they give none either
    for i, _t, made in systems:
        if i not in place:
            silent.update(s['emitter']['m_PathID'] for s in subs[i])
            continue
        whole = True                                    # (no slot names a system: nothing is left unread)
        for s in subs[i]:
            child = s['emitter']['m_PathID']
            # (two generations are played: a child of a child bears none)
            # (type 1, the collision: borne where the parent's one floor is read; its child is born where the particle ends there)
            hit = s.get('type', 0) == 1 and 'floor' in made
            if not (hit or s.get('type', 0) in EVENTS) or named.count(child) > 1 or above.get(i) in borne:
                whole = False
            elif child in place:
                out[place[child]][2]['born_of'] = {'emitter': place[i], 'at': 1.0 if hit else EVENTS[s.get('type', 0)],
                                                   **({'hit': True} if hit else {}),
                                                   'inherit': [what for bit, what in INHERITS if s.get('properties', 0) & bit]}
                sized_by_parent(out[place[child]][2], made)
        if whole and 'sub-emitter' in made.get('unread', ()):
            made['unread'].remove('sub-emitter')
            if not made['unread']:
                del made['unread']
    for _ in range(2):                                  # and theirs none
        silent.update(s['emitter']['m_PathID'] for i in list(silent) for s in subs.get(i, ()))
    kept = [made for i, _t, made in out if i not in silent]
    if len(kept) < len(out):                            # the parents' places are those of what is kept
        moved = {place[i]: n for n, (i, _t, _made) in enumerate([o for o in out if o[0] not in silent])}
        for made in kept:
            if 'born_of' in made:
                made['born_of']['emitter'] = moved[made['born_of']['emitter']]
    return kept


def sized_by_parent(child, parent):
    """Unity multiplies a sub-emitter's start size by its parent particle's where it inherits size (PERISH SONG's red chips,
    BUG-5e1a7c55: a chip of 50 borne by a note of 40 is 20, not 50). The player still follows the parent's size over its life."""
    size = parent.get('size')
    if 'size' in child['born_of']['inherit'] and size and child.get('size'):
        child['size'] = [_n(c * p / UNIT) for c, p in zip(child['size'], size)]


def grid_said(grids, picture, t, renderer):
    """Adds to `grids` {(a main picture's name, its cells): {(across, down)}} what an emitter that is not stretched says."""
    sheet = t.get('UVModule') or {}
    if picture and (renderer or {}).get('m_RenderMode') != 1 and sheet.get('enabled') and sheet['tilesX'] * sheet['tilesY'] > 1:
        grids.setdefault((picture, sheet['tilesX'] * sheet['tilesY']), set()).add((sheet['tilesX'], sheet['tilesY']))


def settle(files, grids):
    """A stretched particle's sheet square neither way (`grid_of`: its picture's name and the grid as said) takes the grid that
    emitters which are not stretched say of the same picture and cell count, where all of them say it the other way round (a
    reading that a picture has one layout); a strip one cell wide said by none runs along the particle's length (its pictures show
    the cells side by side). Any other is cut by its own columns and rows. `files`: {particle file: its made records}."""
    for emitters in files.values():
        for e in emitters:
            of = e.pop('grid_of', None)
            if not of:
                continue
            name, across, down = of
            ways = grids.get((name, across * down))
            if (ways == {(down, across)} or not ways and across == 1) and 'picture' in e:
                turned = dict(e['picture'], across=down, down=across, quarter=True, reversed=True)
                _from_the_far_end(turned, turned.get('frames_at'))
                e['picture'] = turned
            e['unread'] = [u for u in e['unread'] if u != 'sheet grid']
            if not e['unread']:
                del e['unread']


def _turned_by(q, v):
    """`v` turned by the quaternion (x, y, z, w)."""
    (x, y, z, w), (a, b, c) = q, v
    i, j, k = y * c - z * b, z * a - x * c, x * b - y * a
    return (a + 2 * (w * i + y * k - z * j), b + 2 * (w * j + z * i - x * k), c + 2 * (w * k + x * j - y * i))


def _joined(q, r):
    """The turn r then q, as one quaternion (x, y, z, w)."""
    (a, b, c, d), (x, y, z, w) = q, r
    return (d * x + a * w + b * z - c * y, d * y - a * z + b * w + c * x, d * z + a * y - b * x + c * w, d * w - a * x - b * y - c * z)


def chains(bundles, root=False):
    """{game object's id: (place, turn, scale)} inside its effect: its transform and its parents', the effect's root left out (the move's
    steps place that one). With `root` (a standing effect, which no step places) the root's own turn and scale are laid on too."""
    trees = {o.path_id: bundles.typetree(o) for o in bundles.of_type('Transform')}
    out = {}
    for tree in trees.values():
        place, turn, scale, t = (0.0, 0.0, 0.0), (0.0, 0.0, 0.0, 1.0), (1.0, 1.0, 1.0), tree
        while t and (root or t['m_Father']['m_PathID']):
            p, q, c = t['m_LocalPosition'], tuple(t['m_LocalRotation'][a] for a in 'xyzw'), [t['m_LocalScale'][a] for a in 'xyz']
            moved = _turned_by(q, [place[i] * c[i] for i in range(3)])
            # (where the root itself stands is the field's to say)
            own = p if t['m_Father']['m_PathID'] else {'x': 0.0, 'y': 0.0, 'z': 0.0}
            place = tuple(own[a] + moved[i] for i, a in enumerate('xyz'))
            turn = _joined(q, turn)
            scale = tuple(scale[i] * c[i] for i in range(3))
            t = trees.get(t['m_Father']['m_PathID'])
        out[tree['m_GameObject']['m_PathID']] = place, turn, scale
    return out


def stand(e, chain):
    """`e` at its own place in its effect and turned and sized as its transforms say (`chains`), in the keys the player plays for
    Let's Go's emitters (`lg_particles.stand`, `turned`)."""
    place, turn, scale = chain
    # (the place and the turn about y and z mirrored, as the player mirrors Unity's velocity: x turns over in the game)
    place = [round(v * UNIT * m, 4) + 0.0 for v, m in zip(place, (-1, 1, 1))]
    if any(abs(v) > 0.05 for v in place):
        e['path'] = [[k[0]] + [round(a + b, 4) + 0.0 for a, b in zip(k[1:], place)] for k in e.get('path', [[0, 0.0, 0.0, 0.0]])]
    if any(abs(v - 1) > 0.001 for v in scale):
        for key in ('size', 'radius'):
            if key in e:
                e[key] = [_n(v * abs(c)) for v, c in zip(e[key], scale)]
    x, y, z, w = turn
    if abs(w) > 0.99996:                                    # under a degree
        return e
    a = math.asin(max(-1.0, min(1.0, -2 * (y * z - w * x))))       # about z, then x, then y: the player's order and Unity's
    b = math.atan2(2 * (x * z + w * y), 1 - 2 * (x * x + y * y))
    c = math.atan2(2 * (x * y + w * z), 1 - 2 * (x * x + z * z))
    if abs(a) > math.pi / 2 - 0.002:                       # a quarter about x: the other two are one turn, said about y
        a, b, c = math.copysign(math.pi / 2, a), math.atan2(-2 * (x * z - w * y), 1 - 2 * (y * y + z * z)), 0.0
    angles = [round(v, 4) + 0.0 for v in (a, b, c)]
    if 'velocity' in e:
        e['velocity'] = [_n(round(v, 4)) for v in _turned_by(turn, e['velocity'])]
    e['tilt'] = [round(v + u * m, 4) + 0.0 for v, u, m in zip(e.get('tilt', (0, 0, 0)), angles, (1, -1, -1))]
    # (a card of its emitter's plane or its flight's turns about its own normal by its roll alone: the transform's z goes there)
    if e.get('draw') in ('own', 'heading'):
        held = e.get('turn3', [[0.0, 0.0]] * 3)
        e['turn3'] = [[round(v + u, 4) + 0.0, chance] for (v, chance), u in zip(held[:2], angles)] + [held[2]]
        if angles[2]:
            e['rotation'] = round(e.get('rotation', 0.0) + angles[2], 4) + 0.0
    if 'mesh' in e:
        held = e.get('turn3', [[0.0, 0.0]] * 3)
        e['turn3'] = [[round(v + u, 4) + 0.0, chance] for (v, chance), u in zip(held, angles)]
    return e


def animated(bundles):
    """(the clip of an enabled Animator (its controller's first), {a binding's path hash: the game object under the Animator's},
    its sample times a frame) for each Animator that has one."""
    import bdsp_clips
    places = {o.path_id: bundles.typetree(o) for o in bundles.of_type('Transform')}
    named = {o.path_id: bundles.typetree(o).get('m_Name', '') for o in bundles.of_type('GameObject')}
    by_go = {t['m_GameObject']['m_PathID']: t for t in places.values()}
    over = {go: places[t['m_Father']['m_PathID']]['m_GameObject']['m_PathID'] for go, t in by_go.items() if t['m_Father']['m_PathID'] in places}
    for o in bundles.of_type('Animator'):
        held = bundles.typetree(o)
        controller = held.get('m_Enabled') and bundles.ref(o, held['m_Controller'])
        clips = controller and bundles.typetree(controller).get('m_AnimationClips')
        found = clips and bundles.ref(controller, clips[0])
        if not found:
            continue
        clip, top = bdsp_clips.Clip(bundles.typetree(found)), held['m_GameObject']['m_PathID']
        under = {}
        for go in by_go:
            path, up = [], go
            while up is not None and up != top:
                path.insert(0, named.get(up, ''))
                up = over.get(up)
            if up == top:
                under[bdsp_clips.crc_path('/'.join(path))] = go
        times = [min(clip.stop, clip.start + f / RATE) for f in range(int(math.ceil((clip.stop - clip.start) * RATE - 1e-6)) + 1)]
        yield clip, under, times


def carried_by_clips(bundles):
    """{game object's id: (its parent's id, [(x, y, z) a frame])}: how far an Animator's clip has carried an object from where it
    rests, in its parent's space and Unity's metres (BUG-5e1a7c35: EARTH POWER's slabs sink so)."""
    places = {o.path_id: bundles.typetree(o) for o in bundles.of_type('Transform')}
    by_go = {t['m_GameObject']['m_PathID']: t for t in places.values()}
    over = {go: places[t['m_Father']['m_PathID']]['m_GameObject']['m_PathID'] for go, t in by_go.items() if t['m_Father']['m_PathID'] in places}
    out = {}
    for clip, under, times in animated(bundles):
        samples = [clip.sample(t) for t in times]
        for hashed, go in under.items():
            if not all('pos' in s.get(hashed, {}) for s in samples):
                continue
            rest = by_go[go]['m_LocalPosition']
            moved = [tuple(s[hashed]['pos'][i] - rest[a] for i, a in enumerate('xyz')) for s in samples]
            if any(abs(v) > 1e-4 for d in moved for v in d):
                out[go] = over.get(go), moved
    return out


# An Animator's curve on a birth shape (a ParticleSystem's, class 198) is bound by the property's name.
SHAPE_SCALE = {zlib.crc32(('ShapeModule.m_Scale.' + a).encode()): a for a in 'xyz'}
SHAPE_RADIUS = zlib.crc32(b'ShapeModule.radius.value')


def shaped_by_clips(bundles):
    """{game object's id: {'x' | 'y' | 'z' | 'radius': [a number a frame]}}: the birth shape's scale and radius where an Animator's
    clip puts them (BUG-5e1a7ca4). A property the clip holds at the shape's own number is left out."""
    shapes = {}
    for o in bundles.of_type('ParticleSystem'):
        t = bundles.typetree(o)
        shapes[t['m_GameObject']['m_PathID']] = t.get('ShapeModule') or {}
    out = {}
    for clip, under, times in animated(bundles):
        for hashed, kind, curve, _count in clip.bindings:
            go, shape = under.get(hashed), shapes.get(under.get(hashed))
            if not shape or not shape.get('enabled') or not kind.startswith('other:198/'):
                continue
            attribute = int(kind.split('/')[1])
            if attribute in SHAPE_SCALE:
                name = SHAPE_SCALE[attribute]
                rest = shape['m_Scale'][name]
            elif attribute == SHAPE_RADIUS:
                name, rest = 'radius', shape['radius']['value']
            else:
                continue
            values = [clip.value(curve, t) for t in times]
            if any(abs(v - rest) > 1e-4 for v in values):
                out.setdefault(go, {})[name] = values
    return out


def turned_as_shape(e, shape):
    """`e`'s tilt from its birth shape's resting turn; y and z mirrored, as every turn is."""
    turn = shape.get('m_Rotation') or {}
    tilt = [_n(turn.get(a, 0.0) * m * 3.14159265 / 180) + 0.0 for a, m in zip('xyz', (1, -1, -1))]
    if any(tilt):
        e['tilt'] = tilt


def at_one(t, grown):
    """The emitter's tree with each property `grown` holds read as one."""
    shape = dict(t['ShapeModule'], m_Scale={a: 1.0 if a in grown else v for a, v in t['ShapeModule']['m_Scale'].items()})
    if 'radius' in grown:
        shape['radius'] = dict(shape['radius'], value=1.0)
    return dict(t, ShapeModule=shape)


def grow(e, grown, shape):
    """`e`, read `at_one`, with `radius_over`: what the clip makes of its birth shape, a key a frame since the effect began."""
    box = shape.get('type') in (5, 15, 16)      # a box is the unit cube by the scale, its radius no part of it
    frames = max(len(v) for v in grown.values())

    def at(name, frame, rest=1.0):
        return grown[name][min(frame, len(grown[name]) - 1)] if name in grown else rest

    e['radius_over'] = []
    for frame in range(frames):
        wide = 1.0 if box else at('radius', frame)
        scale = [at(a, frame) for a in 'xyz']
        if box:
            scale = [abs(v) if a in grown else v for a, v in zip('xyz', scale)]
        e['radius_over'].append([frame] + [round(v * wide, 4) + 0.0 for v in scale])
    # (a sphere a clip sizes reads alike every way at one: how even it is, its keys say)
    if e.get('shape') in ('sphere', 'ball') and any(max(row[1:]) - min(row[1:]) > 1e-4 for row in e['radius_over']):
        turned_as_shape(e, shape)


SHAPE_PLACE = {zlib.crc32(('ShapeModule.m_Position.' + a).encode()): i for i, a in enumerate('xyz')}
SHAPE_SPIN = {zlib.crc32(('ShapeModule.m_Rotation.' + a).encode()): i for i, a in enumerate('xyz')}


def swayed_by_clips(bundles):
    """{game object's id: what an Animator's clip does to an emitter beside its way and its shape's size (BUG-5e1a7ca4)}:
    `place`, its birth shape's way from where it rests, Unity's units a frame; `spin`, {axis: degrees a frame} of the shape;
    `turn`, {axis: degrees a frame} of its own object from no turn at rest (about more than one axis: a mesh's alone); `size`, its own object's scale over the resting one, a frame."""
    shapes, places = {}, {}
    for o in bundles.of_type('ParticleSystem'):
        t = bundles.typetree(o)
        shapes[t['m_GameObject']['m_PathID']] = t.get('ShapeModule') or {}
    for o in bundles.of_type('Transform'):
        t = bundles.typetree(o)
        places[t['m_GameObject']['m_PathID']] = t
    out = {}
    for clip, under, times in animated(bundles):
        for hashed, kind, curve, count in clip.bindings:
            go = under.get(hashed)
            if go not in shapes:
                continue
            shape, values = shapes[go], [[clip.value(curve + k, t) for k in range(count)] for t in times]
            if kind.startswith('other:198/') and shape.get('enabled'):
                attribute = int(kind.split('/')[1])
                for names, key, field in ((SHAPE_PLACE, 'place', 'm_Position'), (SHAPE_SPIN, 'spin', 'm_Rotation')):
                    if attribute in names:
                        axis = names[attribute]
                        rest = shape[field]['xyz'[axis]]
                        if any(abs(v[0] - rest) > 1e-4 for v in values):
                            out.setdefault(go, {}).setdefault(key, {})[axis] = [v[0] - (rest if key == 'place' else 0.0) for v in values]
            elif kind == 'euler' and abs(places[go]['m_LocalRotation']['w']) > 0.99996:
                axes = [a for a in range(3) if any(abs(v[a]) > 1e-4 for v in values)]
                if axes:
                    out.setdefault(go, {})['turn'] = {a: [v[a] for v in values] for a in axes}
            elif kind == 'scale':
                rest = [places[go]['m_LocalScale'][a] or 1.0 for a in 'xyz']
                grown = [[v[a] / rest[a] for a in range(3)] for v in values]
                if any(abs(k - 1) > 1e-4 for row in grown for k in row):
                    out.setdefault(go, {})['size'] = grown
    return out


def sway(e, got, shape, own):
    """`e` with what `swayed_by_clips` read for it: `path` keys from its start (its delay taken off), `tilt_over`, `size_over` and
    `radius_over` from the effect's. `own`: its object's resting `chains` row or none."""
    _place, turn, scale = own or ((0, 0, 0), (0.0, 0.0, 0.0, 1.0), (1.0, 1.0, 1.0))
    if 'place' in got:
        held = e.get('path', [[0, 0.0, 0.0, 0.0]])
        delay, keys = e.get('delay', 0), []
        for frame in range(delay, max(len(v) for v in got['place'].values())):
            base = [k for k in held if k[0] <= frame - delay][-1:] or held[:1]
            d = [got['place'][a][frame] * scale[a] if a in got['place'] else 0.0 for a in range(3)]
            v = _turned_by(turn, d)
            keys.append([_n(frame - delay)] + [round(b + c * UNIT * m, 4) + 0.0 for b, c, m in zip(base[0][1:], v, (-1, 1, 1))])
        if keys:
            e['path'] = keys
    turning = dict(got.get('spin', {}))
    # (a mesh's angles are composed in the file's own order; a place's turned by the frame are not, so more than one axis is a mesh's)
    if len(got.get('turn', ())) == 1 or e.get('draw') == 'mesh':
        turning.update(got.get('turn', {}))
    if turning:
        # (a line's, a box's and a cone's resting turn is in `tilt` already: emitter)
        laid = e.get('shape') in ('line_y', 'block_z', 'cone') or shape.get('type') == 18
        rest = [shape.get('m_Rotation', {}).get(a, 0.0) if laid and i in got.get('spin', {}) else 0.0 for i, a in enumerate('xyz')]
        base = e.get('tilt', [0.0, 0.0, 0.0])
        e['tilt_over'] = [[frame] + [round(base[a] + m * math.radians(turning[a][frame] - rest[a]), 4) + 0.0 if a in turning else base[a]
                                     for a, m in enumerate((1, -1, -1))] for frame in range(max(len(v) for v in turning.values()))]
        if 'mesh' in e:
            e['tilt_frame'] = True
    if 'size' in got and 'size' in e:
        over = e.get('radius_over', [])
        e['size_over'] = [[frame] + [_n(s * k) for s, k in zip(e['size'], row)] for frame, row in enumerate(got['size'])]
        wide = lambda frame: over[min(frame, len(over) - 1)][1:] if over else (1.0, 1.0, 1.0)
        e['radius_over'] = [[frame] + [round(a * k, 4) + 0.0 for a, k in zip(wide(frame), row)] for frame, row in enumerate(got['size'])]


def carried(e, moved, parent):
    """`e` (standing at its one resting place) with a key a frame of where the clip has `moved` its object, through its parents' turn and
    scale (`parent`, a `chains` row or none). The player counts a `path` from the emitter's start: its delay is taken off."""
    _place, turn, scale = parent or ((0, 0, 0), (0.0, 0.0, 0.0, 1.0), (1.0, 1.0, 1.0))
    rest = e.get('path', [[0, 0.0, 0.0, 0.0]])
    if len(rest) != 1:
        return
    delay = e.get('delay', 0)
    keys = []
    for frame, d in enumerate(moved):
        if frame >= delay:
            v = _turned_by(turn, [d[i] * scale[i] for i in range(3)])
            keys.append([_n(frame - delay)] + [round(b + c * UNIT * m, 4) + 0.0 for b, c, m in zip(rest[0][1:], v, (-1, 1, 1))])
    if keys:
        e['path'] = keys


def switched_off(bundles):
    """The game objects that are switched off (`m_IsActive`), themselves or by one they hang under."""
    on = {o.path_id: bundles.typetree(o).get('m_IsActive', True) for o in bundles.of_type('GameObject')}
    places = {o.path_id: bundles.typetree(o) for o in bundles.of_type('Transform')}
    over = {t['m_GameObject']['m_PathID']: places[t['m_Father']['m_PathID']]['m_GameObject']['m_PathID']
            for t in places.values() if t['m_Father']['m_PathID'] in places}

    def off(go):
        while go is not None:
            if not on.get(go, True):
                return True
            go = over.get(go)
        return False

    return {go for go in on if off(go)}


def read(data, shared=(), images=None, grids=None, colour=False, standing=False):
    """The emitters of a particle bundle's bytes (the root object that only holds the others is left out). With `images` (a dict),
    each emitter names its main picture in `texture` and `images` gets the pictures by name; `shared` are the bundles its
    materials and pictures may lie in (effect_common, fxparticle). With `colour` (a field effect), a flow map is no part's picture
    (colour_env), and a mesh whose pictures shape each other (`shaped`) is left out, a mesh here being drawn with one. A
    `standing` effect keeps its root's turn and scale (`chains`)."""
    import bdsp_unity
    bundles = bdsp_unity.Bundles([data, *shared])
    names = {o.path_id: o for o in bundles.of_type('GameObject')}
    tables = {}      # a lit material's two light tables, by its game object
    aparts = {}      # a picture held apart from the first (the sphere map's), by its game object
    furthers = {}    # and a second one so held
    worn = {}                                           # a game object's first material: its numbers and its picture's name
    dissolves = {}                                      # a dissolving part's further pictures (`dissolve_pictures`)
    wraps = {}                                          # a first picture's texture wraps (across, down), by its name
    flow_only = set()                                   # game objects left out: nothing of ours can colour them
    apart_laid = {}                                     # a joined picture whose further ones are steered each by itself
    movings = {}                                        # a part whose controller starts or slides its pictures (`moving_forms`)
    from . import lg_particles                          # (it imports this module)
    controllers, pushes = {}, {}                        # a game object's `MaterialController`; what a pushed part wears
    for o in bundles.of_type('MonoBehaviour'):
        try:
            t = bundles.typetree(o)
        except Exception:       # (a component whose own script's fields the bundle does not carry)
            continue
        if t.get('_UvRotation') and t.get('_UvScale0'):
            controllers[t['m_GameObject']['m_PathID']] = t
    sheets = {t['m_GameObject']['m_PathID']: t.get('UVModule') for t in map(bundles.typetree, bundles.of_type('ParticleSystem'))}
    for o in bundles.of_type('ParticleSystemRenderer'):
        t = bundles.typetree(o)
        material = next((m for m in (bundles.ref(o, p) for p in t['m_Materials']) if m), None)
        if not material:
            continue
        tree, picture, linear, raw = bundles.typetree(material), None, False, None
        if colour and t.get('m_RenderMode') == 4 and shaped(tree, lambda env: bundles.ref(material, env['m_Texture']).read().m_Name):
            go = t['m_GameObject']['m_PathID']
            print('world: the fall part %s is shaped by a flow map or a mask: left out'
                  % (bundles.typetree(names[go])['m_Name'] if go in names else go))
            flow_only.add(go)
            continue
        floats = numbers_of(tree)
        floats['_keywords'] = set(tree.get('m_ValidKeywords') or (tree.get('m_ShaderKeywords') or '').split())
        anim = dict(tree['m_SavedProperties'].get('m_Colors') or ())
        if '_FresnelAlphaRef' in anim:
            floats['_fresnel'] = [anim['_FresnelAlphaRef'][c] for c in 'rg']
        if '_StripeColor0' in anim and '_StripeColor1' in anim:
            floats['_stripe'] = [tuple(anim[k][c] for c in 'rgba') for k in ('_StripeColor0', '_StripeColor1')]
        floats['_dissolve_keys'] = real_keys([tuple(anim[k][c] for c in 'rgba') for k in ('_CombinerAnim0_%d' % i for i in range(8)) if k in anim])
        bound, moved = main_env(tree), False
        if colour and images is not None and bound:
            go = t['m_GameObject']['m_PathID']
            bound = colour_env(tree, lambda env: bundles.ref(material, env['m_Texture']).read().m_Name,
                               bundles.typetree(names[go])['m_Name'] if go in names else str(go))
            if bound is None:
                flow_only.add(go)
        pointer = bound and bound['m_Texture']
        texture = bundles.ref(material, pointer) if pointer and images is not None else None
        push = None
        if texture and floats.get('_Distortion') == 2 and 'bd_push' in lg_particles.ON and not colour and t.get('m_RenderMode') != 5:
            push = pushed(bundles, material, tree, floats, controllers.get(t['m_GameObject']['m_PathID']), images)
        if push:
            made_push, held, picture, linear = push
            raw = held.m_Name
            pushes[t['m_GameObject']['m_PathID']] = made_push
        elif texture and floats.get('_Distortion') == 1:      # an offset map: its values as they are, no colour made of them
            held = texture.read()
            raw = held.m_Name
            scale, offset, wrap = placing(bound, held)
            moved = scale != (1, 1) or offset != (0, 0)
            picture, linear = held.m_Name + '-bend' + ('-st%g,%g,%g,%g,%d%d' % (*scale, *offset, *wrap) if moved else ''), True
            images.setdefault(picture, placed(picture_held(held), scale, offset, wrap))
        elif texture:
            held = texture.read()
            raw = held.m_Name
            suffix, image = picture_of(picture_held(held), floats)
            scale, offset, wrap = placing(bound, held)
            moved = scale != (1, 1) or offset != (0, 0)
            own_wrap = wrap
            if moved:
                image = placed(image, scale, offset, wrap)
                suffix += '-st%g,%g,%g,%g,%d%d' % (*scale, *offset, *wrap)
            apart, further = apart_slot(floats), apart_second(floats)
            held_apart = apart and apart_of(bundles, material, tree, floats, apart)
            if held_apart:
                name, sheet, *joins = held_apart
                images.setdefault(name, sheet)
                aparts[t['m_GameObject']['m_PathID']] = [name, *joins]
            held_further = held_apart and further and apart_of(bundles, material, tree, floats, further)
            if held_further:
                name, sheet, *joins = held_further
                images.setdefault(name, sheet)
                furthers[t['m_GameObject']['m_PathID']] = [name, *joins]
            more, layers = layers_of(bundles, material, tree, floats, (apart, further))
            if layers:
                steers = controllers.get(t['m_GameObject']['m_PathID'])
                if steers and t['m_GameObject']['m_PathID'] not in pushes:
                    envs = dict(tree['m_SavedProperties']['m_TexEnvs'])
                    own = [(*slot_said(steers, int(n[-1])), placing(envs[n], bundles.ref(material, envs[n]['m_Texture']).read())[2])
                           for n in multiplied(floats, (apart, further))
                           if envs.get(n) and envs[n]['m_Texture']['m_PathID'] and bundles.ref(material, envs[n]['m_Texture'])]
                    if any(o[:3] != slot_said(steers, 0) for o in own):
                        apart_laid[t['m_GameObject']['m_PathID']] = image, layers, own
                image = combined(image, layers)
            picture = held.m_Name + suffix + more
            steers = controllers.get(t['m_GameObject']['m_PathID'])
            if steers and t['m_GameObject']['m_PathID'] not in pushes and t.get('m_RenderMode') in (0, 1, 4) and combiner_of(floats) != 'dissolve_tex01_col_multi':
                first = picture_of(picture_held(held), floats)[1]
                first = placed(first, scale, offset, wrap) if moved else first
                forms = moving_forms(bundles, material, tree, floats, steers, first, held.m_Name + suffix, own_wrap, apart, further,
                                     sheets.get(t['m_GameObject']['m_PathID']) or {})
                if forms:
                    movings[t['m_GameObject']['m_PathID']] = forms
                    if forms != 'unread':
                        picture, image = forms['texture']
                        apart_laid.pop(t['m_GameObject']['m_PathID'], None)
                        aparts.pop(t['m_GameObject']['m_PathID'], None)
                        furthers.pop(t['m_GameObject']['m_PathID'], None)
                        for slot, held_one in zip((aparts, furthers), forms['apart']):
                            images.setdefault(held_one[0], held_one[1])
                            slot[t['m_GameObject']['m_PathID']] = [held_one[0], *held_one[2:]]
            wraps[picture] = own_wrap
            linear = getattr(held, 'm_ColorSpace', 1) == 0      # Unity: 0 its values are linear ones
            images.setdefault(picture, image)
        elif images is not None and not bound and combiner_of(floats) == 'dissolve_tex01_col_multi' and 'dissolve' in lg_particles.ON:
            picture, image = picture_of(white(), floats)      # its first slot is empty: white, as the others are
            picture = UNBOUND + picture
            images.setdefault(picture, image)
        worn[t['m_GameObject']['m_PathID']] = floats, picture, linear, renderer_mesh(bundles, o, t), t, picture and images[picture].size, raw
        if picture and images is not None and 'dissolve' in lg_particles.ON and combiner_of(floats) == 'dissolve_tex01_col_multi':
            held_three = dissolve_pictures(bundles, material, tree, controllers.get(t['m_GameObject']['m_PathID']), images)
            if held_three:
                dissolves[t['m_GameObject']['m_PathID']] = held_three
        if images is not None and combiner_of(floats) == 'lightparam01':
            tables[t['m_GameObject']['m_PathID']] = tables_of(bundles, material, tree)
    # (a game object's first picture's turn and scale; a pushed part's are its places')
    # (a scale of 0 by 0 is none given: our reading, BD's Disarming Voice draws such a ring's twin)
    turns = {go: (t['_UvRotation'][0]['x'], *scale_said(t['_UvScale0'][0]))
             for go, t in controllers.items() if go not in pushes}
    out, off = [], switched_off(bundles)
    swelled = shaped_by_clips(bundles)
    for o in bundles.of_type('ParticleSystem'):
        t = bundles.typetree(o)
        if t['m_GameObject']['m_PathID'] in off or t['m_GameObject']['m_PathID'] in flow_only:            # Unity draws nothing of a switched-off object
            continue
        go = names.get(t['m_GameObject']['m_PathID'])
        floats, picture, linear, mesh, renderer, size, raw = worn.get(t['m_GameObject']['m_PathID'], (None, None, False, None, None, None, None))
        grown = swelled.get(t['m_GameObject']['m_PathID'])
        if grown:
            shape, t = t['ShapeModule'], at_one(t, grown)
        made = emitter(bundles.typetree(go)['m_Name'] if go else str(o.path_id), t, floats, renderer, size, turns.get(t['m_GameObject']['m_PathID']))
        points = shape_points(bundles, o, t.get('ShapeModule') or {}) if made.get('shape') == 'mesh' else None
        if points:                          # born at its vertices (moves/FORM.md, `points`)
            made.update(shape='points', points=points, radius=[1.0, 1.0, 1.0])
        if grown and made.get('shape'):
            grow(made, grown, shape)
        if grids is not None:
            grid_said(grids, raw, t, renderer)
            if raw and renderer and renderer.get('m_RenderMode') != 1:
                made['sheet_of'] = raw          # its picture's name, for a card its own grid leaves open (made.open_cards)
            if raw and 'sheet grid' in made.get('unread', ()) and renderer.get('m_RenderMode') == 1:
                made['grid_of'] = [raw, t['UVModule']['tilesX'], t['UVModule']['tilesY']]
        part = turns.get(t['m_GameObject']['m_PathID'])
        three = dissolves.get(t['m_GameObject']['m_PathID']) if made.get('combine') == 'dissolve' else None
        if three:                               # its picture's turn and scale are its place's (`places_of`)
            part = None
        elif made.get('combine') == 'dissolve':  # its pictures are not all there: the move is held
            made['unread'] = sorted({*made.get('unread', ()), 'combiner dissolve_tex01_col_multi'})
        moving = movings.get(t['m_GameObject']['m_PathID'])
        if moving == 'unread':
            made['unread'] = sorted({*made.get('unread', ()), 'picture scroll'})
        if part and picture and (not moving or moving == 'unread') and renderer and renderer.get('m_RenderMode') in (0, 1, 4) and (part[0] or (part[1], part[2]) != (1, 1)):
            turn, sx, sy = part
            sheet = t.get('UVModule') or {}
            across, down = (sheet.get('tilesX', 1), sheet.get('tilesY', 1)) if sheet.get('enabled') else (1, 1)
            if component_applies(renderer['m_RenderMode'], turn, sx, sy):
                worn_as = '%s-part%g,%g' % (picture, sx, sy) + ('' if across * down == 1 else ',%dx%d' % (across, down)) + (',turn%d' % (round(turn / (math.pi / 2)) % 4) if turn else '')
                if images is not None:
                    own = apart_laid.get(t['m_GameObject']['m_PathID'])
                    if own:
                        worn_as += ',own'
                        images.setdefault(worn_as, laid_apart(*own, sx, sy, across, down, turn))
                    else:
                        images.setdefault(worn_as, part_picture(images[picture], sx, sy, across, down, turn, wraps.get(picture, (0, 0))))
                    picture = worn_as
            else:
                made['unapplied'] = True
        if 'lit' in made:
            own_tables = tables.get(t['m_GameObject']['m_PathID'], (None, None))
            if mesh and picture and not picture_second(own_tables, made['lit']):
                made['light_tables'] = own_tables
            else:
                made['unread'] = sorted({*made.get('unread', ()), 'combiner lightparam01'})
                del made['lit']
        if fires(made):
            if mesh:
                made['mesh'] = mesh
            if picture:
                made['texture'] = picture
                if t['m_GameObject']['m_PathID'] in aparts:
                    made['apart'] = aparts[t['m_GameObject']['m_PathID']]
                if t['m_GameObject']['m_PathID'] in furthers:
                    made['further'] = furthers[t['m_GameObject']['m_PathID']]
                if linear:
                    made['linear'] = True
        if three and picture and fires(made):
            made['apart'], made['further'], made['places'], made['wraps'] = three
            made['places_by_life'] = True
            grid = sheets.get(t['m_GameObject']['m_PathID']) or {}
            if grid.get('enabled') and (grid.get('tilesX', 1), grid.get('tilesY', 1)) != (1, 1):
                made['places_on_sheet'] = True     # (as a slid part's, `moving_forms`)
        if picture and moving and moving != 'unread' and fires(made):
            made['places'], made['wraps'], made['places_by_life'] = moving['places'], moving['wraps'], True
            if moving.get('on_sheet'):
                made['places_on_sheet'] = True
        if made.get('places_on_sheet'):
            turned_once(made)
        if picture and t['m_GameObject']['m_PathID'] in pushes:
            made.update(pushes[t['m_GameObject']['m_PathID']])
            made['unread'] = [u for u in made.get('unread', ()) if u != 'picture scroll']
            if not made['unread']:
                del made['unread']
        out.append((o.path_id, t, made))
    colliding = [(t, made) for _i, t, made in out if (t.get('CollisionModule') or {}).get('enabled')]
    if colliding:
        stands = chains(bundles)
        planes = {o.path_id: stands.get(bundles.typetree(o)['m_GameObject']['m_PathID']) for o in bundles.of_type('Transform')}
        for t, made in colliding:
            floor = floor_of(t['CollisionModule'], planes)
            bounce = bounce_of(t['CollisionModule'], planes)
            if bounce:
                floor, made['bounce'] = bounce
            if floor is not None:
                made['floor'] = floor
                made['unread'] = [u for u in made.get('unread', ()) if u != 'collision']
                if not made['unread']:
                    del made['unread']
    where = chains(bundles, standing) if 'stand' in lg_particles.ON else {}
    at = {o: t['m_GameObject']['m_PathID'] for o, t, _made in out}
    fired = children(out)
    for i, _t, made in out:
        if at[i] in where and 'born_of' not in made:           # a child is born at its parent's particles
            stand(made, where[at[i]])
    moved = carried_by_clips(bundles)
    if moved:
        stands = chains(bundles)
        for i, _t, made in out:
            if at[i] in moved and 'born_of' not in made:
                parent, deltas = moved[at[i]]
                carried(made, deltas, stands.get(parent))
    swayed = swayed_by_clips(bundles)
    if swayed:
        own, shapes = chains(bundles), {t['m_GameObject']['m_PathID']: t.get('ShapeModule') or {} for _i, t, _made in out}
        for i, _t, made in out:
            if at[i] in swayed and 'born_of' not in made:
                sway(made, swayed[at[i]], shapes.get(at[i], {}), own.get(at[i]))
    return fired


def field(data, shared=(), images=None):
    """A field effect's parts (`prefab/field`, a fall's sheet, lip and foam): each emitter as `read` says it, with `at`, its place in the
    prefab in cells, and `scroll`, its material controller's two scroll lists as the file holds them ([[u, v] per picture] each), where it
    has one. What the two lists are to each other is not read here."""
    import bdsp_unity
    out = read(data, shared, images, colour=True)
    bundles = bdsp_unity.Bundles([data, *shared])
    names = {o.path_id: bundles.typetree(o)['m_Name'] for o in bundles.of_type('GameObject')}
    places = {names.get(g): [round(v, 4) + 0.0 for v in place] for g, (place, _turn, _scale) in chains(bundles).items()}
    scrolls = {}
    for o in bundles.of_type('MonoBehaviour'):
        try:
            t = bundles.typetree(o)
        except Exception:       # (a component whose own script's fields the bundle does not carry)
            continue
        if t.get('_UvScroll0') and t.get('_UvScroll1'):
            scrolls[names.get(t['m_GameObject']['m_PathID'])] = [[[round(k['x'], 4) + 0.0, round(k['y'], 4) + 0.0] for k in t[key]] for key in ('_UvScroll0', '_UvScroll1')]
    return [dict(e, at=places.get(e['name'], [0.0, 0.0, 0.0]), **({'scroll': scrolls[e['name']]} if e['name'] in scrolls else {})) for e in out]
